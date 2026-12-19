//! A minimal input method through `zwp_input_method_v2`, for the input-method check.
//! When a text field is focused, it shows a preedit the way a Japanese IME does,
//! waits, then commits the converted text: the same requests fcitx5 sends on wlroots.

use std::time::{Duration, Instant};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2 as Manager,
    zwp_input_method_v2::{self as im, ZwpInputMethodV2 as Im},
};

#[derive(Default)]
struct State {
    pending_active: bool,
    active: bool,
    serial: u32,
    unavailable: bool,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore Manager);

impl Dispatch<Im, ()> for State {
    fn event(s: &mut Self, _: &Im, event: im::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            im::Event::Activate => s.pending_active = true,
            im::Event::Deactivate => s.pending_active = false,
            im::Event::Done => {
                s.serial += 1;
                s.active = s.pending_active;
            }
            im::Event::Unavailable => s.unavailable = true,
            _ => {}
        }
    }
}

/// `ime PREEDIT COMMIT [HOLD_SECS]`: wait up to 10 s for a focused text field, show PREEDIT
/// for HOLD_SECS, then commit COMMIT. Prints each step.
pub fn cli(args: &[String]) -> Result<(), String> {
    let (Some(preedit), Some(commit)) = (args.first(), args.get(1)) else { return Err("usage: ime PREEDIT COMMIT [HOLD_SECS]".into()) };
    let hold = Duration::from_secs_f64(args.get(2).and_then(|h| h.parse().ok()).unwrap_or(1.5));
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).map_err(|e| format!("wl_seat: {e}"))?;
    let manager: Manager = globals.bind(&qh, 1..=1, ()).map_err(|_| "compositor has no zwp_input_method_manager_v2")?;
    let input = manager.get_input_method(&seat, &qh, ());
    let mut s = State::default();
    let t0 = Instant::now();
    while !s.active {
        if s.unavailable {
            return Err("another input method is already running".into());
        }
        if t0.elapsed() > Duration::from_secs(10) {
            return Err("no text field was focused within 10 s".into());
        }
        queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("activated");
    let len = preedit.len() as i32;
    input.set_preedit_string(preedit.clone(), len, len);
    input.commit(s.serial);
    queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
    println!("preedit: {preedit}");
    std::thread::sleep(hold);
    queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
    input.commit_string(commit.clone());
    input.commit(s.serial);
    queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
    println!("committed: {commit}");
    std::thread::sleep(Duration::from_millis(300));
    input.destroy();
    queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
    Ok(())
}
