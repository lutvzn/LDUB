//! LDUB in GTK 4: GTK widgets, list models and the GDK frame clock.

mod pages;

use gtk::{gdk, gio, glib, prelude::*};
use ldub_workload::{self as wl, Page, args::Args, record};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

const APP_ID: &str = "dev.ldub.gtk4";
const APP: &str = "gtk4";

fn main() -> glib::ExitCode {
    let args = Args::from_env();
    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| build(app, args.clone()));
    // Our flags are not GApplication options.
    app.run_with_args::<&str>(&[])
}

/// The shell: a header with the title and page selector above the mounted page.
struct Shell {
    args: Args,
    slot: gtk::Box,
    mounted: RefCell<Option<pages::Mounted>>,
    frames: Frames,
}

/// GDK frame timings for the main window, drained into the recorder. GDK fills
/// `presentation_time` from Wayland presentation feedback.
#[derive(Default)]
struct Frames {
    clock: RefCell<Option<gdk::FrameClock>>,
    pending: RefCell<VecDeque<i64>>,
    last_present_us: Cell<i64>,
}

impl Frames {
    fn drain(&self) {
        let Some(clock) = self.clock.borrow().clone() else { return };
        let mut pending = self.pending.borrow_mut();
        while let Some(&counter) = pending.front() {
            let now = record::mono_ns();
            match clock.timings(counter) {
                // Dropped out of GDK's history before completing.
                None => record::unpresented(now),
                Some(t) if t.is_complete() => {
                    let p = t.presentation_time();
                    if p > 0 {
                        let refresh = t.refresh_interval();
                        record::presented(p as u64 * 1000, (refresh > 0).then(|| refresh as u64 * 1000), None);
                        self.last_present_us.set(p);
                    } else {
                        record::unpresented(now);
                    }
                }
                Some(_) => break,
            }
            pending.pop_front();
        }
    }
}

fn build(app: &gtk::Application, args: Args) {
    load_css();
    let win = gtk::ApplicationWindow::builder()
        .application(app)
        .title("LDUB · GTK 4")
        .default_width(wl::WINDOW_W)
        .default_height(wl::WINDOW_H)
        .decorated(false)
        .build();

    let header = gtk::CenterBox::new();
    header.add_css_class("ldub-header");
    header.set_height_request(wl::HEADER_H);
    let title = gtk::Label::new(Some("LDUB · GTK 4"));
    title.add_css_class("ldub-title");
    let selector = gtk::DropDown::from_strings(&Page::ALL.map(|p| p.title()));
    selector.set_valign(gtk::Align::Center);
    selector.update_property(&[gtk::accessible::Property::Label("Page")]);
    header.set_start_widget(Some(&title));
    header.set_end_widget(Some(&selector));

    let slot = gtk::Box::new(gtk::Orientation::Vertical, 0);
    slot.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    root.append(&slot);
    win.set_child(Some(&root));

    let shell = Rc::new(Shell { args, slot, mounted: RefCell::new(None), frames: Frames::default() });
    // The window owns the shell until it is destroyed; every other closure holds it weakly.
    win.connect_destroy(glib::clone!(
        #[strong]
        shell,
        move |_| {
            shell.mounted.borrow_mut().take();
        }
    ));

    win.connect_realize(glib::clone!(
        #[weak]
        shell,
        move |win| {
            let clock = win.frame_clock().expect("realized window has a frame clock");
            clock.connect_after_paint(glib::clone!(
                #[weak]
                shell,
                move |clock| {
                    shell.frames.pending.borrow_mut().push_back(clock.frame_counter());
                    shell.frames.drain();
                }
            ));
            *shell.frames.clock.borrow_mut() = Some(clock);
            if let Some(r) = win.renderer() {
                record::note("renderer", r.type_().name());
            }
        }
    ));

    let start = shell.args.start_page();
    selector.set_selected(start.index() as u32);
    mount(&shell, start);
    selector.connect_selected_notify(glib::clone!(
        #[weak]
        shell,
        move |dd| {
            let page = Page::ALL[dd.selected() as usize];
            if shell.mounted.borrow().as_ref().map(|m| m.page) != Some(page) {
                mount(&shell, page);
            }
        }
    ));

    win.present();
    await_ready(&shell, start, app);
}

fn mount(shell: &Rc<Shell>, page: Page) {
    if let Some(old) = shell.mounted.borrow_mut().take() {
        old.unmount(&shell.slot);
    }
    let m = pages::mount(page, shell.args.automated());
    shell.slot.append(&m.widget);
    record::note("mounted", page.id());
    *shell.mounted.borrow_mut() = Some(m);
}

/// Report ready after the first presented frame that shows the loaded page, then
/// arm the automated quit. Polls only until ready; frame timings carry no signal.
fn await_ready(shell: &Rc<Shell>, page: Page, app: &gtk::Application) {
    let mounted_us = glib::monotonic_time();
    glib::timeout_add_local(
        Duration::from_millis(20),
        glib::clone!(
            #[weak]
            shell,
            #[weak]
            app,
            #[upgrade_or]
            glib::ControlFlow::Break,
            move || {
                shell.frames.drain();
                if shell.frames.last_present_us.get() <= mounted_us {
                    return glib::ControlFlow::Continue;
                }
                let (assets, t0) = shell.mounted.borrow().as_ref().map_or((0, 0), |m| (m.assets, m.t0_us));
                let toolkit = format!(
                    "GTK {}.{}.{}",
                    gtk::major_version(),
                    gtk::minor_version(),
                    gtk::micro_version()
                );
                record::ready(APP, page, t0 as u64 * 1000, assets, &toolkit);
                if let Some(secs) = shell.args.quit_after {
                    glib::timeout_add_local_once(
                        Duration::from_secs_f64(secs),
                        glib::clone!(
                            #[weak]
                            shell,
                            #[weak]
                            app,
                            move || {
                                shell.frames.drain();
                                if let Some(path) = &shell.args.events {
                                    if let Err(e) = record::flush(path) {
                                        eprintln!("ldub-gtk4: writing events: {e}");
                                    }
                                }
                                app.quit();
                            }
                        ),
                    );
                }
                glib::ControlFlow::Break
            }
        ),
    );
}

fn load_css() {
    let mut css = String::from(
        ".ldub-header { padding: 0 16px; border-bottom: 1px solid alpha(currentColor, 0.15); }
         .ldub-title { font-weight: bold; }
         .ldub-tile { border-radius: 10px; }
         .ldub-cell { font-size: 10px; }
         listview.ldub-list > row { padding: 0; min-height: 0; }",
    );
    for (i, c) in wl::motion::COLORS.iter().enumerate() {
        css.push_str(&format!(".ldub-tile-{i} {{ background-color: {c}; }}"));
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("display"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
