//! LDUB in Anomaly Rune: rune-kit controls, keyed elements, built-in repeating
//! sequences for motion, and a poll that wakes only when the script has work.

use ldub_workload::{self as wl, Page, args::Args, cells, controls, motion, progress, record, scrolling};
use rune::{
    App, AppSpec, Beat, Color, Cx, El, Easing, GrowthSpec, Image, ImageCache, ScrollSpec, Sequence, SurfaceFit,
    Tx, Waker, WindowOptions, col, el, row, text,
};
use rune_kit::{Button, Checkbox, Kit, Progress, Select, Slider, Spinner, Switch};
use std::borrow::Cow;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

static ARGS: OnceLock<Args> = OnceLock::new();
static WAKER: OnceLock<Waker> = OnceLock::new();
/// Shared with the presentation hook, which has no access to the state.
static MOUNT_NS: AtomicU64 = AtomicU64::new(0);
static PAGE: AtomicUsize = AtomicUsize::new(0);
static ASSETS: AtomicUsize = AtomicUsize::new(0);
static READY_NS: AtomicU64 = AtomicU64::new(0);
static QUITTING: AtomicBool = AtomicBool::new(false);

fn args() -> &'static Args {
    ARGS.get().expect("args parsed in main")
}

struct State {
    page: Page,
    selector_open: bool,
    /// Script origin on the poll clock, set by the first poll after a mount.
    t0: Option<f64>,
    prev: f64,
    cache: Option<ImageCache>,
    /// PNG tiles, SVG tiles and list icons, twelve of each.
    images: Vec<Image>,
    images_pending: bool,
    /// Script time of the frame being built, for the text cells.
    cells_t: f64,
    // Controls.
    a: f32,
    b: f32,
    switch: bool,
    check: bool,
    menu_open: bool,
    selected: usize,
    // Progress.
    rising: f32,
    falling: f32,
}

impl State {
    fn new() -> State {
        let mut s = State {
            page: Page::Baseline,
            selector_open: false,
            t0: None,
            prev: -1e-9,
            cache: None,
            images: Vec::new(),
            images_pending: false,
            cells_t: 0.0,
            a: controls::DEFAULT_A as f32,
            b: controls::DEFAULT_B as f32,
            switch: false,
            check: false,
            menu_open: false,
            selected: controls::DEFAULT_SELECTED as usize,
            rising: 0.0,
            falling: 1.0,
        };
        mount(&mut s, args().start_page());
        s
    }

    fn reset(&mut self) {
        self.a = controls::DEFAULT_A as f32;
        self.b = controls::DEFAULT_B as f32;
        self.switch = false;
        self.check = false;
        self.selected = controls::DEFAULT_SELECTED as usize;
    }

    fn controls_values(&self) -> Vec<(&'static str, f64)> {
        vec![
            ("a", self.a as f64),
            ("b", self.b as f64),
            ("switch", self.switch as u8 as f64),
            ("check", self.check as u8 as f64),
            ("menu_open", self.menu_open as u8 as f64),
            ("selected", self.selected as f64),
        ]
    }
}

/// Mount `page` alone: fresh script origin, fresh page state.
fn mount(s: &mut State, page: Page) {
    s.page = page;
    s.t0 = None;
    s.prev = -1e-9;
    s.images.clear();
    s.images_pending = page.expected_assets() > 0;
    s.menu_open = false;
    s.reset();
    s.rising = 0.0;
    s.falling = 1.0;
    PAGE.store(page.index(), Ordering::Release);
    ASSETS.store(0, Ordering::Release);
    MOUNT_NS.store(record::mono_ns(), Ordering::Release);
    record::note("mounted", page.id());
}

fn setup(s: &mut State, waker: Waker) {
    let _ = WAKER.set(waker.clone());
    s.cache = Some(ImageCache::new(waker));
}

fn load_images(s: &mut State, scale: f32) {
    let Some(cache) = &s.cache else { return };
    let read = |p: std::path::PathBuf| std::fs::read(p).ok();
    let all = 0..wl::ASSETS.len();
    s.images = match s.page {
        Page::Baseline => Vec::new(),
        Page::Dashboard => (all.clone().filter_map(|i| read(wl::png_path(i)).map(|b| cache.load_scaled(b, motion::ART as f32, scale))))
            .chain(all.clone().filter_map(|i| read(wl::svg_path(i)).map(|b| cache.svg(b, motion::ART as f32, scale))))
            .chain(all.filter_map(|i| read(wl::png_path(i)).map(|b| cache.load_scaled(b, scrolling::ICON as f32, scale))))
            .collect(),
    };
    s.images_pending = false;
}

fn poll(s: &mut State, t: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if s.images_pending {
        load_images(s, tx.scale());
        changed = true;
    }
    let ready = s.images.iter().filter(|i| i.is_ready()).count();
    if ready != ASSETS.swap(ready, Ordering::AcqRel) {
        changed = true;
    }
    let t0 = *s.t0.get_or_insert(t);
    let e = t - t0;
    let p = wl::phase(e);
    if s.page == Page::Dashboard {
        // Progress and the cells change every frame, so the page never settles.
        if args().automated() {
            poll_controls(s, e, p);
            poll_scrolling(s, e, p, tx);
        }
        poll_progress(s, e, p);
        s.cells_t = p;
        for i in wl::crossed(s.prev, e, &cells::CHECKS.iter().map(|c| c.0).collect::<Vec<_>>()) {
            record::check(cells::CHECKS[i].1, p, &[("cell", cells::value(0, s.cells_t) as f64)]);
        }
        // The tiles move on Rune's own repeating sequences.
        for i in wl::crossed(s.prev, e, &motion::CHECKS.iter().map(|c| c.0).collect::<Vec<_>>()) {
            record::check(motion::CHECKS[i].1, p, &[("unobservable", 1.0)]);
        }
        changed = true;
        tx.wake_after(Duration::ZERO);
    }
    s.prev = e;
    quit_when_due(tx);
    changed
}

fn poll_controls(s: &mut State, e: f64, p: f64) {
    let mut times = vec![0.0];
    times.extend(controls::ACTIONS.iter().map(|a| a.0));
    times.extend(controls::CHECKS.iter().map(|c| c.0));
    let n = controls::ACTIONS.len();
    for i in wl::crossed(s.prev, e, &times) {
        if i > 0 && i <= n {
            match controls::ACTIONS[i - 1].1 {
                controls::Action::SwitchOn => s.switch = true,
                controls::Action::CheckOn => s.check = true,
                controls::Action::OpenMenu => s.menu_open = true,
                controls::Action::Select(k) => choose(s, controls::OPTIONS[k as usize]),
                controls::Action::Reset => s.reset(),
            }
        } else if i > n {
            record::check(controls::CHECKS[i - 1 - n].1, p, &s.controls_values());
        }
    }
    let (a, b) = controls::sweep(p.min(controls::SWEEP_END)).unwrap();
    let ended_now = (s.a, s.b) != (a as f32, b as f32) && s.prev >= 0.0 && wl::phase(s.prev) < controls::SWEEP_END;
    if p <= controls::SWEEP_END || ended_now {
        s.a = a as f32;
        s.b = b as f32;
    }
}

fn poll_progress(s: &mut State, e: f64, p: f64) {
    s.rising = progress::rising(p) as f32;
    s.falling = progress::falling(p) as f32;
    for i in wl::crossed(s.prev, e, &progress::CHECKS.iter().map(|c| c.0).collect::<Vec<_>>()) {
        record::check(progress::CHECKS[i].1, p, &[("rising", s.rising as f64), ("falling", s.falling as f64)]);
    }
}

fn poll_scrolling(s: &mut State, e: f64, p: f64, tx: &mut Tx) {
    tx.scroll_to_instant("list", 0.0, scrolling::offset(p) as f32);
    for i in wl::crossed(s.prev, e, &scrolling::CHECKS.iter().map(|c| c.0).collect::<Vec<_>>()) {
        let name = scrolling::CHECKS[i].1;
        tx.read_scroll_offset("list", move |_: &mut State, pos, _| {
            let y = pos.map_or(f64::NAN, |pos| pos.offset[1] as f64);
            record::check(name, p, &[("offset", y)]);
        });
    }
}

/// After ready, quit once `--quit-after` seconds passed, flushing events first.
fn quit_when_due(tx: &mut Tx) {
    let (ready, Some(after)) = (READY_NS.load(Ordering::Acquire), args().quit_after) else { return };
    if ready == 0 || QUITTING.load(Ordering::Acquire) {
        return;
    }
    let due = ready + (after * 1e9) as u64;
    let now = record::mono_ns();
    if now >= due {
        QUITTING.store(true, Ordering::Release);
        if let Some(path) = &args().events {
            if let Err(e) = record::flush(path) {
                eprintln!("ldub-rune: writing events: {e}");
            }
        }
        tx.quit();
    } else {
        tx.wake_after(Duration::from_nanos(due - now));
    }
}

fn choose(s: &mut State, v: &str) {
    if let Some(i) = controls::OPTIONS.iter().position(|o| *o == v) {
        s.selected = i;
    }
    s.menu_open = false;
}

fn on_presented(p: &rune::FramePresented) {
    let Some(at) = p.presented_at() else {
        record::discarded(record::mono_ns());
        return;
    };
    let ns = record::instant_ns(at);
    record::presented(ns, None, Some(p.seq()));
    let page = Page::ALL[PAGE.load(Ordering::Acquire)];
    if READY_NS.load(Ordering::Acquire) == 0
        && ns > MOUNT_NS.load(Ordering::Acquire)
        && ASSETS.load(Ordering::Acquire) >= page.expected_assets()
    {
        let toolkit = format!("Rune {}", &RUNE_REV[..12]);
        record::ready("rune", page, MOUNT_NS.load(Ordering::Acquire), ASSETS.load(Ordering::Acquire), &toolkit);
        READY_NS.store(record::mono_ns(), Ordering::Release);
        // Arm the quit timer from the poll.
        if let Some(w) = WAKER.get() {
            w();
        }
    }
}

const RUNE_REV: &str = "d8d023646447a5d64c9ee0eac125885314c74e19";

// ---------------------------------------------------------------- View

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::neutral(cx.system_dark());
    let mut layer = Vec::new();
    let titles = Page::ALL.map(|p| p.title());
    let selector = Select::new("page", &titles)
        .label("Page")
        .current(Some(s.page.title()))
        .open(s.selector_open)
        .on_toggle(|s: &mut State| s.selector_open = !s.selector_open)
        .on_close(|s: &mut State| s.selector_open = false)
        .on_choose(|s: &mut State, v: &str, _: &mut Tx| {
            s.selector_open = false;
            if let Some(p) = Page::ALL.into_iter().find(|p| p.title() == v) {
                if p != s.page {
                    mount(s, p);
                }
            }
        })
        .build(&k, &mut layer);
    let header = row()
        .key("header")
        .w_full()
        .h(wl::HEADER_H as f32)
        .px(16.0)
        .items_center()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_weak)
        .child(text("LDUB · Rune").font(k.ty.ui_medium).color(k.c.text_strong))
        .child(selector);
    let page = match s.page {
        Page::Baseline => el(),
        Page::Dashboard => dashboard_page(s, &k, &mut layer),
    }
    .key(s.page.id())
    .w_full()
    .grow(1.0)
    .min_h(0.0);
    let body = col().key("shell").w_full().h_full().fill(k.c.page).child(header).child(page);
    rune_kit::root(body, layer)
}

fn label(k: &Kit, s: &str) -> El {
    text(s.to_owned()).font(k.ty.ui).color(k.c.text_base).w(96.0)
}

fn controls_page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let slider = |key: &'static str, name: &'static str, v: f32, set: fn(&mut State, f32)| {
        row()
            .key(key)
            .w_full()
            .gap(16.0)
            .items_center()
            .child(label(k, name))
            .child(
                Slider::new(key, v)
                    .range(controls::SLIDER_MIN as f32..=controls::SLIDER_MAX as f32)
                    .step(1.0)
                    .label(name)
                    .hide_label()
                    .fill()
                    .on_change(move |s: &mut State, v: f32, _done: bool| set(s, v))
                    .build(k),
            )
            .child(text(format!("{:.0}", v)).font(k.ty.ui).color(k.c.text_base).w(40.0))
    };
    let planet = Select::new("planet", &controls::OPTIONS)
        .label(controls::DROPDOWN_LABEL)
        .current(Some(controls::OPTIONS[s.selected]))
        .open(s.menu_open)
        .on_toggle(|s: &mut State| s.menu_open = !s.menu_open)
        .on_close(|s: &mut State| s.menu_open = false)
        .on_choose(|s: &mut State, v: &str, _: &mut Tx| choose(s, v))
        .build(k, layer);
    col()
        .w_full()
        .padding(16.0)
        .gap(12.0)
        .child(slider("alpha", controls::SLIDER_A_LABEL, s.a, |s, v| s.a = v))
        .child(slider("beta", controls::SLIDER_B_LABEL, s.b, |s, v| s.b = v))
        .child(
            row().key("switch-row").gap(16.0).items_center().child(label(k, controls::SWITCH_LABEL)).child(
                Switch::new(s.switch)
                    .key("switch")
                    .label(controls::SWITCH_LABEL)
                    .hide_label()
                    .on_toggle(|s: &mut State| s.switch = !s.switch)
                    .build(k),
            ),
        )
        .child(
            row().key("check-row").gap(16.0).items_center().child(el().w(96.0)).child(
                Checkbox::new(s.check)
                    .label(controls::CHECK_LABEL)
                    .on_toggle(|s: &mut State| s.check = !s.check)
                    .build(k)
                    .key("check"),
            ),
        )
        .child(
            row()
                .key("planet-row")
                .gap(16.0)
                .items_center()
                .child(label(k, controls::DROPDOWN_LABEL))
                .child(planet),
        )
        .child(
            row().key("reset-row").gap(16.0).items_center().child(el().w(96.0)).child(
                Button::new(controls::BUTTON_LABEL).on_press(|s: &mut State| s.reset()).build(k).key("reset"),
            ),
        )
}

fn dashboard_page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let w = wl::COLUMN_W as f32;
    let left = col().key("left").w(w).child(controls_page(s, k, layer)).child(progress_page(s, k));
    let right = col()
        .key("right")
        .w(w)
        .child(el().key("list-box").w_full().h(wl::LIST_H as f32).child(scrolling_page(s, k)))
        .child(cells_grid(s, k))
        .child(tiles(s));
    row().w_full().child(left).child(right)
}

fn cells_grid(s: &State, k: &Kit) -> El {
    let (cw, ch) = (wl::COLUMN_W as f32 / cells::COLS as f32, wl::CELLS_H as f32 / cells::ROWS as f32);
    let rows = (0..cells::ROWS).map(|r| {
        row().key(format!("cells-{r}")).children((0..cells::COLS).map(|c| {
            let i = r * cells::COLS + c;
            el().w(cw).h(ch).center().child(text(cells::text(i, s.cells_t))
                .font(rune::TextStyle { size: cells::FONT_PX as f32, ..k.ty.ui })
                .color(k.c.text_base))
        }))
    });
    col().key("cells").h(wl::CELLS_H as f32).children(rows)
}

fn progress_page(s: &State, k: &Kit) -> El {
    // rune-kit draws the bar's label and value itself.
    let bar = |key: &'static str, name: &'static str, v: f32| {
        Progress::new(Some(v)).label(name).value_text(progress::label(v as f64)).show_value().build(k).key(key)
    };
    col()
        .w_full()
        .px(16.0)
        .gap(8.0)
        .child(bar("rising", "Rising", s.rising))
        .child(bar("falling", "Falling", s.falling))
        .child(text("Working").font(k.ty.ui).color(k.c.text_base))
        .child(Spinner::new().size(32.0).build(k).key("spinner"))
}

fn beats(track: &[wl::Key], pose: fn(Beat, f32) -> Beat) -> &'static [Beat] {
    let v: Vec<Beat> = track
        .iter()
        .map(|k| {
            let [x1, y1, x2, y2] = k.ease.bezier();
            pose(Beat::new(k.t), k.v as f32).easing(Easing::cubic(x1 as f32, y1 as f32, x2 as f32, y2 as f32))
        })
        .collect();
    Box::leak(v.into_boxed_slice())
}

/// The four repeating sequences, built once from the shared keyframes.
fn sequences() -> &'static [Sequence; 4] {
    static SEQ: OnceLock<[Sequence; 4]> = OnceLock::new();
    SEQ.get_or_init(|| {
        [
            Sequence::new(beats(motion::FADE, |b, v| b.opacity(v))).repeating(),
            Sequence::new(beats(motion::SLIDE, |b, v| b.translate(v, 0.0))).repeating(),
            Sequence::new(beats(motion::SCALE, |b, v| b.scale(v))).repeating(),
            Sequence::new(beats(motion::ROTATE, |b, v| b.rotate(v.to_radians()))).repeating(),
        ]
    })
}

fn tiles(s: &State) -> El {
    let tile = motion::TILE as f32;
    let art = motion::ART as f32;
    let tiles = (0..motion::COUNT).map(|i| {
        let (x, y) = motion::origin(i);
        let asset = i % wl::ASSETS.len();
        let mut image = el().size(art, art).role("img").label(wl::ASSETS[asset]);
        // PNG tiles come first in `images`, then the SVG ones.
        if let Some(img) = s.images.get(motion::is_svg(i) as usize * wl::ASSETS.len() + asset) {
            image = image.pixels_fit(img.pixels(), SurfaceFit::Fit);
        }
        el().key(format!("tile-{i}"))
            .absolute(x as f32, y as f32)
            .size(tile, tile)
            .radius(10.0)
            .fill(rune::hex(motion::COLORS[i % 4]).unwrap_or(Color::WHITE))
            .center()
            .sequence(sequences()[i % 4])
            .child(image)
    });
    el().key("tiles").w_full().h(wl::TILES_H as f32).children(tiles)
}

fn scrolling_page(_: &State, k: &Kit) -> El {
    let rows = col().key("rows").w_full().growth(GrowthSpec::default()).virtual_rows(
        scrolling::ROWS,
        scrolling::ROW_H as f32,
        |_: &State, i| Cow::Owned(format!("r{i}")),
        |s: &State, i| {
            let icon = el().size(scrolling::ICON as f32, scrolling::ICON as f32);
            let icon = match s.images.get(2 * wl::ASSETS.len() + i % wl::ASSETS.len()) {
                Some(img) => icon.pixels_fit(img.pixels(), SurfaceFit::Fit),
                None => icon,
            };
            row()
                .w_full()
                .h(scrolling::ROW_H as f32)
                .px(16.0)
                .gap(12.0)
                .items_center()
                .child(icon)
                .child(text(scrolling::row_text(i)))
        },
    );
    let viewport = col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(rows);
    rune_kit::scroll_bar(k, "list-area", "list", viewport).w_full().h_full()
}

fn main() {
    let _ = ARGS.set(Args::from_env());
    let spec = AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        min_size: Some((wl::WINDOW_W as f32, wl::WINDOW_H as f32)),
        ..AppSpec::new("LDUB · Rune", (wl::WINDOW_W as f32, wl::WINDOW_H as f32), State::new, view)
    };
    let mut window = WindowOptions::default();
    window.borderless = true;
    App::new(spec)
        // Our flags are not Rune's.
        .args(Vec::new())
        .app_id("dev.ldub.rune")
        .window_options(window)
        .on_frame_presented(on_presented)
        .run();
}
