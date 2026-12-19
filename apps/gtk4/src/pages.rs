//! The LDUB pages as GTK widgets. The Dashboard runs the shared five-second
//! script from the frame clock (continuous motion) or main-loop timeouts
//! (discrete actions), always by elapsed time.

use gtk::{gdk, glib, graphene, gsk, prelude::*};
use ldub_workload::{self as wl, Page, cells, controls, motion, progress, record, scrolling};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

pub struct Mounted {
    pub page: Page,
    pub widget: gtk::Widget,
    /// Images loaded for this page.
    pub assets: usize,
    /// Script origin, monotonic microseconds.
    pub t0_us: i64,
    alive: Rc<Cell<bool>>,
}

impl Mounted {
    pub fn unmount(self, slot: &gtk::Box) {
        // Pending timeouts see this and stop; tick callbacks end with the widget.
        self.alive.set(false);
        slot.remove(&self.widget);
    }
}

pub fn mount(page: Page, scripted: bool) -> Mounted {
    let t0_us = glib::monotonic_time();
    let alive = Rc::new(Cell::new(true));
    let (widget, assets) = match page {
        Page::Baseline => (gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(), 0),
        Page::Dashboard => dashboard(t0_us, alive.clone(), scripted),
    };
    widget.set_vexpand(true);
    Mounted { page, widget, assets, t0_us, alive }
}

fn elapsed(t0_us: i64, now_us: i64) -> f64 {
    (now_us - t0_us) as f64 / 1e6
}

/// Run `f(widget, elapsed)` on every frame while the widget is mapped, and record
/// a section's checkpoints as the script crosses them.
fn every_frame<W: IsA<gtk::Widget>>(
    w: &W,
    t0_us: i64,
    checks: &'static [(f64, &'static str)],
    f: impl Fn(&W, f64) -> Vec<(&'static str, f64)> + 'static,
) {
    let times: Vec<f64> = checks.iter().map(|c| c.0).collect();
    let prev = Cell::new(-1e-9);
    w.add_tick_callback(move |w, clock| {
        let e = elapsed(t0_us, clock.frame_time());
        let values = f(w, e);
        for i in wl::crossed(prev.get(), e, &times) {
            record::check(checks[i].1, wl::phase(e), &values);
        }
        prev.set(e);
        glib::ControlFlow::Continue
    });
}

// ---------------------------------------------------------------- Controls

struct Controls {
    a: gtk::Scale,
    b: gtk::Scale,
    switch: gtk::Switch,
    check: gtk::CheckButton,
    reset: gtk::Button,
    dropdown: gtk::DropDown,
    sweeping: RefCell<Option<gtk::TickCallbackId>>,
}

impl Controls {
    fn values(&self) -> Vec<(&'static str, f64)> {
        let open = find::<gtk::Popover>(self.dropdown.upcast_ref()).is_some_and(|p| p.is_visible());
        vec![
            ("a", self.a.value()),
            ("b", self.b.value()),
            ("switch", self.switch.is_active() as u8 as f64),
            ("check", self.check.is_active() as u8 as f64),
            ("menu_open", open as u8 as f64),
            ("selected", self.dropdown.selected() as f64),
        ]
    }

    fn act(&self, action: controls::Action) {
        match action {
            controls::Action::SwitchOn => self.switch.set_active(true),
            controls::Action::CheckOn => self.check.set_active(true),
            controls::Action::OpenMenu => self.dropdown.emit_activate(),
            // Activate the row in the open popup, as a click on it would.
            controls::Action::Select(i) => {
                let popup = find::<gtk::Popover>(self.dropdown.upcast_ref());
                if let Some(list) = popup.and_then(|p| find::<gtk::ListView>(p.upcast_ref())) {
                    // A click selects the row (no modifiers), then activates it.
                    let _ = list.activate_action("list.select-item", Some(&(i, false, false).to_variant()));
                    let _ = list.activate_action("list.activate-item", Some(&i.to_variant()));
                }
            }
            controls::Action::Reset => self.reset.emit_clicked(),
        }
    }
}

fn labeled_scale(grid: &gtk::Grid, row: i32, name: &str, value: f64) -> gtk::Scale {
    let label = gtk::Label::new(Some(name));
    label.set_xalign(0.0);
    let scale =
        gtk::Scale::with_range(gtk::Orientation::Horizontal, controls::SLIDER_MIN, controls::SLIDER_MAX, 1.0);
    scale.set_draw_value(false);
    scale.set_hexpand(true);
    scale.set_value(value);
    scale.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    let shown = gtk::Label::new(Some(&format!("{value:.0}")));
    shown.set_width_chars(4);
    shown.set_xalign(1.0);
    scale.connect_value_changed(glib::clone!(
        #[weak]
        shown,
        move |s| shown.set_text(&format!("{:.0}", s.value()))
    ));
    grid.attach(&label, 0, row, 1, 1);
    grid.attach(&scale, 1, row, 1, 1);
    grid.attach(&shown, 2, row, 1, 1);
    scale
}

fn controls_page(t0_us: i64, alive: Rc<Cell<bool>>, scripted: bool) -> gtk::Widget {
    let grid = gtk::Grid::builder()
        .row_spacing(12)
        .column_spacing(16)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    let a = labeled_scale(&grid, 0, controls::SLIDER_A_LABEL, controls::DEFAULT_A);
    let b = labeled_scale(&grid, 1, controls::SLIDER_B_LABEL, controls::DEFAULT_B);

    let sw_label = gtk::Label::new(Some(controls::SWITCH_LABEL));
    sw_label.set_xalign(0.0);
    let switch = gtk::Switch::new();
    switch.set_halign(gtk::Align::Start);
    switch.update_relation(&[gtk::accessible::Relation::LabelledBy(&[sw_label.upcast_ref()])]);
    grid.attach(&sw_label, 0, 2, 1, 1);
    grid.attach(&switch, 1, 2, 1, 1);

    let check = gtk::CheckButton::with_label(controls::CHECK_LABEL);
    grid.attach(&check, 1, 3, 1, 1);

    let dd_label = gtk::Label::new(Some(controls::DROPDOWN_LABEL));
    dd_label.set_xalign(0.0);
    let dropdown = gtk::DropDown::from_strings(&controls::OPTIONS);
    dropdown.set_halign(gtk::Align::Start);
    dropdown.update_relation(&[gtk::accessible::Relation::LabelledBy(&[dd_label.upcast_ref()])]);
    grid.attach(&dd_label, 0, 4, 1, 1);
    grid.attach(&dropdown, 1, 4, 1, 1);

    let reset = gtk::Button::with_label(controls::BUTTON_LABEL);
    reset.set_halign(gtk::Align::Start);
    grid.attach(&reset, 1, 5, 1, 1);

    let c = Rc::new(Controls { a, b, switch, check, reset, dropdown, sweeping: RefCell::new(None) });
    // The page owns its state; handlers hold it weakly, so no cycle through the widgets.
    grid.connect_destroy(glib::clone!(
        #[strong]
        c,
        move |_| {
            let _ = &c;
        }
    ));
    c.reset.connect_clicked(glib::clone!(
        #[weak]
        c,
        move |_| {
            c.a.set_value(controls::DEFAULT_A);
            c.b.set_value(controls::DEFAULT_B);
            c.switch.set_active(false);
            c.check.set_active(false);
            c.dropdown.set_selected(controls::DEFAULT_SELECTED);
        }
    ));

    // One schedule: sweep start, the actions, then the checkpoints.
    let mut times = vec![0.0];
    times.extend(controls::ACTIONS.iter().map(|a| a.0));
    times.extend(controls::CHECKS.iter().map(|c| c.0));
    let sched = Rc::new(Schedule { t0_us, times, prev: Cell::new(-1e-9), alive });
    let fire = {
        let c = c.clone();
        move |i: usize, e: f64| {
            let n = controls::ACTIONS.len();
            if i == 0 {
                start_sweep(&c, t0_us);
            } else if i <= n {
                c.act(controls::ACTIONS[i - 1].1);
            } else {
                record::check(controls::CHECKS[i - 1 - n].1, wl::phase(e), &c.values());
            }
        }
    };
    if scripted {
        sched.run(Rc::new(fire));
    }
    grid.upcast()
}

/// Move the sliders from the frame clock until the sweep ends, then stop ticking.
fn start_sweep(c: &Rc<Controls>, t0_us: i64) {
    if c.sweeping.borrow().is_some() {
        return;
    }
    let id = c.a.add_tick_callback(glib::clone!(
        #[weak]
        c,
        #[upgrade_or]
        glib::ControlFlow::Break,
        move |_, clock| {
            let t = wl::phase(elapsed(t0_us, clock.frame_time()));
            let (a, b, done) = match controls::sweep(t) {
                Some((a, b)) => (a, b, false),
                None => controls::sweep(controls::SWEEP_END).map(|(a, b)| (a, b, true)).unwrap(),
            };
            c.a.set_value(a);
            c.b.set_value(b);
            if done {
                c.sweeping.borrow_mut().take();
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        }
    ));
    *c.sweeping.borrow_mut() = Some(id);
}

/// Fires schedule entries from main-loop timeouts at their elapsed times. Sleeps
/// between entries, so the page does no work while nothing changes.
struct Schedule {
    t0_us: i64,
    times: Vec<f64>,
    prev: Cell<f64>,
    alive: Rc<Cell<bool>>,
}

impl Schedule {
    fn run(self: &Rc<Self>, fire: Rc<dyn Fn(usize, f64)>) {
        if !self.alive.get() {
            return;
        }
        let e = elapsed(self.t0_us, glib::monotonic_time());
        for i in wl::crossed(self.prev.get(), e, &self.times) {
            fire(i, e);
        }
        self.prev.set(e);
        let p = wl::phase(e);
        let next = self
            .times
            .iter()
            .map(|t| if *t > p { t - p } else { t + wl::PERIOD - p })
            .fold(f64::INFINITY, f64::min);
        let this = self.clone();
        glib::timeout_add_local_once(Duration::from_secs_f64(next.max(0.0005)), move || this.run(fire));
    }
}

fn find<T: IsA<gtk::Widget>>(w: &gtk::Widget) -> Option<T> {
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Ok(t) = c.clone().downcast::<T>() {
            return Some(t);
        }
        if let Some(t) = find::<T>(&c) {
            return Some(t);
        }
        child = c.next_sibling();
    }
    None
}

// ---------------------------------------------------------------- Dashboard

fn dashboard(t0_us: i64, alive: Rc<Cell<bool>>, scripted: bool) -> (gtk::Widget, usize) {
    let (list, icons) = scrolling_page(t0_us, scripted);
    let (tiles, art) = tiles(t0_us);
    list.set_size_request(wl::COLUMN_W, wl::LIST_H);
    list.set_vexpand(false);

    let left = gtk::Box::new(gtk::Orientation::Vertical, 0);
    left.set_size_request(wl::COLUMN_W, -1);
    left.append(&controls_page(t0_us, alive, scripted));
    left.append(&progress_page(t0_us));
    let right = gtk::Box::new(gtk::Orientation::Vertical, 0);
    right.append(&list);
    right.append(&cells_grid(t0_us));
    right.append(&tiles);
    let page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    page.append(&left);
    page.append(&right);
    (page.upcast(), icons + art)
}

fn cells_grid(t0_us: i64) -> gtk::Widget {
    let grid = gtk::Grid::builder().row_homogeneous(true).column_homogeneous(true).build();
    grid.set_size_request(wl::COLUMN_W, wl::CELLS_H);
    let labels: Vec<gtk::Label> = (0..cells::COUNT)
        .map(|i| {
            let label = gtk::Label::new(Some(&cells::text(i, 0.0)));
            label.add_css_class("numeric");
            label.add_css_class("ldub-cell");
            label.set_width_chars(3);
            grid.attach(&label, (i % cells::COLS) as i32, (i / cells::COLS) as i32, 1, 1);
            label
        })
        .collect();
    every_frame(&grid, t0_us, cells::CHECKS, move |_, e| {
        let t = wl::phase(e);
        for (i, label) in labels.iter().enumerate() {
            label.set_text(&cells::text(i, t));
        }
        vec![("cell", labels[0].text().parse().unwrap_or(f64::NAN))]
    });
    grid.upcast()
}

// ---------------------------------------------------------------- Progress

fn progress_page(t0_us: i64) -> gtk::Widget {
    let page = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_start(16)
        .margin_end(16)
        .build();
    let bar = |name: &str| {
        let label = gtk::Label::new(Some(name));
        label.set_xalign(0.0);
        let bar = gtk::ProgressBar::new();
        bar.set_show_text(true);
        bar.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
        page.append(&label);
        page.append(&bar);
        bar
    };
    let rising = bar("Rising");
    let falling = bar("Falling");
    let busy_label = gtk::Label::new(Some("Working"));
    busy_label.set_xalign(0.0);
    let spinner = gtk::Spinner::new();
    spinner.set_size_request(32, 32);
    spinner.set_halign(gtk::Align::Start);
    spinner.set_spinning(true);
    spinner.update_relation(&[gtk::accessible::Relation::LabelledBy(&[busy_label.upcast_ref()])]);
    page.append(&busy_label);
    page.append(&spinner);

    let set = |bar: &gtk::ProgressBar, f: f64| {
        bar.set_fraction(f);
        let text = progress::label(f);
        if bar.text().as_deref() != Some(text.as_str()) {
            bar.set_text(Some(&text));
        }
    };
    set(&rising, 0.0);
    set(&falling, 1.0);
    every_frame(&page, t0_us, progress::CHECKS, move |_, e| {
        let t = wl::phase(e);
        set(&rising, progress::rising(t));
        set(&falling, progress::falling(t));
        vec![("rising", rising.fraction()), ("falling", falling.fraction())]
    });
    page.upcast()
}

// ---------------------------------------------------------------- Tiles

fn tiles(t0_us: i64) -> (gtk::Widget, usize) {
    let fixed = gtk::Fixed::new();
    fixed.set_size_request(wl::COLUMN_W, wl::TILES_H);
    let png: Vec<Option<gdk::Paintable>> = (0..wl::ASSETS.len())
        .map(|i| gdk::Texture::from_filename(wl::png_path(i)).ok().map(|t| t.upcast()))
        .collect();
    let svg: Vec<Option<gdk::Paintable>> = (0..wl::ASSETS.len())
        .map(|i| {
            std::fs::read(wl::svg_path(i))
                .ok()
                .map(|bytes| gtk::Svg::from_bytes(&glib::Bytes::from_owned(bytes)))
                .filter(|s| s.intrinsic_width() > 0)
                .map(|s| s.upcast())
        })
        .collect();
    let loaded = png.iter().chain(&svg).flatten().count();
    let tiles: Vec<gtk::Box> = (0..motion::COUNT)
        .map(|i| {
            let art = i % wl::ASSETS.len();
            let image = gtk::Image::from_paintable(if motion::is_svg(i) { svg[art].as_ref() } else { png[art].as_ref() });
            image.set_pixel_size(motion::ART as i32);
            image.set_hexpand(true);
            image.update_property(&[gtk::accessible::Property::Label(wl::ASSETS[art])]);
            let tile = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            tile.add_css_class("ldub-tile");
            tile.add_css_class(&format!("ldub-tile-{}", i % 4));
            tile.set_size_request(motion::TILE as i32, motion::TILE as i32);
            tile.append(&image);
            let (x, y) = motion::origin(i);
            fixed.put(&tile, x, y);
            tile
        })
        .collect();
    let at = |x: f64, y: f64| gsk::Transform::new().translate(&graphene::Point::new(x as f32, y as f32));
    let apply = move |fixed: &gtk::Fixed, t: f64| {
        let half = motion::TILE / 2.0;
        let back = graphene::Point::new(-half as f32, -half as f32);
        for (i, tile) in tiles.iter().enumerate() {
            let (x, y) = motion::origin(i);
            match i % 4 {
                0 => tile.set_opacity(motion::opacity(t)),
                1 => fixed.set_child_transform(tile, Some(&at(x + motion::slide(t), y))),
                2 => {
                    let s = motion::scale(t) as f32;
                    fixed.set_child_transform(tile, Some(&at(x + half, y + half).scale(s, s).translate(&back)));
                }
                _ => {
                    let turn = at(x + half, y + half).rotate(motion::rotate(t) as f32).translate(&back);
                    fixed.set_child_transform(tile, Some(&turn));
                }
            }
        }
        vec![
            ("opacity", tiles[0].opacity()),
            ("slide", motion::slide(t)),
            ("scale", motion::scale(t)),
            ("rotate", motion::rotate(t)),
        ]
    };
    apply(&fixed, 0.0);
    every_frame(&fixed, t0_us, motion::CHECKS, move |f, e| apply(f, wl::phase(e)));
    (fixed.upcast(), loaded)
}

// ---------------------------------------------------------------- Scrolling

fn scrolling_page(t0_us: i64, scripted: bool) -> (gtk::Widget, usize) {
    let icons: Rc<Vec<Option<gdk::Texture>>> =
        Rc::new((0..wl::ASSETS.len()).map(|i| gdk::Texture::from_filename(wl::png_path(i)).ok()).collect());
    let loaded = icons.iter().flatten().count();
    let rows: Vec<String> = (0..scrolling::ROWS).map(scrolling::row_text).collect();
    let model = gtk::StringList::new(&rows.iter().map(String::as_str).collect::<Vec<_>>());

    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.set_height_request(scrolling::ROW_H as i32);
        row.set_margin_start(16);
        let icon = gtk::Image::new();
        icon.set_pixel_size(scrolling::ICON as i32);
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        row.append(&icon);
        row.append(&label);
        item.set_child(Some(&row));
    });
    factory.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let row = item.child().unwrap();
        let icon = row.first_child().and_downcast::<gtk::Image>().unwrap();
        let label = icon.next_sibling().and_downcast::<gtk::Label>().unwrap();
        let text = item.item().and_downcast::<gtk::StringObject>().unwrap();
        icon.set_paintable(icons[item.position() as usize % icons.len()].as_ref());
        label.set_text(&text.string());
    });

    let list = gtk::ListView::new(Some(gtk::NoSelection::new(Some(model))), Some(factory));
    list.add_css_class("ldub-list");
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    if scripted {
        every_frame(&scroller, t0_us, scrolling::CHECKS, |s, e| {
            let adj = s.vadjustment();
            adj.set_value(scrolling::offset(wl::phase(e)));
            vec![("offset", adj.value())]
        });
    }
    (scroller.upcast(), loaded)
}
