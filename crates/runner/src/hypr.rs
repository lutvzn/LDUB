//! Window placement and state under Hyprland through `hyprctl` (Lua dispatch syntax).

use serde_json::{Value, json};
use std::process::Command;

fn hyprctl(args: &[&str]) -> Result<String, String> {
    let out = Command::new("hyprctl").args(args).output().map_err(|e| format!("hyprctl: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        return Err(format!("hyprctl {}: {}", args.join(" "), text.trim()));
    }
    Ok(text)
}

fn query(what: &str) -> Result<Value, String> {
    serde_json::from_str(&hyprctl(&["-j", what])?).map_err(|e| format!("hyprctl json: {e}"))
}

pub fn monitors() -> Result<Value, String> {
    query("monitors")
}

pub fn state(pid: u32) -> Result<Option<Value>, String> {
    let clients = query("clients")?;
    let Some(c) = clients.as_array().and_then(|a| a.iter().find(|c| c["pid"] == pid)) else { return Ok(None) };
    Ok(Some(window(c, &monitors()?)))
}

fn window(c: &Value, monitors: &Value) -> Value {
    let shown = monitors.as_array().is_some_and(|a| a.iter().any(|m| m["id"] == c["monitor"] && m["activeWorkspace"]["id"] == c["workspace"]["id"]));
    json!({
        "id": pid_of(c), "app_id": c["class"], "size": c["size"], "pos": c["at"], "floating": c["floating"],
        "focused": c["focusHistoryID"] == 0, "workspace_active": shown && c["mapped"] == true && c["hidden"] == false,
    })
}

// Dispatchers select windows by pid, so the pid doubles as the window id.
fn pid_of(c: &Value) -> u64 {
    c["pid"].as_u64().unwrap_or(0)
}

/// Float, size, centre and focus the window of `pid`.
pub fn place(pid: u64, w: i32, h: i32) -> Result<(), String> {
    for call in [
        format!("hl.dsp.window.float({{ action = 'on', window = 'pid:{pid}' }})"),
        format!("hl.dsp.window.resize({{ x = {w}, y = {h}, window = 'pid:{pid}' }})"),
        format!("hl.dsp.window.center({{ window = 'pid:{pid}' }})"),
        format!("hl.dsp.focus({{ window = 'pid:{pid}' }})"),
    ] {
        let reply = hyprctl(&["dispatch", &call])?;
        if reply.trim() != "ok" {
            return Err(format!("hyprctl dispatch {call}: {}", reply.trim()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_state() {
        let c = json!({"pid": 7, "class": "dev.ldub.gtk4", "size": [960, 640], "at": [480, 908], "floating": true,
            "focusHistoryID": 0, "mapped": true, "hidden": false, "monitor": 0, "workspace": {"id": 1}});
        let mut m = json!([{"id": 0, "activeWorkspace": {"id": 1}}]);
        let s = window(&c, &m);
        assert_eq!((&s["id"], &s["size"], &s["focused"], &s["workspace_active"]), (&json!(7), &json!([960, 640]), &json!(true), &json!(true)));
        m[0]["activeWorkspace"]["id"] = json!(2);
        assert_eq!(window(&c, &m)["workspace_active"], json!(false));
    }
}
