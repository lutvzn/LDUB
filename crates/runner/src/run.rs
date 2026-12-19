//! One timed run: launch a fresh app process, wait until it is visible with assets
//! loaded, place its window, warm up, sample every 250 ms, collect its buffered
//! events after it quits, and judge validity.

use crate::{gpu, meta, niri, procfs, report};
use ldub_workload::{self as wl, Page, record::mono_ns};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub struct Config {
    pub bin_dir: PathBuf,
    pub out_dir: PathBuf,
    pub warmup_s: f64,
    pub measure_s: f64,
    /// `gpu::setup` of the GPU mode.
    pub gpu: Value,
}

pub struct Spec {
    pub app: String,
    pub page: Page,
    pub rep: u32,
    pub attempt: u32,
    pub order: u32,
}

impl Spec {
    pub fn id(&self) -> String {
        format!("{}-{}-r{}-a{}", self.app, self.page.id(), self.rep, self.attempt)
    }
}

pub struct Outcome {
    pub status: String,
    pub reasons: Vec<String>,
    pub records: Vec<Value>,
}

/// Sleep until an absolute CLOCK_MONOTONIC time.
pub fn sleep_until(ns: u64) {
    let ts = libc::timespec { tv_sec: (ns / 1_000_000_000) as libc::time_t, tv_nsec: (ns % 1_000_000_000) as libc::c_long };
    loop {
        // SAFETY: valid timespec; a null remainder is allowed with TIMER_ABSTIME.
        let r = unsafe { libc::clock_nanosleep(libc::CLOCK_MONOTONIC, libc::TIMER_ABSTIME, &ts, std::ptr::null_mut()) };
        if r != libc::EINTR {
            break;
        }
    }
}

fn process_cpu_ns() -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: valid out-pointer.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

fn exited(child: &mut Child) -> Option<i32> {
    child.try_wait().ok().flatten().map(|s| s.code().unwrap_or(-1))
}

fn stop(child: &mut Child, grace: Duration) -> (Option<i32>, bool) {
    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        if let Some(c) = exited(child) {
            return (Some(c), true);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // SAFETY: plain signal to our own child.
    unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
    std::thread::sleep(Duration::from_secs(2));
    if exited(child).is_none() {
        let _ = child.kill();
    }
    (child.wait().ok().and_then(|s| s.code()), false)
}

/// Launch, place and wait for READY. Shared by timed runs and screenshots.
pub struct Launched {
    pub child: Child,
    pub ready: Value,
    pub window: Value,
    pub reasons: Vec<String>,
    pub configured_ns: u64,
}

pub fn launch(bin_dir: &Path, env: &[(String, String)], app: &str, page: Page, events: &Path, stderr: &Path, quit_after: f64) -> Result<Launched, (Option<Child>, String)> {
    let exe = bin_dir.join(format!("ldub-{app}"));
    let mut child = Command::new(&exe)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .args(["--page", page.id(), "--events"])
        .arg(events)
        .args(["--quit-after", &format!("{quit_after}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(std::fs::File::create(stderr).map_err(|e| (None, format!("stderr log: {e}")))?)
        .spawn()
        .map_err(|e| (None, format!("spawn {}: {e}", exe.display())))?;
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(j) = line.strip_prefix("LDUB-READY ") {
                let _ = tx.send(j.to_string());
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(45);
    let ready = loop {
        if let Ok(j) = rx.recv_timeout(Duration::from_millis(100)) {
            break serde_json::from_str::<Value>(&j).map_err(|e| (None, format!("bad READY line: {e}")))?;
        }
        if let Some(code) = exited(&mut child) {
            return Err((Some(child), format!("app exited before ready (code {code})")));
        }
        if Instant::now() > deadline {
            return Err((Some(child), "app never reported ready".into()));
        }
    };
    let mut reasons = Vec::new();
    let pid = child.id();
    let deadline = Instant::now() + Duration::from_secs(10);
    let win = loop {
        match niri::window_of(pid) {
            Ok(Some(w)) => break w,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => return Err((Some(child), "no niri window for the app".into())),
            Err(e) => return Err((Some(child), e)),
        }
    };
    let id = win["id"].as_u64().unwrap_or(0);
    let mut state = Value::Null;
    for _ in 0..3 {
        if let Err(e) = niri::place(id, wl::WINDOW_W, wl::WINDOW_H) {
            reasons.push(e);
        }
        std::thread::sleep(Duration::from_millis(400));
        state = niri::state(pid).unwrap_or(Value::Null);
        if niri::problems(&state, wl::WINDOW_W, wl::WINDOW_H).is_empty() {
            reasons.clear();
            break;
        }
    }
    reasons.extend(niri::problems(&state, wl::WINDOW_W, wl::WINDOW_H).into_iter().map(|p| format!("at start: {p}")));
    Ok(Launched { child, ready, window: state, reasons, configured_ns: mono_ns() })
}

pub fn run(cfg: &Config, spec: &Spec) -> Outcome {
    let id = spec.id();
    let dir = cfg.out_dir.join("runs").join(&id);
    let _ = std::fs::create_dir_all(&dir);
    let events_path = dir.join("events.jsonl");
    let _ = std::fs::remove_file(&events_path);
    // The app quits on its own a little after the window closes, then flushes.
    let quit_after = cfg.warmup_s + cfg.measure_s + 3.0;
    let mut records = vec![json!({
        "type": "run_start", "run": id, "app": spec.app, "page": spec.page.id(), "rep": spec.rep,
        "attempt": spec.attempt, "order": spec.order, "clk_tck": crate::meta::clk_tck(),
        "launched_ns": mono_ns(), "warmup_s": cfg.warmup_s, "measure_s": cfg.measure_s,
        "gpu": cfg.gpu, "ac_online": meta::ac_online(),
    })];
    let mut runtime_reasons: Vec<String> = Vec::new();
    let mut end = json!({"type": "run_end", "run": id});

    let launched = launch(&cfg.bin_dir, &gpu::env_of(&cfg.gpu), &spec.app, spec.page, &events_path, &dir.join("stderr.log"), quit_after);
    let mut child = match launched {
        Ok(l) => {
            runtime_reasons.extend(l.reasons);
            records[0]["pid"] = json!(l.child.id());
            records[0]["ready"] = l.ready;
            end["window_start"] = l.window;
            let mut child = l.child;
            let pid = child.id();
            let measure_start = l.configured_ns + (cfg.warmup_s * 1e9) as u64;
            let n = (cfg.measure_s * 1000.0 / wl::SAMPLE_MS as f64).round() as u64;
            let mut samples = Vec::with_capacity(n as usize + 1);
            // Which processes hold an NVIDIA context, taken during the warmup.
            end["pmon_warmup"] = gpu::pmon(1).map_or(Value::Null, gpu::pmon_lines);
            sleep_until(measure_start);
            let monitor = (cfg.gpu["mode"] == "nvidia").then(|| gpu::pmon(cfg.measure_s as u32)).flatten();
            let cpu0 = process_cpu_ns();
            for k in 0..=n {
                let at = measure_start + k * wl::SAMPLE_MS * 1_000_000;
                sleep_until(at);
                samples.push(procfs::sample(pid, mono_ns()));
                if exited(&mut child).is_some() {
                    runtime_reasons.push("app exited during measurement".into());
                    break;
                }
            }
            let runner_cpu = process_cpu_ns() - cpu0;
            if let Some(m) = monitor {
                end["pmon"] = gpu::pmon_lines(m);
            }
            end["runner_cpu_ms_per_sample"] = json!(runner_cpu as f64 / 1e6 / samples.len().max(1) as f64);
            match niri::state(pid) {
                Ok(s) => {
                    runtime_reasons.extend(niri::problems(&s, wl::WINDOW_W, wl::WINDOW_H).into_iter().map(|p| format!("at end: {p}")));
                    end["window_end"] = s;
                }
                Err(e) => runtime_reasons.push(format!("at end: {e}")),
            }
            for s in samples {
                records.push(json!({
                    "type": "sample", "run": id, "ns": s.ns, "cpu_ticks": s.cpu_ticks, "rss_kb": s.rss_kb,
                    "pss_kb": s.pss_kb, "drm": s.drm.iter().map(procfs::DrmClient::to_json).collect::<Vec<_>>(),
                }));
            }
            Some(child)
        }
        Err((child, e)) => {
            runtime_reasons.push(e);
            child
        }
    };
    if let Some(c) = child.as_mut() {
        let (code, clean) = stop(c, Duration::from_secs(20));
        end["exit_code"] = json!(code);
        if !clean {
            runtime_reasons.push("app did not quit by itself".into());
        }
    }
    match std::fs::read_to_string(&events_path) {
        Ok(text) => {
            for line in text.lines() {
                if let Ok(mut v) = serde_json::from_str::<Value>(line) {
                    let o = v.as_object_mut().unwrap();
                    o.insert("type".into(), json!("event"));
                    o.insert("run".into(), json!(id));
                    records.push(v);
                }
            }
        }
        Err(e) => runtime_reasons.push(format!("no events file: {e}")),
    }
    end["ac_online"] = json!(meta::ac_online());
    end["runtime_reasons"] = json!(runtime_reasons);
    records.push(end);
    let mut r = report::Run { start: records[0].clone(), ..report::Run::default() };
    for v in &records[1..] {
        match v["type"].as_str() {
            Some("sample") => r.samples.push(v.clone()),
            Some("event") => r.events.push(v.clone()),
            Some("run_end") => r.end = Some(v.clone()),
            _ => {}
        }
    }
    let (status, reasons) = report::status(&r);
    let last = records.last_mut().unwrap();
    last["status"] = json!(status);
    last["reasons"] = json!(reasons);
    Outcome { status: status.into(), reasons, records }
}

pub fn append(path: &Path, records: &[Value]) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    let mut buf = String::new();
    for r in records {
        buf.push_str(&r.to_string());
        buf.push('\n');
    }
    f.write_all(buf.as_bytes())?;
    f.sync_data()
}
