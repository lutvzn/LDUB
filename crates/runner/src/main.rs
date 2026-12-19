//! `ldub-runner`: launches the LDUB apps one fresh process per run, samples them
//! from /proc, and writes raw JSON Lines plus CSV summaries.

mod gpu;
mod hypr;
mod ime;
mod labwc;
mod meta;
mod niri;
mod pointer;
mod procfs;
mod report;
mod run;

use ldub_workload::{self as wl, Page};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const APPS: [&str; 3] = ["gtk4", "qt6", "rune"];

const USAGE: &str = "usage:
  ldub-runner suite [--out DIR] [--repeats N] [--apps a,b] [--pages p,q] [--attempts N] [--gpu MODE]
                    [--warmup S] [--measure S]
      Full protocol (3 apps x 7 pages x 3 repeats, 5 s warmup, 15 s measured, rotating framework order). Resumes an
      existing DIR. Writes DIR/raw.jsonl, DIR/summary.csv and DIR/runs.csv.
      MODE: default (toolkit choice), intel, nvidia or cpu (Mesa software drivers only).
  ldub-runner run --app APP --page PAGE [--out DIR] [--warmup S] [--measure S] [--gpu MODE]
      One run, printing its metrics.
  ldub-runner probe [--out DIR]
      Feasibility check: Baseline and Motion in every app with a short window.
  ldub-runner summarize RAW.jsonl [--out DIR]
      Regenerate summary.csv and runs.csv from raw data.
  ldub-runner shots [--out DIR] [--apps a,b] [--pages p,q] [--gpu MODE]
      Screenshots at fixed checkpoints, outside timed runs.
  ldub-runner meta
      Print machine and build metadata.
  ldub-runner place PID | grab PID FILE | pointer PID ACTION...
      Manual interaction checks: place a window like a timed run, screenshot it,
      or send real pointer input (move/click/drag/scroll, window-local px).
  ldub-runner ime PREEDIT COMMIT [HOLD_SECS]
      Act as a Wayland input method: show PREEDIT in the focused text field, then commit COMMIT.";

struct Opts(BTreeMap<String, String>, Vec<String>);

impl Opts {
    fn parse(args: &[String]) -> Opts {
        let (mut m, mut pos) = (BTreeMap::new(), Vec::new());
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if let Some(k) = a.strip_prefix("--") {
                m.insert(k.to_string(), it.next().cloned().unwrap_or_default());
            } else {
                pos.push(a.clone());
            }
        }
        Opts(m, pos)
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }
    fn num(&self, k: &str, default: f64) -> f64 {
        self.get(k).and_then(|v| v.parse().ok()).unwrap_or(default)
    }
    fn list<'a>(&'a self, k: &str, all: &[&'a str]) -> Vec<String> {
        self.get(k).map_or(all.iter().map(|s| s.to_string()).collect(), |v| v.split(',').map(String::from).collect())
    }
    fn pages(&self) -> Vec<Page> {
        let all: Vec<&str> = Page::ALL.iter().map(|p| p.id()).collect();
        self.list("pages", &all).iter().map(|p| Page::from_id(p).unwrap_or_else(|| die(&format!("unknown page {p}")))).collect()
    }
}

fn gpu_setup(o: &Opts) -> Value {
    gpu::setup(o.get("gpu").unwrap_or("default")).unwrap_or_else(|e| die(&e))
}

fn die(msg: &str) -> ! {
    eprintln!("ldub-runner: {msg}");
    std::process::exit(2)
}

fn bin_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| ".".into())
}

fn repo_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn default_out(kind: &str) -> PathBuf {
    let stamp = std::process::Command::new("date").arg("+%Y%m%d-%H%M%S").output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|| "now".into());
    repo_dir().join("results").join(format!("{kind}-{stamp}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { die(USAGE) };
    let o = Opts::parse(&args[1..]);
    match cmd.as_str() {
        "suite" => suite(&o),
        "run" => single(&o),
        "probe" => probe(&o),
        "summarize" => {
            let raw = o.1.first().unwrap_or_else(|| die(USAGE));
            let out = o.get("out").map(PathBuf::from).unwrap_or_else(|| Path::new(raw).parent().unwrap().to_path_buf());
            write_summary(Path::new(raw), &out);
        }
        "shots" => shots(&o),
        "meta" => println!("{}", serde_json::to_string_pretty(&meta::collect(&repo_dir(), &bin_dir())).unwrap()),
        "place" => {
            let pid: u32 = o.1.first().and_then(|p| p.parse().ok()).unwrap_or_else(|| die(USAGE));
            let id = niri::window_of(pid).ok().flatten().and_then(|w| w["id"].as_u64()).unwrap_or_else(|| die("no window"));
            niri::place(id, wl::WINDOW_W, wl::WINDOW_H).unwrap_or_else(|e| die(&e));
            std::thread::sleep(Duration::from_millis(400));
            println!("{}", niri::state(pid).unwrap_or_else(|e| die(&e)));
        }
        "grab" => {
            let (Some(pid), Some(file)) = (o.1.first().and_then(|p| p.parse().ok()), o.1.get(1)) else { die(USAGE) };
            grab(pid, Path::new(file)).unwrap_or_else(|e| die(&e));
        }
        "pointer" => pointer::cli(&args[1..]).unwrap_or_else(|e| die(&e)),
        "ime" => ime::cli(&args[1..]).unwrap_or_else(|e| die(&e)),
        _ => die(USAGE),
    }
}

fn write_summary(raw: &Path, out: &Path) {
    let text = std::fs::read_to_string(raw).unwrap_or_else(|e| die(&format!("{}: {e}", raw.display())));
    // Another version's pages are unknown here and its summary would be overwritten with an empty one.
    let meta = report::parse_raw(&text).0;
    if let Some(v) = meta.as_ref().and_then(|m| m["workload_version"].as_str()).filter(|&v| v != wl::WORKLOAD_VERSION) {
        die(&format!("{}: recorded with workload version {v}, this runner is {}", raw.display(), wl::WORKLOAD_VERSION));
    }
    let (summary, runs) = report::summarize(&text);
    std::fs::write(out.join("summary.csv"), summary).unwrap();
    std::fs::write(out.join("runs.csv"), runs).unwrap();
    println!("wrote {} and {}", out.join("summary.csv").display(), out.join("runs.csv").display());
}

fn print_metrics(o: &run::Outcome) {
    let mut r = report::Run { start: o.records[0].clone(), ..Default::default() };
    for v in &o.records[1..] {
        match v["type"].as_str() {
            Some("sample") => r.samples.push(v.clone()),
            Some("event") => r.events.push(v.clone()),
            Some("run_end") => r.end = Some(v.clone()),
            _ => {}
        }
    }
    println!("  status {} {}", o.status, o.reasons.join("; "));
    for (name, unit, v) in report::run_metrics(&r) {
        match v {
            Ok(x) => println!("  {name:<44} {x:>10.3} {unit}"),
            Err(e) => println!("  {name:<44} {:>10} ({e})", "null"),
        }
    }
    if let Some(e) = &r.end {
        println!("  runner cpu per sample {:.3} ms", e["runner_cpu_ms_per_sample"].as_f64().unwrap_or(f64::NAN));
    }
}

fn single(o: &Opts) {
    let app = o.get("app").unwrap_or_else(|| die(USAGE)).to_string();
    let page = Page::from_id(o.get("page").unwrap_or_else(|| die(USAGE))).unwrap_or_else(|| die("unknown page"));
    let out = o.get("out").map(PathBuf::from).unwrap_or_else(|| default_out("run"));
    std::fs::create_dir_all(&out).unwrap();
    let cfg = run::Config {
        bin_dir: bin_dir(),
        out_dir: out.clone(),
        warmup_s: o.num("warmup", wl::WARMUP_S),
        measure_s: o.num("measure", wl::MEASURE_S),
        gpu: gpu_setup(o),
    };
    let spec = run::Spec { app, page, rep: 1, attempt: 1, order: 1 };
    println!("{}", spec.id());
    let outcome = run::run(&cfg, &spec);
    run::append(&out.join("raw.jsonl"), &outcome.records).unwrap();
    print_metrics(&outcome);
}

fn probe(o: &Opts) {
    let out = o.get("out").map(PathBuf::from).unwrap_or_else(|| default_out("probe"));
    std::fs::create_dir_all(&out).unwrap();
    let cfg = run::Config { bin_dir: bin_dir(), out_dir: out.clone(), warmup_s: o.num("warmup", 5.0), measure_s: o.num("measure", 10.0), gpu: gpu_setup(o) };
    for page in Page::ALL {
        for app in APPS {
            let spec = run::Spec { app: app.into(), page, rep: 1, attempt: 1, order: 1 };
            println!("{}", spec.id());
            let outcome = run::run(&cfg, &spec);
            run::append(&out.join("raw.jsonl"), &outcome.records).unwrap();
            print_metrics(&outcome);
            std::thread::sleep(Duration::from_secs(2));
        }
    }
    write_summary(&out.join("raw.jsonl"), &out);
}

fn suite(o: &Opts) {
    let out = o.get("out").map(PathBuf::from).unwrap_or_else(|| default_out("suite"));
    std::fs::create_dir_all(&out).unwrap();
    let raw = out.join("raw.jsonl");
    let apps = o.list("apps", &APPS);
    let pages = o.pages();
    let repeats = o.num("repeats", wl::REPEATS as f64) as u32;
    let max_attempts = o.num("attempts", 3.0) as u32;
    let hashes = meta::asset_hashes(&wl::assets_dir()).unwrap_or_else(|e| die(&format!("assets: {e}")));
    let gpu = gpu_setup(o);
    for app in &apps {
        if !bin_dir().join(format!("ldub-{app}")).exists() {
            die(&format!("missing binary ldub-{app}; run tools/build.sh"));
        }
    }
    // Resume: slots (app, page, rep) and their attempts so far.
    let mut done: BTreeMap<(String, String, u32), (u32, bool)> = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&raw) {
        let (m, runs) = report::parse_raw(&text);
        if m.as_ref().is_some_and(|m| m["workload_version"] != wl::WORKLOAD_VERSION) {
            die(&format!("{} holds another workload version; use a new --out", out.display()));
        }
        let was = m.as_ref().map_or(&Value::Null, |m| &m["gpu"]["mode"]);
        if *was != gpu["mode"] && !(was.is_null() && gpu["mode"] == "default") {
            die(&format!("{} was run with GPU mode {was}", out.display()));
        }
        for r in &runs {
            let key = (r.app().to_string(), r.start["page"].as_str().unwrap_or("").to_string(), r.start["rep"].as_u64().unwrap_or(0) as u32);
            let valid = r.end.as_ref().is_some_and(|e| e["status"] == "valid" || e["status"] == "software");
            let slot = done.entry(key).or_insert((0, false));
            slot.0 = slot.0.max(r.start["attempt"].as_u64().unwrap_or(1) as u32);
            slot.1 |= valid;
        }
    } else {
        let mut m = meta::collect(&repo_dir(), &bin_dir());
        m["assets"] = hashes;
        m["differences"] = differences();
        m["gpu"] = gpu.clone();
        m["plan"] = serde_json::json!({"apps": apps, "pages": pages.iter().map(|p| p.id()).collect::<Vec<_>>(), "repeats": repeats});
        run::append(&raw, &[m]).unwrap();
    }
    let cfg = run::Config {
        bin_dir: bin_dir(),
        out_dir: out.clone(),
        warmup_s: o.num("warmup", wl::WARMUP_S),
        measure_s: o.num("measure", wl::MEASURE_S),
        gpu,
    };
    // Rotate framework order across repetitions and pages.
    let mut plan = Vec::new();
    for rep in 1..=repeats {
        for (pi, page) in pages.iter().enumerate() {
            for k in 0..apps.len() {
                let app = &apps[(k + rep as usize - 1 + pi) % apps.len()];
                plan.push((app.clone(), *page, rep, k as u32 + 1));
            }
        }
    }
    let total = plan.len();
    for pass in 0..max_attempts {
        for (i, (app, page, rep, order)) in plan.iter().enumerate() {
            let key = (app.clone(), page.id().to_string(), *rep);
            let (attempts, valid) = done.get(&key).copied().unwrap_or((0, false));
            if valid || attempts > pass {
                continue;
            }
            let spec = run::Spec { app: app.clone(), page: *page, rep: *rep, attempt: attempts + 1, order: *order };
            let outcome = run::run(&cfg, &spec);
            run::append(&raw, &outcome.records).unwrap();
            let ok = outcome.status != "invalid";
            println!("[{}/{total}] {} {} {}", i + 1, spec.id(), outcome.status, outcome.reasons.join("; "));
            done.insert(key, (attempts + 1, ok));
            std::thread::sleep(Duration::from_secs(2));
        }
    }
    write_summary(&raw, &out);
}

/// Unavoidable workload differences, recorded in the raw meta so the CSV can flag them.
fn differences() -> Value {
    serde_json::json!([
        {"app": "gtk4", "page": "dashboard", "text": "GTK draws the SVG tiles as vectors through GtkSvg and scales 128 px PNG textures while drawing; Qt (sourceSize) and Rune (svg, load_scaled) rasterize both at display size when loading."},
        {"app": "qt6", "page": "dashboard", "text": "Qt uses its time-based animation driver (QSG_USE_SIMPLE_ANIMATION_DRIVER) so animations keep the shared script under load. Qt Animators run on the render thread, so tile values are not readable; tile checkpoints are verified by screenshots."},
        {"app": "rune", "page": "dashboard", "text": "Rune sequences run in its compositor, so tile values are not readable; tile checkpoints are verified by screenshots."},
        {"app": "gtk4", "page": "*", "text": "Native GTK (Adwaita) styling."},
        {"app": "qt6", "page": "*", "text": "Qt Quick Controls Fusion style, selected at compile time, with the platform palette."},
        {"app": "rune", "page": "*", "text": "rune-kit neutral styling."},
    ])
}

/// Screenshots at fixed checkpoints, for review outside timed runs.
fn shots(o: &Opts) {
    let out = o.get("out").map(PathBuf::from).unwrap_or_else(|| default_out("shots"));
    std::fs::create_dir_all(&out).unwrap();
    let env = gpu::env_of(&gpu_setup(o));
    for page in o.pages() {
        for app in o.list("apps", &APPS) {
            let tmp = out.join(format!(".{app}-{}", page.id()));
            std::fs::create_dir_all(&tmp).unwrap();
            let l = match run::launch(&bin_dir(), &env, &app, page, &tmp.join("events.jsonl"), &tmp.join("stderr.log"), 20.0) {
                Ok(l) => l,
                Err((c, e)) => {
                    eprintln!("{app} {}: {e}", page.id());
                    if let Some(mut c) = c {
                        let _ = c.kill();
                    }
                    continue;
                }
            };
            let mut child = l.child;
            let t0 = l.ready["script_t0_ns"].as_u64().unwrap_or(0);
            let checks: Vec<(f64, &str)> =
                if page.active() { wl::checkpoints(page).to_vec() } else { vec![(0.0, "rest")] };
            // First full period starting at least 1 s after the window was placed.
            let period_ns = (wl::PERIOD * 1e9) as u64;
            let base = t0 + ((l.configured_ns + 1_000_000_000).saturating_sub(t0) / period_ns + 1) * period_ns;
            for (t, name) in checks {
                run::sleep_until(base + (t * 1e9) as u64);
                let file = out.join(format!("{}-{}-{name}.png", page.id(), app));
                match grab(child.id(), &file) {
                    Ok(()) => println!("{}", file.display()),
                    Err(e) => eprintln!("{}: {e}", file.display()),
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// Capture the app window with grim (keeps the clipboard untouched).
fn grab(pid: u32, file: &Path) -> Result<(), String> {
    let s = niri::state(pid)?;
    let outputs = niri::outputs()?;
    let out_pos = outputs.as_object().and_then(|m| m.values().find_map(|o| o["logical"].as_object().cloned()));
    let (ox, oy) = out_pos.map_or((0.0, 0.0), |l| (l["x"].as_f64().unwrap_or(0.0), l["y"].as_f64().unwrap_or(0.0)));
    let pos: Vec<f64> = s["pos"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    if pos.len() != 2 {
        return Err("window position unknown".into());
    }
    let geometry = format!("{},{} {}x{}", (ox + pos[0]).round(), (oy + pos[1]).round(), wl::WINDOW_W, wl::WINDOW_H);
    let st = std::process::Command::new("grim").args(["-g", &geometry]).arg(file).status().map_err(|e| e.to_string())?;
    st.success().then_some(()).ok_or_else(|| format!("grim failed for {geometry}"))
}
