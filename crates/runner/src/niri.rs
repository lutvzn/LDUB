//! Window placement through niri IPC: float the app window at 960 × 640, focus it,
//! and check it stays focused and on an active workspace. Under labwc and Hyprland
//! see `labwc.rs` and `hypr.rs`.

use crate::{hypr, labwc};
use serde_json::Value;
use std::process::Command;

pub fn compositor() -> &'static str {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    ["labwc", "Hyprland"].into_iter().find(|c| desktop.contains(c)).unwrap_or("niri")
}

fn msg(args: &[&str]) -> Result<String, String> {
    let out = Command::new("niri").arg("msg").args(args).output().map_err(|e| format!("niri msg: {e}"))?;
    if !out.status.success() {
        return Err(format!("niri msg {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn json(args: &[&str]) -> Result<Value, String> {
    let mut a = vec!["--json"];
    a.extend_from_slice(args);
    serde_json::from_str(&msg(&a)?).map_err(|e| format!("niri json: {e}"))
}

pub fn window_of(pid: u32) -> Result<Option<Value>, String> {
    if compositor() == "labwc" {
        return labwc::state(pid);
    }
    if compositor() == "Hyprland" {
        return hypr::state(pid);
    }
    Ok(json(&["windows"])?.as_array().and_then(|w| w.iter().find(|w| w["pid"].as_u64() == Some(pid as u64)).cloned()))
}

pub fn action(args: &[&str]) -> Result<(), String> {
    let mut a = vec!["action"];
    a.extend_from_slice(args);
    msg(&a).map(|_| ())
}

/// Float, size and focus the window.
pub fn place(id: u64, w: i32, h: i32) -> Result<(), String> {
    if compositor() == "labwc" {
        return Ok(());
    }
    if compositor() == "Hyprland" {
        return hypr::place(id, w, h);
    }
    let id = id.to_string();
    action(&["focus-window", "--id", &id])?;
    action(&["move-window-to-floating", "--id", &id])?;
    action(&["set-window-width", "--id", &id, &w.to_string()])?;
    action(&["set-window-height", "--id", &id, &h.to_string()])?;
    action(&["center-window", "--id", &id])?;
    action(&["focus-window", "--id", &id])
}

/// Window state relevant to validity: size, floating, focused, workspace shown.
pub fn state(pid: u32) -> Result<Value, String> {
    let Some(w) = window_of(pid)? else { return Err("window gone".into()) };
    if compositor() != "niri" {
        return Ok(w);
    }
    let ws = json(&["workspaces"])?;
    let active = ws.as_array().and_then(|a| a.iter().find(|x| x["id"] == w["workspace_id"])).map(|x| x["is_active"].clone());
    Ok(serde_json::json!({
        "id": w["id"], "app_id": w["app_id"], "size": w["layout"]["window_size"],
        "pos": w["layout"]["tile_pos_in_workspace_view"], "floating": w["is_floating"],
        "focused": w["is_focused"], "workspace_active": active,
    }))
}

/// Problems with a window state for a timed run.
pub fn problems(s: &Value, w: i32, h: i32) -> Vec<String> {
    let mut p = Vec::new();
    if !s["size"].is_null() && s["size"] != serde_json::json!([w, h]) {
        p.push(format!("window size {} is not {w}x{h}", s["size"]));
    }
    if s["focused"] != true {
        p.push("window lost focus".into());
    }
    if s["workspace_active"] != true {
        p.push("window workspace hidden".into());
    }
    p
}

pub fn outputs() -> Result<Value, String> {
    if compositor() == "Hyprland" {
        return hypr::monitors();
    }
    if compositor() == "labwc" {
        let out = Command::new("wlr-randr").arg("--json").output().map_err(|e| format!("wlr-randr: {e}"))?;
        return serde_json::from_slice(&out.stdout).map_err(|e| format!("wlr-randr json: {e}"));
    }
    json(&["outputs"])
}

pub fn version() -> Option<String> {
    let out = Command::new(compositor()).arg("--version").output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
