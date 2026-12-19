//! Per-run metrics and the CSV summary, computed only from raw JSONL records so
//! every summary can be regenerated from the raw data.

use crate::procfs::DrmClient;
use ldub_workload::{self as wl, Page};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// One run's raw records.
#[derive(Default)]
pub struct Run {
    pub start: Value,
    pub end: Option<Value>,
    pub samples: Vec<Value>,
    pub events: Vec<Value>,
}

impl Run {
    pub fn id(&self) -> &str {
        self.start["run"].as_str().unwrap_or("?")
    }
    pub fn app(&self) -> &str {
        self.start["app"].as_str().unwrap_or("?")
    }
    pub fn page(&self) -> Option<Page> {
        self.start["page"].as_str().and_then(Page::from_id)
    }
    /// Measurement window: first and last sample, monotonic ns.
    pub fn window(&self) -> Option<(u64, u64)> {
        let first = self.samples.first()?["ns"].as_u64()?;
        let last = self.samples.last()?["ns"].as_u64()?;
        (last > first).then_some((first, last))
    }
}

/// Group raw JSONL lines into runs, in file order.
pub fn parse_raw(text: &str) -> (Option<Value>, Vec<Run>) {
    let mut meta = None;
    let mut runs: Vec<Run> = Vec::new();
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let id = v["run"].as_str().unwrap_or("").to_string();
        match v["type"].as_str() {
            Some("meta") => meta = Some(v),
            Some("run_start") => {
                index.insert(id, runs.len());
                runs.push(Run { start: v, ..Run::default() });
            }
            Some(kind) => {
                let Some(&i) = index.get(&id) else { continue };
                let r = &mut runs[i];
                match kind {
                    "sample" => r.samples.push(v),
                    "event" => r.events.push(v),
                    "run_end" => r.end = Some(v),
                    _ => {}
                }
            }
            None => {}
        }
    }
    (meta, runs)
}

/// Linear interpolation between closest ranks (Hyndman & Fan type 7) on sorted data.
pub fn percentile(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let h = (sorted.len() - 1) as f64 * p.clamp(0.0, 1.0);
    let (lo, hi) = (h.floor() as usize, h.ceil() as usize);
    Some(sorted[lo] + (sorted[hi] - sorted[lo]) * (h - lo as f64))
}

pub fn median(v: &[f64]) -> Option<f64> {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    s.sort_by(f64::total_cmp);
    percentile(&s, 0.5)
}

/// Mean CPU percent (100% = one logical core) between two `/proc/<pid>/stat` samples.
pub fn cpu_percent(ns0: u64, ticks0: u64, ns1: u64, ticks1: u64, clk_tck: u64) -> Option<f64> {
    if ns1 <= ns0 || ticks1 < ticks0 || clk_tck == 0 {
        return None;
    }
    let cpu_s = (ticks1 - ticks0) as f64 / clk_tck as f64;
    Some(cpu_s / ((ns1 - ns0) as f64 / 1e9) * 100.0)
}

/// Busy percent per (driver, pdev, engine) over the window: the change in each unique
/// client's busy time divided by elapsed time and engine capacity. A client that
/// appears during the window starts from zero (its counters start at creation).
pub fn gpu_percent(samples: &[(u64, Vec<DrmClient>)]) -> Result<BTreeMap<String, f64>, String> {
    let (Some((ns0, _)), Some((ns1, last))) = (samples.first(), samples.last()) else {
        return Err("no samples".into());
    };
    if samples.iter().all(|(_, c)| c.is_empty()) {
        return Err("no DRM client descriptors".into());
    }
    let elapsed = (ns1 - ns0) as f64;
    let first_seen = |key: &(String, String)| samples.iter().find_map(|(_, cs)| cs.iter().find(|c| &c.key() == key));
    let present_at_start = |key: &(String, String)| samples[0].1.iter().any(|c| &c.key() == key);
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    let mut any_counter = false;
    // Clients gone by the last sample took their counters with them; report what remains.
    for c in last {
        let key = c.key();
        let base = if present_at_start(&key) { first_seen(&key) } else { None };
        for (engine, busy) in &c.engines {
            any_counter = true;
            let start = base.and_then(|b| b.engines.get(engine)).copied().unwrap_or(0);
            let cap = *c.capacity.get(engine).unwrap_or(&1).max(&1) as f64;
            let pct = busy.saturating_sub(start) as f64 / (elapsed * cap) * 100.0;
            *out.entry(format!("gpu_{engine}_pct[{} {}]", c.driver, c.pdev)).or_default() += pct;
        }
        for (engine, (cyc, total)) in &c.cycles {
            any_counter = true;
            let (c0, t0) = base.and_then(|b| b.cycles.get(engine)).copied().unwrap_or((0, 0));
            let cap = *c.capacity.get(engine).unwrap_or(&1).max(&1) as f64;
            let dt = total.saturating_sub(t0) as f64;
            let pct = if dt > 0.0 { cyc.saturating_sub(c0) as f64 / (dt * cap) * 100.0 } else { 0.0 };
            *out.entry(format!("gpu_{engine}_pct[{} {}]", c.driver, c.pdev)).or_default() += pct;
        }
    }
    if !any_counter {
        let drivers: Vec<String> = last.iter().map(|c| c.driver.clone()).collect();
        return Err(format!("driver exposes no engine counters ({})", drivers.join(", ")));
    }
    Ok(out)
}

/// Presented-frame statistics inside [start, end]. Duplicate timestamps (one commit
/// reported twice) count once.
pub struct Frames {
    pub per_s: f64,
    pub interval_median_ms: Option<f64>,
    pub interval_p95_ms: Option<f64>,
}

pub fn frame_stats(present_ns: &[u64], start: u64, end: u64) -> Frames {
    let mut p: Vec<u64> = present_ns.iter().copied().filter(|&t| t >= start && t <= end).collect();
    p.sort_unstable();
    p.dedup();
    let mut d: Vec<f64> = p.windows(2).map(|w| (w[1] - w[0]) as f64 / 1e6).collect();
    d.sort_by(f64::total_cmp);
    Frames {
        per_s: p.len() as f64 / ((end - start) as f64 / 1e9),
        interval_median_ms: percentile(&d, 0.5),
        interval_p95_ms: percentile(&d, 0.95),
    }
}

/// Pages that change every frame; their frame intervals are meaningful.
pub fn continuous(page: Page) -> bool {
    page == Page::Dashboard
}

/// A metric value, or the reason it is unavailable.
pub type Metric = (String, &'static str, Result<f64, String>);

pub fn run_metrics(run: &Run) -> Vec<Metric> {
    let mut m: Vec<Metric> = Vec::new();
    // Time to open, from just before the runner spawns the app (same CLOCK_MONOTONIC as the events):
    // to its first presented frame, and to READY (first presented frame with the page's assets loaded).
    let spawned = run.start["launched_ns"].as_u64();
    let first = |kind: &str| run.events.iter().filter(|e| e["e"] == kind).filter_map(|e| e["ns"].as_u64()).min();
    for (name, at) in [("open_first_frame_ms", first("present")), ("open_ready_ms", first("ready"))] {
        let v = match (spawned, at) {
            (Some(s), Some(t)) if t > s => Ok((t - s) as f64 / 1e6),
            (None, _) => Err("no spawn time".to_string()),
            _ => Err("no frame after spawn".to_string()),
        };
        m.push((name.into(), "ms", v));
    }
    let Some((start, end)) = run.window() else {
        m.push(("window".into(), "", Err("no measurement window".into())));
        return m;
    };
    let page = run.page().unwrap_or(Page::Baseline);
    let num = |v: &Value, k: &str| v[k].as_u64();
    let mib = |kb: u64| kb as f64 / 1024.0;
    for (key, name) in [("rss_kb", "rss"), ("pss_kb", "pss")] {
        let vals: Vec<f64> = run.samples.iter().filter_map(|s| num(s, key)).map(mib).collect();
        if vals.len() == run.samples.len() && !vals.is_empty() {
            m.push((format!("{name}_median_mib"), "MiB", Ok(median(&vals).unwrap())));
            m.push((format!("{name}_peak_mib"), "MiB", Ok(vals.iter().copied().fold(f64::MIN, f64::max))));
        } else {
            m.push((format!("{name}_median_mib"), "MiB", Err("smaps_rollup unreadable".into())));
        }
    }
    let clk = run.start["clk_tck"].as_u64().unwrap_or(100);
    let (f, l) = (run.samples.first().unwrap(), run.samples.last().unwrap());
    m.push((
        "cpu_pct".into(),
        "%",
        match (num(f, "cpu_ticks"), num(l, "cpu_ticks")) {
            (Some(a), Some(b)) => cpu_percent(start, a, end, b, clk).ok_or_else(|| "bad CPU samples".into()),
            _ => Err("stat unreadable".into()),
        },
    ));
    let drm: Vec<(u64, Vec<DrmClient>)> = run
        .samples
        .iter()
        .map(|s| {
            let cs = s["drm"].as_array().map(|a| a.iter().filter_map(DrmClient::from_json).collect()).unwrap_or_default();
            (s["ns"].as_u64().unwrap_or(0), cs)
        })
        .collect();
    match gpu_percent(&drm) {
        Ok(g) => m.extend(g.into_iter().map(|(k, v)| (k, "%", Ok(v)))),
        Err(e) => m.push(("gpu_pct".into(), "%", Err(e))),
    }
    // NVIDIA's render nodes expose no engine counters; nvidia-smi pmon gives SM % per second.
    if let Some(lines) = run.end.as_ref().map(|e| &e["pmon"]).filter(|l| !l.is_null()) {
        let sm = crate::gpu::pmon_sm(lines, run.start["pid"].as_u64().unwrap_or(0));
        let name = format!("gpu_sm_pct[nvidia {}]", run.start["gpu"]["pdev"].as_str().unwrap_or("?"));
        let v = if sm.is_empty() { Err("process not listed by nvidia-smi pmon".into()) } else { Ok(sm.iter().sum::<f64>() / sm.len() as f64) };
        m.push((name, "%", v));
    }
    let present: Vec<u64> =
        run.events.iter().filter(|e| e["e"] == "present").filter_map(|e| e["ns"].as_u64()).collect();
    let count_in = |kind: &str| {
        run.events
            .iter()
            .filter(|e| e["e"] == kind)
            .filter_map(|e| e["ns"].as_u64())
            .filter(|&t| t >= start && t <= end)
            .count() as f64
    };
    if present.is_empty() {
        m.push(("presented_per_s".into(), "1/s", Err("no presentation feedback".into())));
    } else {
        let fr = frame_stats(&present, start, end);
        m.push(("presented_per_s".into(), "1/s", Ok(fr.per_s)));
        if continuous(page) {
            let iv = |v: Option<f64>| v.ok_or_else(|| "fewer than two presented frames".to_string());
            m.push(("interval_median_ms".into(), "ms", iv(fr.interval_median_ms)));
            m.push(("interval_p95_ms".into(), "ms", iv(fr.interval_p95_ms)));
        } else {
            let why = if page.active() { "intermittent updates" } else { "static page" };
            m.push(("interval_median_ms".into(), "ms", Err(why.into())));
            m.push(("interval_p95_ms".into(), "ms", Err(why.into())));
        }
        let secs = (end - start) as f64 / 1e9;
        m.push(("discarded_per_s".into(), "1/s", Ok(count_in("discard") / secs)));
    }
    m
}

/// Reasons a run is invalid, derived from raw data plus any reasons the runner
/// recorded while it ran (window hidden, early exit, ...).
pub fn invalid_reasons(run: &Run) -> Vec<String> {
    let mut why: Vec<String> = Vec::new();
    let Some(end) = &run.end else {
        return vec!["run did not finish".into()];
    };
    if let Some(r) = end["runtime_reasons"].as_array() {
        why.extend(r.iter().filter_map(|v| v.as_str().map(String::from)));
    }
    if run.start["ac_online"] == "0" || end["ac_online"] == "0" {
        why.push("on battery power".into());
    }
    why.extend(device_problems(run));
    let Some(page) = run.page() else {
        why.push("unknown page".into());
        return why;
    };
    let ready = run.events.iter().find(|e| e["e"] == "ready");
    match ready {
        None => why.push("app never reported ready".into()),
        Some(r) => {
            let assets = r["assets"].as_u64().unwrap_or(0) as usize;
            if assets < page.expected_assets() {
                why.push(format!("missing assets: {assets}/{}", page.expected_assets()));
            }
        }
    }
    if !run.events.iter().any(|e| e["e"] == "present") {
        why.push("no presentation feedback".into());
    }
    let Some((start, end_ns)) = run.window() else {
        why.push("no measurement window".into());
        return why;
    };
    if page.active() {
        let checks: Vec<&Value> = run
            .events
            .iter()
            .filter(|e| e["e"] == "check")
            .filter(|e| e["ns"].as_u64().is_some_and(|t| t >= start && t <= end_ns))
            .collect();
        let per_period = wl::checkpoints(page).len();
        let periods = ((end_ns - start) as f64 / 1e9 / wl::PERIOD).floor() as usize;
        let want = periods.saturating_sub(1) * per_period;
        if checks.len() < want {
            why.push(format!("only {} checkpoints in window, expected at least {want}", checks.len()));
        }
        for c in checks {
            let vals: Vec<(&str, f64)> = c["values"]
                .as_object()
                .map(|o| o.iter().map(|(k, v)| (k.as_str(), v.as_f64().unwrap_or(f64::NAN))).collect())
                .unwrap_or_default();
            let name = c["name"].as_str().unwrap_or("");
            if let Err(e) = wl::verify(page, name, c["t"].as_f64().unwrap_or(f64::NAN), &vals) {
                why.push(format!("checkpoint failed: {}", e.0));
            }
        }
    }
    why.sort();
    why.dedup();
    why
}

/// Whether nvidia-smi listed the app with an NVIDIA context during the warmup (None: not checked).
fn nvidia_context(run: &Run) -> Option<bool> {
    let warm = &run.end.as_ref()?["pmon_warmup"];
    (!warm.is_null()).then(|| !crate::gpu::pmon_sm(warm, run.start["pid"].as_u64().unwrap_or(0)).is_empty())
}

/// Whether the app rendered on the device its GPU mode asked for.
fn device_problems(run: &Run) -> Vec<String> {
    let gpu = &run.start["gpu"];
    let nvidia = nvidia_context(run);
    let pdevs: Vec<&str> =
        run.samples.iter().filter_map(|s| s["drm"].as_array()).flatten().filter_map(|c| c["pdev"].as_str()).collect();
    let mut why = Vec::new();
    match gpu["mode"].as_str() {
        Some("intel" | "amd") => {
            let want = gpu["pdev"].as_str().unwrap_or("?");
            if !pdevs.contains(&want) {
                why.push(format!("no DRM client on {want}"));
            }
        }
        Some("nvidia") if nvidia != Some(true) => why.push("no NVIDIA context during warmup".into()),
        Some("cpu") if !pdevs.is_empty() => why.push(format!("opened a GPU: {}", pdevs[0])),
        _ => {}
    }
    if matches!(gpu["mode"].as_str(), Some("intel" | "amd" | "cpu")) && nvidia == Some(true) {
        why.push("holds an NVIDIA context".into());
    }
    why
}

/// Runs rendered without any DRM client or NVIDIA context: software rendering, separated from
/// hardware results unless the run asked for no GPU.
pub fn software_rendering(run: &Run) -> bool {
    run.start["gpu"]["mode"] != "cpu"
        && nvidia_context(run) != Some(true)
        && !run.samples.is_empty()
        && run.samples.iter().all(|s| s["drm"].as_array().is_none_or(|a| a.is_empty()))
}

/// Run status ("valid", "software" or "invalid") and the reasons it is invalid.
pub fn status(run: &Run) -> (&'static str, Vec<String>) {
    let reasons = invalid_reasons(run);
    let status = if !reasons.is_empty() {
        "invalid"
    } else if software_rendering(run) {
        "software"
    } else {
        "valid"
    };
    (status, reasons)
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

fn fmt(v: f64) -> String {
    format!("{v:.4}")
}

/// `summary.csv` (framework × page × metric: median and range over valid runs) and
/// `runs.csv` (every run with its status and reasons).
pub fn summarize(text: &str) -> (String, String) {
    let (meta, runs) = parse_raw(text);
    let difference = |app: &str, page: &str| -> String {
        meta.as_ref()
            .and_then(|m| m["differences"].as_array())
            .map(|d| {
                d.iter()
                    .filter(|x| x["app"] == app && (x["page"] == page || x["page"] == "*"))
                    .filter_map(|x| x["text"].as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    };
    let mut runs_csv = String::from("run,framework,page,rep,attempt,status,reasons\n");
    // (app, page) -> metric -> (unit, values, reasons-for-unavailable)
    type Acc = BTreeMap<String, (&'static str, Vec<f64>, Vec<String>)>;
    let mut acc: BTreeMap<(String, usize), (Acc, usize, usize, usize)> = BTreeMap::new();
    for run in &runs {
        let page = run.page();
        let (status, reasons) = status(run);
        let _ = writeln!(
            runs_csv,
            "{},{},{},{},{},{},{}",
            run.id(),
            run.app(),
            page.map_or("?", Page::id),
            run.start["rep"],
            run.start["attempt"],
            status,
            csv_field(&reasons.join("; "))
        );
        let Some(page) = page else { continue };
        let entry = acc.entry((run.app().to_string(), page.index())).or_default();
        entry.1 += 1;
        match status {
            "valid" => entry.2 += 1,
            "software" => entry.3 += 1,
            _ => continue,
        }
        if status != "valid" {
            continue;
        }
        for (name, unit, value) in run_metrics(run) {
            let slot = entry.0.entry(name).or_insert((unit, Vec::new(), Vec::new()));
            match value {
                Ok(v) => slot.1.push(v),
                Err(e) => slot.2.push(e),
            }
        }
    }
    let mut out = String::from("framework,page,metric,unit,median,min,max,valid_runs,total_runs,software_runs,note,workload_difference\n");
    for ((app, page_i), (metrics, total, valid, software)) in &acc {
        let page = Page::ALL[*page_i].id();
        let diff = csv_field(&difference(app, page));
        if metrics.is_empty() {
            let _ = writeln!(out, "{app},{page},,,,,,{valid},{total},{software},no valid runs,{diff}");
        }
        for (name, (unit, vals, errs)) in metrics {
            let note = {
                let mut e = errs.clone();
                e.sort();
                e.dedup();
                if vals.is_empty() {
                    format!("unsupported: {}", e.join("; "))
                } else if !e.is_empty() {
                    format!("unavailable in {} runs: {}", errs.len(), e.join("; "))
                } else {
                    String::new()
                }
            };
            let (med, min, max) = if vals.is_empty() {
                (String::new(), String::new(), String::new())
            } else {
                (
                    fmt(median(vals).unwrap()),
                    fmt(vals.iter().copied().fold(f64::MAX, f64::min)),
                    fmt(vals.iter().copied().fold(f64::MIN, f64::max)),
                )
            };
            let _ = writeln!(
                out,
                "{app},{page},{},{unit},{med},{min},{max},{},{total},{software},{},{diff}",
                csv_field(name),
                vals.len(),
                csv_field(&note)
            );
        }
    }
    (out, runs_csv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procfs::parse_fdinfo;

    #[test]
    fn percentiles_interpolate() {
        let v = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(percentile(&v, 0.5), Some(3.0));
        assert_eq!(percentile(&v, 0.95), Some(4.8));
        assert_eq!(percentile(&[7.0], 0.95), Some(7.0));
        assert_eq!(percentile(&[], 0.5), None);
        assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), Some(2.5));
    }

    #[test]
    fn cpu_percent_uses_clock_ticks() {
        // 150 ticks at 100 Hz over 30 s is 1.5 s of CPU: 5% of one core.
        let p = cpu_percent(0, 1000, 30_000_000_000, 1150, 100).unwrap();
        assert!((p - 5.0).abs() < 1e-9);
        // Two cores busy for the whole window is 200%.
        assert!((cpu_percent(0, 0, 1_000_000_000, 200, 100).unwrap() - 200.0).abs() < 1e-9);
        assert_eq!(cpu_percent(5, 0, 5, 10, 100), None);
    }

    #[test]
    fn gpu_percent_dedups_and_divides_by_capacity() {
        let a = parse_fdinfo(include_str!("../tests/fixtures/fdinfo-i915.txt")).unwrap();
        let mut b = a.clone();
        // 0.5 s of render and 1 s of video (capacity 2) over 2 s.
        *b.engines.get_mut("render").unwrap() += 500_000_000;
        *b.engines.get_mut("video").unwrap() += 1_000_000_000;
        // The same client seen through a duplicated descriptor must not double.
        let dup = crate::procfs::dedup(vec![b.clone(), b.clone()]);
        let g = gpu_percent(&[(0, vec![a]), (2_000_000_000, dup)]).unwrap();
        assert!((g["gpu_render_pct[i915 0000:00:02.0]"] - 25.0).abs() < 1e-9);
        assert!((g["gpu_video_pct[i915 0000:00:02.0]"] - 25.0).abs() < 1e-9);
    }

    #[test]
    fn gpu_percent_reports_missing_counters() {
        let n = parse_fdinfo(include_str!("../tests/fixtures/fdinfo-no-engines.txt")).unwrap();
        assert!(gpu_percent(&[(0, vec![n.clone()]), (1, vec![n])]).unwrap_err().contains("no engine counters"));
        assert!(gpu_percent(&[(0, vec![]), (1, vec![])]).unwrap_err().contains("no DRM client"));
    }

    #[test]
    fn recorded_run_fixture() {
        let text = include_str!("../tests/fixtures/run.jsonl");
        let (_, runs) = parse_raw(text);
        assert_eq!(runs.len(), 1);
        let r = &runs[0];
        assert!(invalid_reasons(r).is_empty(), "{:?}", invalid_reasons(r));
        let m: BTreeMap<String, Result<f64, String>> =
            run_metrics(r).into_iter().map(|(k, _, v)| (k, v)).collect();
        // 5 distinct presents in a 1 s window (one duplicate timestamp, one discard, one outside).
        assert!((m["presented_per_s"].as_ref().unwrap() - 5.0).abs() < 1e-9);
        assert!((m["discarded_per_s"].as_ref().unwrap() - 1.0).abs() < 1e-9);
        assert!((m["interval_median_ms"].as_ref().unwrap() - 6.0).abs() < 1e-9);
        assert!((m["cpu_pct"].as_ref().unwrap() - 10.0).abs() < 1e-9);
        assert!(m["open_ready_ms"].is_err(), "fixture has no spawn time");
        let mut r2 = Run { start: r.start.clone(), end: r.end.clone(), samples: r.samples.clone(), events: r.events.clone() };
        r2.start["launched_ns"] = serde_json::json!(100_000_000u64);
        let m2: BTreeMap<String, Result<f64, String>> = run_metrics(&r2).into_iter().map(|(k, _, v)| (k, v)).collect();
        assert_eq!(m2["open_ready_ms"], Ok(400.0));
        assert_eq!(m2["open_first_frame_ms"], Ok(900.0));
        assert!((m["rss_peak_mib"].as_ref().unwrap() - 120.0).abs() < 1e-9);
        let (csv, runs_csv) = summarize(text);
        assert!(csv.contains("gtk4,dashboard,cpu_pct,%,10.0000,10.0000,10.0000,1,1,0,,Test difference."));
        assert!(runs_csv.contains("valid"));
    }

    #[test]
    fn gpu_mode_checks_the_device() {
        let text = include_str!("../tests/fixtures/run.jsonl");
        let (_, mut runs) = parse_raw(text);
        let r = &mut runs[0];
        r.start["pid"] = serde_json::json!(7);
        let pmon = |pid: u32| serde_json::json!(["# gpu pid type sm", format!("    0 {pid} G 12 0 - - - - x")]);
        let set = |r: &mut Run, mode: &str, pdev: &str, warm: Value| {
            r.start["gpu"] = serde_json::json!({"mode": mode, "pdev": pdev});
            r.end.as_mut().unwrap()["pmon_warmup"] = warm;
        };
        set(r, "intel", "0000:00:02.0", pmon(9));
        assert_eq!(status(r).0, "valid");
        set(r, "intel", "0000:00:02.0", pmon(7));
        assert_eq!(status(r).1, vec!["holds an NVIDIA context"]);
        set(r, "nvidia", "0000:01:00.0", pmon(9));
        assert_eq!(status(r).1, vec!["no NVIDIA context during warmup"]);
        set(r, "nvidia", "0000:01:00.0", pmon(7));
        r.end.as_mut().unwrap()["pmon"] = serde_json::json!([pmon(7)[1], "    0 7 G - - - - - - x"]);
        assert_eq!(status(r).0, "valid");
        let m: BTreeMap<String, Result<f64, String>> = run_metrics(r).into_iter().map(|(k, _, v)| (k, v)).collect();
        assert_eq!(m["gpu_sm_pct[nvidia 0000:01:00.0]"], Ok(6.0));
        let drm = |r: &mut Run| r.samples.iter_mut().for_each(|s| s["drm"] = serde_json::json!([]));
        let mut no_drm = Run { start: r.start.clone(), end: r.end.clone(), samples: r.samples.clone(), events: r.events.clone() };
        drm(&mut no_drm);
        assert_eq!(status(&no_drm).0, "valid", "NVIDIA EGL opens no DRM node");
        set(r, "cpu", "", Value::Null);
        assert_eq!(status(r).1, vec!["opened a GPU: 0000:00:02.0"]);
        r.start["ac_online"] = serde_json::json!("0");
        set(r, "default", "", Value::Null);
        assert_eq!(status(r).1, vec!["on battery power"]);
    }
}
