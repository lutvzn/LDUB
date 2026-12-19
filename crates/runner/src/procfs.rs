//! Sampling one process from /proc: CPU ticks, RSS/PSS and DRM client counters.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// One DRM client (a file description on a DRM device), as `drm-usage-stats` reports it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrmClient {
    pub driver: String,
    pub pdev: String,
    pub client_id: String,
    /// `drm-engine-<name>`: busy nanoseconds.
    pub engines: BTreeMap<String, u64>,
    /// `drm-engine-capacity-<name>`: parallel engines of that class (default 1).
    pub capacity: BTreeMap<String, u64>,
    /// `drm-cycles-<name>` and `drm-total-cycles-<name>` (Xe and similar drivers).
    pub cycles: BTreeMap<String, (u64, u64)>,
}

impl DrmClient {
    pub fn key(&self) -> (String, String) {
        (self.pdev.clone(), self.client_id.clone())
    }

    pub fn to_json(&self) -> Value {
        json!({
            "driver": self.driver, "pdev": self.pdev, "client": self.client_id,
            "engines": self.engines, "capacity": self.capacity,
            "cycles": self.cycles.iter().map(|(k, (c, t))| (k.clone(), json!([c, t]))).collect::<serde_json::Map<_, _>>(),
        })
    }

    pub fn from_json(v: &Value) -> Option<DrmClient> {
        let map = |k: &str| -> BTreeMap<String, u64> {
            v[k].as_object()
                .map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_u64()?))).collect())
                .unwrap_or_default()
        };
        Some(DrmClient {
            driver: v["driver"].as_str()?.into(),
            pdev: v["pdev"].as_str().unwrap_or("").into(),
            client_id: v["client"].as_str()?.into(),
            engines: map("engines"),
            capacity: map("capacity"),
            cycles: v["cycles"]
                .as_object()
                .map(|o| {
                    o.iter().filter_map(|(k, v)| Some((k.clone(), (v[0].as_u64()?, v[1].as_u64()?)))).collect()
                })
                .unwrap_or_default(),
        })
    }
}

/// user + system CPU ticks of the whole process (all threads) from `/proc/<pid>/stat`.
pub fn parse_stat(s: &str) -> Option<u64> {
    // The command name may contain spaces and parentheses; fields resume after the last ')'.
    let rest = &s[s.rfind(')')? + 2..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    // After ')': state(3) ... utime is field 14, stime 15 (1-based in proc(5)).
    let utime: u64 = f.get(11)?.parse().ok()?;
    let stime: u64 = f.get(12)?.parse().ok()?;
    Some(utime + stime)
}

/// (Rss, Pss) in KiB from `/proc/<pid>/smaps_rollup`.
pub fn parse_smaps_rollup(s: &str) -> (Option<u64>, Option<u64>) {
    let field = |name: &str| {
        s.lines()
            .find(|l| l.starts_with(name) && l[name.len()..].starts_with(':'))
            .and_then(|l| l[name.len() + 1..].split_whitespace().next()?.parse().ok())
    };
    (field("Rss"), field("Pss"))
}

/// A DRM client from one `/proc/<pid>/fdinfo/<fd>`; `None` for non-DRM descriptors.
pub fn parse_fdinfo(s: &str) -> Option<DrmClient> {
    let mut c = DrmClient::default();
    let mut total_cycles: BTreeMap<String, u64> = BTreeMap::new();
    let mut cycles: BTreeMap<String, u64> = BTreeMap::new();
    for line in s.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let v = v.trim();
        let num = || v.split_whitespace().next().and_then(|n| n.parse::<u64>().ok());
        if k == "drm-driver" {
            c.driver = v.into();
        } else if k == "drm-pdev" {
            c.pdev = v.into();
        } else if k == "drm-client-id" {
            c.client_id = v.into();
        } else if let Some(e) = k.strip_prefix("drm-engine-capacity-") {
            if let Some(n) = num() {
                c.capacity.insert(e.into(), n);
            }
        } else if let Some(e) = k.strip_prefix("drm-engine-") {
            // Busy time must be in ns; skip other units rather than misreport them.
            if v.ends_with(" ns") {
                if let Some(n) = num() {
                    c.engines.insert(e.into(), n);
                }
            }
        } else if let Some(e) = k.strip_prefix("drm-total-cycles-") {
            if let Some(n) = num() {
                total_cycles.insert(e.into(), n);
            }
        } else if let Some(e) = k.strip_prefix("drm-cycles-") {
            if let Some(n) = num() {
                cycles.insert(e.into(), n);
            }
        }
    }
    for (e, n) in cycles {
        if let Some(t) = total_cycles.get(&e) {
            c.cycles.insert(e, (n, *t));
        }
    }
    (!c.driver.is_empty() && !c.client_id.is_empty()).then_some(c)
}

/// Every DRM client of `pid`, deduplicated by (pdev, client-id): several descriptors
/// (dup'ed or re-opened) can share one client and its counters.
pub fn drm_clients(pid: u32) -> Vec<DrmClient> {
    let mut out: BTreeMap<(String, String), DrmClient> = BTreeMap::new();
    let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { return Vec::new() };
    for fd in dir.flatten() {
        let Ok(target) = std::fs::read_link(fd.path()) else { continue };
        if !target.starts_with("/dev/dri/") {
            continue;
        }
        let info = format!("/proc/{pid}/fdinfo/{}", fd.file_name().to_string_lossy());
        if let Some(c) = std::fs::read_to_string(info).ok().as_deref().and_then(parse_fdinfo) {
            out.entry(c.key()).or_insert(c);
        }
    }
    dedup(out.into_values().collect())
}

pub fn dedup(clients: Vec<DrmClient>) -> Vec<DrmClient> {
    let mut m: BTreeMap<(String, String), DrmClient> = BTreeMap::new();
    for c in clients {
        m.entry(c.key()).or_insert(c);
    }
    m.into_values().collect()
}

pub struct Sample {
    pub ns: u64,
    pub cpu_ticks: Option<u64>,
    pub rss_kb: Option<u64>,
    pub pss_kb: Option<u64>,
    pub drm: Vec<DrmClient>,
}

pub fn sample(pid: u32, ns: u64) -> Sample {
    let read = |f: &str| std::fs::read_to_string(format!("/proc/{pid}/{f}")).ok();
    let cpu_ticks = read("stat").as_deref().and_then(parse_stat);
    let (rss_kb, pss_kb) = read("smaps_rollup").as_deref().map(parse_smaps_rollup).unwrap_or((None, None));
    Sample { ns, cpu_ticks, rss_kb, pss_kb, drm: drm_clients(pid) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NIRI_FDINFO: &str = include_str!("../tests/fixtures/fdinfo-i915.txt");
    const XE_FDINFO: &str = include_str!("../tests/fixtures/fdinfo-xe.txt");
    const NO_ENGINES: &str = include_str!("../tests/fixtures/fdinfo-no-engines.txt");

    #[test]
    fn stat_sums_user_and_system_ticks() {
        let s = "1234 (weird ) name) S 1 1234 1234 0 -1 4194560 100 0 0 0 250 50 0 0 20 0 9 0 100 0 0";
        assert_eq!(parse_stat(s), Some(300));
    }

    #[test]
    fn smaps_rollup_reads_rss_and_pss() {
        let s = "00400000-7fff [rollup]\nRss:              123456 kB\nPss:               98765 kB\nPss_Anon:  1 kB\n";
        assert_eq!(parse_smaps_rollup(s), (Some(123456), Some(98765)));
    }

    #[test]
    fn i915_fdinfo_parses_engines() {
        let c = parse_fdinfo(NIRI_FDINFO).unwrap();
        assert_eq!(c.driver, "i915");
        assert_eq!(c.client_id, "49");
        assert_eq!(c.engines["render"], 272216899136);
        assert_eq!(c.engines["copy"], 0);
        assert_eq!(c.capacity["video"], 2);
    }

    #[test]
    fn xe_fdinfo_parses_cycles() {
        let c = parse_fdinfo(XE_FDINFO).unwrap();
        assert_eq!(c.cycles["rcs"], (28257900, 22672737083));
        assert!(c.engines.is_empty());
    }

    #[test]
    fn missing_counters_give_a_client_without_engines() {
        let c = parse_fdinfo(NO_ENGINES).unwrap();
        assert!(c.engines.is_empty() && c.cycles.is_empty());
        assert_eq!(parse_fdinfo("pos: 0\nflags: 02\n"), None);
    }

    #[test]
    fn duplicate_descriptors_count_once() {
        let a = parse_fdinfo(NIRI_FDINFO).unwrap();
        let mut b = a.clone();
        b.engines.insert("render".into(), 272216988264);
        let other = DrmClient { client_id: "50".into(), ..a.clone() };
        let d = dedup(vec![a.clone(), b, other]);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].engines["render"], 272216899136);
    }

    #[test]
    fn json_round_trip() {
        let c = parse_fdinfo(XE_FDINFO).unwrap();
        assert_eq!(DrmClient::from_json(&c.to_json()).unwrap(), c);
    }
}
