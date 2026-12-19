//! Wayland presentation feedback for the Qt Quick window. Qt does not expose
//! presentation timestamps, so we bind `wp_presentation` on Qt's own `wl_display`
//! with a private event queue and request feedback for every rendered frame just
//! before Qt Quick swaps (and commits) it. Events are dispatched on the next
//! frame, by the readiness poll, or at quit: nothing wakes an idle app.

use ldub_workload::record;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};

struct Tracker {
    queue: EventQueue<State>,
    state: State,
    presentation: wp_presentation::WpPresentation,
    surface: WlSurface,
}

#[derive(Default)]
struct State;

static TRACKER: Mutex<Option<Result<Tracker, String>>> = Mutex::new(None);
static LAST_PRESENT_NS: AtomicU64 = AtomicU64::new(0);

pub fn last_present_ns() -> u64 {
    LAST_PRESENT_NS.load(Ordering::Acquire)
}

/// Render thread, after Qt Quick rendered a frame and before it swaps.
pub fn frame(display: usize, surface: usize) {
    let mut g = TRACKER.lock().unwrap();
    let t = g.get_or_insert_with(|| {
        let r = init(display, surface);
        if let Err(e) = &r {
            eprintln!("ldub-qt6: presentation feedback unavailable: {e}");
            record::note("presentation", e);
        }
        r
    });
    if let Ok(t) = t {
        t.presentation.feedback(&t.surface, &t.queue.handle(), ());
        let _ = t.queue.dispatch_pending(&mut t.state);
    }
}

pub fn poll() {
    if let Some(Ok(t)) = TRACKER.lock().unwrap().as_mut() {
        let _ = t.queue.dispatch_pending(&mut t.state);
    }
}

/// Collect feedback still in flight before the app flushes its events.
pub fn finish() {
    if let Some(Ok(t)) = TRACKER.lock().unwrap().as_mut() {
        let _ = t.queue.roundtrip(&mut t.state);
        let _ = t.queue.dispatch_pending(&mut t.state);
    }
}

fn init(display: usize, surface: usize) -> Result<Tracker, String> {
    if display == 0 || surface == 0 {
        return Err("no wl_display or wl_surface".into());
    }
    // SAFETY: Qt owns the display for the life of the process and keeps it open.
    let backend = unsafe { Backend::from_foreign_display(display as *mut wayland_sys::client::wl_display) };
    let conn = Connection::from_backend(backend);
    let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let presentation: wp_presentation::WpPresentation =
        globals.bind(&qh, 1..=1, ()).map_err(|e| format!("wp_presentation: {e}"))?;
    // SAFETY: `surface` is the live wl_surface proxy of the Qt Quick window.
    let id = unsafe {
        ObjectId::from_ptr(WlSurface::interface(), surface as *mut wayland_sys::client::wl_proxy)
    }
    .map_err(|_| "invalid wl_surface")?;
    let surface = WlSurface::from_id(&conn, id).map_err(|_| "invalid wl_surface")?;
    let mut state = State;
    queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
    Ok(Tracker { queue, state, presentation, surface })
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wp_presentation::WpPresentation, ()> for State {
    fn event(_: &mut Self, _: &wp_presentation::WpPresentation, event: wp_presentation::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wp_presentation::Event::ClockId { clk_id } = event {
            record::note("presentation_clock", &clk_id.to_string());
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, ()> for State {
    fn event(
        _: &mut Self,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wp_presentation_feedback::Event;
        match event {
            Event::Presented { tv_sec_hi, tv_sec_lo, tv_nsec, refresh, seq_hi, seq_lo, .. } => {
                let secs = ((tv_sec_hi as u64) << 32) | tv_sec_lo as u64;
                let ns = secs * 1_000_000_000 + tv_nsec as u64;
                let seq = ((seq_hi as u64) << 32) | seq_lo as u64;
                record::presented(ns, (refresh > 0).then_some(refresh as u64), Some(seq));
                LAST_PRESENT_NS.fetch_max(ns, Ordering::AcqRel);
            }
            Event::Discarded => record::discarded(record::mono_ns()),
            _ => {}
        }
    }
}
