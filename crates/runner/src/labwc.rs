//! Window state under labwc through `zwlr_foreign_toplevel_manager_v1`. labwc stacks
//! windows and focuses new ones, so there is nothing to place. The protocol reports
//! no geometry: window size is checked by screenshot, not per run.

use serde_json::{Value, json};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as handle, ZwlrForeignToplevelHandleV1 as Handle},
    zwlr_foreign_toplevel_manager_v1::{self as manager, ZwlrForeignToplevelManagerV1 as Manager},
};

const MINIMIZED: u32 = 1;
const ACTIVATED: u32 = 2;

#[derive(Default)]
struct Toplevel {
    id: u32,
    app_id: String,
    states: Vec<u32>,
    on_output: bool,
}

#[derive(Default)]
struct List(Vec<Toplevel>);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for List {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(List: ignore wl_output::WlOutput);

impl Dispatch<Manager, ()> for List {
    fn event(list: &mut Self, _: &Manager, event: manager::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let manager::Event::Toplevel { toplevel } = event {
            list.0.push(Toplevel { id: toplevel.id().protocol_id(), ..Default::default() });
        }
    }
    event_created_child!(List, Manager, [manager::EVT_TOPLEVEL_OPCODE => (Handle, ())]);
}

impl Dispatch<Handle, ()> for List {
    fn event(list: &mut Self, h: &Handle, event: handle::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(t) = list.0.iter_mut().find(|t| t.id == h.id().protocol_id()) else { return };
        match event {
            handle::Event::AppId { app_id } => t.app_id = app_id,
            handle::Event::State { state } => t.states = state.chunks_exact(4).map(|c| u32::from_ne_bytes(c.try_into().unwrap())).collect(),
            handle::Event::OutputEnter { .. } => t.on_output = true,
            handle::Event::OutputLeave { .. } => t.on_output = false,
            _ => {}
        }
    }
}

fn toplevels() -> Result<Vec<Toplevel>, String> {
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init::<List>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    // Bound so the compositor can send output_enter.
    let _output: wl_output::WlOutput = globals.bind(&qh, 1..=4, ()).map_err(|e| e.to_string())?;
    let _manager: Manager = globals.bind(&qh, 1..=3, ()).map_err(|e| format!("foreign toplevel: {e}"))?;
    let mut list = List::default();
    for _ in 0..2 {
        queue.roundtrip(&mut list).map_err(|e| e.to_string())?;
    }
    Ok(list.0)
}

/// The window of `pid`, matched by app id: `ldub-gtk4` opens `dev.ldub.gtk4`.
pub fn state(pid: u32) -> Result<Option<Value>, String> {
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).map_err(|e| format!("pid {pid}: {e}"))?;
    let app_id = comm.trim().replacen("ldub-", "dev.ldub.", 1);
    let mut found = toplevels()?.into_iter().filter(|t| t.app_id == app_id);
    let Some(t) = found.next() else { return Ok(None) };
    if found.next().is_some() {
        return Err(format!("more than one {app_id} window"));
    }
    Ok(Some(json!({
        "id": t.id, "app_id": t.app_id, "size": null, "floating": true,
        "focused": t.states.contains(&ACTIVATED),
        "workspace_active": t.on_output && !t.states.contains(&MINIMIZED),
    })))
}
