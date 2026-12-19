//! GPU modes: which device the apps render on, set through each toolkit's standard
//! switches, plus the NVIDIA process monitor used to verify and measure it.

use serde_json::{Value, json};
use std::path::Path;

pub const MODES: [&str; 5] = ["default", "intel", "amd", "nvidia", "cpu"];
const EGL_MESA: &str = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";
const EGL_NVIDIA: &str = "/usr/share/glvnd/egl_vendor.d/10_nvidia.json";
const VK_LAVAPIPE: &str = "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json";
const VK_INTEL: &str = "/usr/share/vulkan/icd.d/intel_icd.x86_64.json";
const VK_AMD: &str = "/usr/share/vulkan/icd.d/radeon_icd.x86_64.json";
const VK_NVIDIA: &str = "/usr/share/vulkan/icd.d/nvidia_icd.x86_64.json";

/// PCI slot of the first DRM card bound to one of `drivers`.
fn card(drivers: &[&str]) -> Option<String> {
    let mut cards: Vec<_> = std::fs::read_dir("/sys/class/drm").ok()?.flatten().map(|e| e.path()).collect();
    cards.sort();
    cards.iter().filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("card") && !n.to_string_lossy().contains('-'))).find_map(|p| {
        let dev = p.join("device");
        let driver = std::fs::read_link(dev.join("driver")).ok()?.file_name()?.to_string_lossy().to_string();
        drivers.contains(&driver.as_str()).then_some(())?;
        Some(std::fs::canonicalize(&dev).ok()?.file_name()?.to_string_lossy().to_string())
    })
}

/// Environment for the app process and the PCI slot it must render on (None: no GPU).
/// Each mode exposes only its own device's Vulkan and EGL drivers: a mapped NVIDIA driver alone
/// adds 40-70 MiB of PSS, whichever GPU renders. Rune's adapter is also named, so a wrong one fails.
pub fn setup(mode: &str) -> Result<Value, String> {
    let need = |p: &str| if Path::new(p).exists() { Ok(p.to_string()) } else { Err(format!("{mode}: missing {p}")) };
    let (env, pdev): (Vec<(&str, String)>, Option<String>) = match mode {
        "default" => (vec![], None),
        "intel" => {
            let slot = card(&["i915", "xe"]).ok_or("intel: no i915/xe GPU")?;
            (vec![
                ("VK_DRIVER_FILES", need(VK_INTEL)?), ("__EGL_VENDOR_LIBRARY_FILENAMES", need(EGL_MESA)?),
                ("WGPU_ADAPTER_NAME", "Intel".into()),
            ], Some(slot))
        }
        "amd" => {
            let slot = card(&["amdgpu"]).ok_or("amd: no amdgpu GPU")?;
            (vec![
                ("VK_DRIVER_FILES", need(VK_AMD)?), ("__EGL_VENDOR_LIBRARY_FILENAMES", need(EGL_MESA)?),
                ("WGPU_ADAPTER_NAME", "AMD".into()),
            ], Some(slot))
        }
        "nvidia" => {
            let slot = card(&["nvidia"]).ok_or("nvidia: no GPU bound to the nvidia driver")?;
            (vec![
                ("__NV_PRIME_RENDER_OFFLOAD", "1".into()), ("__GLX_VENDOR_LIBRARY_NAME", "nvidia".into()),
                ("VK_DRIVER_FILES", need(VK_NVIDIA)?), ("__EGL_VENDOR_LIBRARY_FILENAMES", need(EGL_NVIDIA)?),
                ("WGPU_ADAPTER_NAME", "NVIDIA".into()),
            ], Some(slot))
        }
        // Only Mesa's software drivers are visible; each app keeps its usual renderer.
        // Rune would otherwise idle on its CPU painter, which has no Wayland presentation feedback.
        "cpu" => (vec![
            ("VK_DRIVER_FILES", need(VK_LAVAPIPE)?), ("LIBGL_ALWAYS_SOFTWARE", "1".into()),
            ("__EGL_VENDOR_LIBRARY_FILENAMES", need(EGL_MESA)?), ("WGPU_ADAPTER_NAME", "llvmpipe".into()),
            ("RUNE_CPU_FIRST", "off".into()),
        ], None),
        _ => return Err(format!("unknown GPU mode {mode}; one of {}", MODES.join(", "))),
    };
    let env: serde_json::Map<String, Value> = env.into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    Ok(json!({"mode": mode, "env": env, "pdev": pdev}))
}

pub fn env_of(setup: &Value) -> Vec<(String, String)> {
    setup["env"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default()
}

/// `nvidia-smi pmon -s u` lines (None without nvidia-smi). `count` samples, one per second.
pub fn pmon(count: u32) -> Option<std::process::Child> {
    std::process::Command::new("nvidia-smi")
        .args(["pmon", "-s", "u", "-d", "1", "-c", &count.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()
}

pub fn pmon_lines(child: std::process::Child) -> Value {
    child.wait_with_output().ok().map_or(Value::Null, |o| json!(String::from_utf8_lossy(&o.stdout).lines().collect::<Vec<_>>()))
}

/// SM % of `pid` in each pmon row that lists it ("-" means idle: 0).
pub fn pmon_sm(lines: &Value, pid: u64) -> Vec<f64> {
    lines.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|l| !l.starts_with('#')).filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.len() > 3 && f[1].parse() == Ok(pid)).then(|| f[3].parse().unwrap_or(0.0))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pmon_rows_of_one_process() {
        let lines = json!([
            "# gpu         pid   type     sm    mem    enc    dec    jpg    ofa    command ",
            "    0       2956     G      -      -      -      -      -      -    niri           ",
            "    0    1201113     G     10      0      -      -      -      -    ldub-qt6       ",
            "    0    1201113     G      -      -      -      -      -      -    ldub-qt6       ",
            "    0          -     -      -      -      -      -      -      -    -              ",
        ]);
        assert_eq!(pmon_sm(&lines, 1201113), vec![10.0, 0.0]);
        assert!(pmon_sm(&lines, 42).is_empty());
        assert!(pmon_sm(&Value::Null, 42).is_empty());
    }

    #[test]
    fn modes_set_their_switches() {
        assert!(setup("bogus").is_err());
        assert_eq!(env_of(&setup("default").unwrap()), vec![]);
        if Path::new(VK_LAVAPIPE).exists() && Path::new(EGL_MESA).exists() {
            let s = setup("cpu").unwrap();
            assert!(s["pdev"].is_null());
            assert!(env_of(&s).contains(&("LIBGL_ALWAYS_SOFTWARE".into(), "1".into())));
        }
    }
}
