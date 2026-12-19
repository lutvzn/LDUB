//! Real pointer input through `zwlr_virtual_pointer_v1`, for the manual
//! interaction checks (PLAN.md step 3). Coordinates are window-local logical px.

use std::time::{Duration, Instant};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_output, wl_pointer, wl_registry};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as Manager,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer,
};

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(State: ignore wl_output::WlOutput);
delegate_noop!(State: ignore Manager);
delegate_noop!(State: ignore Pointer);

const BTN_LEFT: u32 = 0x110;

pub struct Device {
    conn: Connection,
    queue: wayland_client::EventQueue<State>,
    ptr: Pointer,
    origin: (f64, f64),
    extent: (u32, u32),
    t0: Instant,
}

impl Device {
    /// A virtual pointer on the (single) output showing the window of `pid`.
    pub fn new(pid: u32) -> Result<Device, String> {
        let s = crate::niri::state(pid)?;
        let pos: Vec<f64> = s["pos"].as_array().map(|a| a.iter().filter_map(|v| v.as_f64()).collect()).unwrap_or_default();
        if pos.len() != 2 {
            return Err("window position unknown (is it on a visible workspace?)".into());
        }
        let outputs = crate::niri::outputs()?;
        let logical = outputs.as_object().and_then(|m| m.values().find_map(|o| o["logical"].as_object().cloned())).ok_or("no output")?;
        let extent = (logical["width"].as_u64().unwrap_or(1920) as u32, logical["height"].as_u64().unwrap_or(1080) as u32);
        let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globals, queue) = registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let output: wl_output::WlOutput = globals.bind(&qh, 1..=4, ()).map_err(|e| e.to_string())?;
        let mgr: Manager = globals.bind(&qh, 2..=2, ()).map_err(|e| format!("virtual pointer: {e}"))?;
        let ptr = mgr.create_virtual_pointer_with_output(None, Some(&output), &qh, ());
        Ok(Device { conn, queue, ptr, origin: (pos[0], pos[1]), extent, t0: Instant::now() })
    }

    fn ms(&self) -> u32 {
        self.t0.elapsed().as_millis() as u32
    }

    fn sync(&mut self, pause_ms: u64) {
        let _ = self.queue.roundtrip(&mut State);
        let _ = self.conn.flush();
        std::thread::sleep(Duration::from_millis(pause_ms));
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        let (gx, gy) = (self.origin.0 + x, self.origin.1 + y);
        self.ptr.motion_absolute(self.ms(), gx.round() as u32, gy.round() as u32, self.extent.0, self.extent.1);
        self.ptr.frame();
        self.sync(40);
    }

    fn button(&mut self, pressed: bool) {
        let state = if pressed { wl_pointer::ButtonState::Pressed } else { wl_pointer::ButtonState::Released };
        self.ptr.button(self.ms(), BTN_LEFT, state);
        self.ptr.frame();
        self.sync(40);
    }

    pub fn click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.button(true);
        self.button(false);
    }

    pub fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        // Hover first: a press that arrives with the pointer's entry can miss the grab.
        self.move_to(from.0 + 2.0, from.1);
        self.move_to(from.0, from.1);
        self.button(true);
        for i in 1..=20 {
            let f = i as f64 / 20.0;
            self.ptr.motion_absolute(
                self.ms(),
                (self.origin.0 + from.0 + (to.0 - from.0) * f).round() as u32,
                (self.origin.1 + from.1 + (to.1 - from.1) * f).round() as u32,
                self.extent.0,
                self.extent.1,
            );
            self.ptr.frame();
            self.sync(16);
        }
        self.button(false);
    }

    /// `clicks` wheel detents down (negative: up).
    pub fn scroll(&mut self, x: f64, y: f64, clicks: i32) {
        self.move_to(x, y);
        for _ in 0..clicks.unsigned_abs() {
            let s = clicks.signum();
            self.ptr.axis_source(wl_pointer::AxisSource::Wheel);
            self.ptr.axis_discrete(self.ms(), wl_pointer::Axis::VerticalScroll, 15.0 * s as f64, s);
            self.ptr.frame();
            self.sync(30);
        }
    }
}

/// `pointer PID move X Y | click X Y | drag X1 Y1 X2 Y2 | scroll X Y CLICKS`
pub fn cli(args: &[String]) -> Result<(), String> {
    let n = |i: usize| -> Result<f64, String> {
        args.get(i).and_then(|v| v.parse().ok()).ok_or_else(|| format!("argument {i} must be a number"))
    };
    let pid = n(0)? as u32;
    let mut d = Device::new(pid)?;
    match args.get(1).map(String::as_str) {
        Some("move") => d.move_to(n(2)?, n(3)?),
        Some("click") => d.click(n(2)?, n(3)?),
        Some("drag") => d.drag((n(2)?, n(3)?), (n(4)?, n(5)?)),
        Some("scroll") => d.scroll(n(2)?, n(3)?, n(4)? as i32),
        _ => return Err("pointer PID move X Y | click X Y | drag X1 Y1 X2 Y2 | scroll X Y CLICKS".into()),
    }
    Ok(())
}
