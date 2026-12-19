//! Machine and build metadata recorded once per suite.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::Command;

fn read(p: &str) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

fn cmd(c: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(c).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn or_reason(v: Option<String>, why: &str) -> Value {
    v.map_or(json!({"value": null, "reason": why}), Value::String)
}

/// SHA-256 of each asset, checked against assets/SHA256SUMS.
pub fn asset_hashes(dir: &Path) -> Result<Value, String> {
    let sums = std::fs::read_to_string(dir.join("SHA256SUMS")).map_err(|e| format!("SHA256SUMS: {e}"))?;
    let mut out = serde_json::Map::new();
    for line in sums.lines() {
        let Some((want, file)) = line.split_once("  ") else { continue };
        let bytes = std::fs::read(dir.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let got = format!("{:x}", Sha256::digest(&bytes));
        if got != want {
            return Err(format!("{file}: hash {got} does not match SHA256SUMS"));
        }
        out.insert(file.to_string(), Value::String(got));
    }
    if out.len() != 2 * ldub_workload::ASSETS.len() {
        return Err(format!("SHA256SUMS lists {} files, expected {}", out.len(), 2 * ldub_workload::ASSETS.len()));
    }
    Ok(Value::Object(out))
}

/// Hash of the sources that define the build (the repo is not under version control).
pub fn source_revision(repo: &Path) -> Value {
    let mut files = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && name != ".cargo" || name == "target" || name == "results" {
                continue;
            }
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    walk(repo, &mut files);
    files.sort();
    let mut h = Sha256::new();
    for f in &files {
        if let Ok(b) = std::fs::read(f) {
            h.update(f.strip_prefix(repo).unwrap_or(f).to_string_lossy().as_bytes());
            h.update(&b);
        }
    }
    let git = cmd("git", &["-C", &repo.to_string_lossy(), "rev-parse", "HEAD"]);
    json!({"source_sha256": format!("{:x}", h.finalize()), "files": files.len(), "git": git})
}

pub fn collect(repo: &Path, bin_dir: &Path) -> Value {
    let cpu = read("/proc/cpuinfo")
        .and_then(|s| s.lines().find(|l| l.starts_with("model name")).map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string()));
    let mut gpus = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
        let mut cards: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        cards.sort();
        for c in cards {
            let name = c.file_name().unwrap().to_string_lossy().to_string();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let dev = c.join("device");
            let driver = std::fs::read_link(dev.join("driver")).ok().and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_string()));
            let uevent = std::fs::read_to_string(dev.join("uevent")).unwrap_or_default();
            let slot = uevent.lines().find_map(|l| l.strip_prefix("PCI_SLOT_NAME=")).map(String::from);
            let name_lspci = slot.as_deref().and_then(|s| cmd("lspci", &["-s", s]));
            gpus.push(json!({"card": name, "driver": driver, "pci": slot, "name": name_lspci,
                "boot_vga": std::fs::read_to_string(dev.join("boot_vga")).ok().map(|s| s.trim() == "1")}));
        }
    }
    let os = read("/etc/os-release").and_then(|s| {
        s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string())
    });
    let packages = cmd(
        "rpm",
        &["-q", "gtk4", "qt6-qtbase", "qt6-qtdeclarative", "qt6-qtsvg", "qt6-qtwayland", "mesa-dri-drivers",
          "mesa-vulkan-drivers", "mesa-libEGL", "vulkan-loader", "nvidia-driver", "glibc"],
    );
    let power = read("/sys/firmware/acpi/platform_profile");
    let governor = read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor");
    let epp = read("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference");
    let ac = ac_online();
    json!({
        "type": "meta",
        "workload_version": ldub_workload::WORKLOAD_VERSION,
        "runner_version": env!("CARGO_PKG_VERSION"),
        "revision": source_revision(repo),
        "build": read(&bin_dir.join("BUILDINFO").to_string_lossy()).map(|s| serde_json::from_str::<Value>(&s).unwrap_or(Value::String(s))),
        "cpu": or_reason(cpu, "no /proc/cpuinfo model name"),
        "logical_cpus": std::thread::available_parallelism().map(|n| n.get()).ok(),
        "gpus": gpus,
        "os": or_reason(os, "no /etc/os-release"),
        "kernel": cmd("uname", &["-r"]),
        "packages": packages.map(|p| p.lines().map(String::from).collect::<Vec<_>>()),
        "compositor": niri_info(),
        "power": {
            "platform_profile": or_reason(power, "no ACPI platform_profile"),
            "governor": governor, "energy_performance_preference": epp, "ac_online": ac,
        },
        "session": {
            "wayland_display": std::env::var("WAYLAND_DISPLAY").ok(),
            "xdg_session_type": std::env::var("XDG_SESSION_TYPE").ok(),
            "renderer_env": renderer_env(),
            "reduced_motion": cmd("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"]),
        },
        "protocol": {
            "window": [ldub_workload::WINDOW_W, ldub_workload::WINDOW_H], "warmup_s": ldub_workload::WARMUP_S,
            "measure_s": ldub_workload::MEASURE_S, "sample_ms": ldub_workload::SAMPLE_MS,
            "clock": "CLOCK_MONOTONIC", "clk_tck": clk_tck(),
        },
    })
}

fn renderer_env() -> Value {
    let keys = ["GSK_RENDERER", "QSG_RHI_BACKEND", "QT_QUICK_BACKEND", "RUNE_GPU_BACKEND", "RUNE_CPU_FIRST",
                "WGPU_ADAPTER_NAME", "DRI_PRIME", "MESA_VK_DEVICE_SELECT", "LIBGL_ALWAYS_SOFTWARE"];
    Value::Object(keys.iter().map(|k| (k.to_string(), json!(std::env::var(k).ok()))).collect())
}

fn niri_info() -> Value {
    let outputs = crate::niri::outputs().ok();
    json!({"name": crate::niri::compositor(), "version": crate::niri::version(), "outputs": outputs})
}

pub fn clk_tck() -> u64 {
    // SAFETY: sysconf has no preconditions.
    unsafe { libc::sysconf(libc::_SC_CLK_TCK) as u64 }
}

/// "1" on AC power, "0" on battery, None without a mains supply entry.
pub fn ac_online() -> Option<String> {
    let read = |p: &std::path::Path| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    std::fs::read_dir("/sys/class/power_supply").ok()?.flatten().find_map(|e| {
        let p = e.path();
        (read(&p.join("type")).as_deref() == Some("Mains")).then(|| read(&p.join("online"))).flatten()
    })
}
