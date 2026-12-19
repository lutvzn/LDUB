//! Shared LDUB workload: page IDs, dimensions, fixtures, five-second scripts,
//! checkpoints and the app-side event recorder. Every UI implementation reads
//! its schedule from here so the work stays equivalent across toolkits.

pub mod args;
pub mod cells;
pub mod controls;
pub mod ease;
pub mod motion;
pub mod progress;
pub mod record;
pub mod scrolling;

pub use ease::{Ease, Key, sample};

/// Bump when any page, fixture, schedule or checkpoint changes.
pub const WORKLOAD_VERSION: &str = "2";

/// Logical size of the whole window content area (the shell plus the page).
pub const WINDOW_W: i32 = 960;
pub const WINDOW_H: i32 = 640;
/// Height of the shell header that holds the title and the page selector.
pub const HEADER_H: i32 = 48;
/// Space left for the mounted page below the header.
pub const PAGE_H: i32 = WINDOW_H - HEADER_H;

/// Every active page repeats a script with this period, in seconds.
pub const PERIOD: f64 = 5.0;

/// Run protocol. Shortened from PLAN.md's 15 s / 30 s / 5 repeats on request (about 27 min a suite).
pub const WARMUP_S: f64 = 5.0;
pub const MEASURE_S: f64 = 15.0;
pub const SAMPLE_MS: u64 = 250;
pub const REPEATS: u32 = 3;

/// Prefix of the window app ID / Wayland `app_id` of every LDUB app.
pub const APP_ID_PREFIX: &str = "dev.ldub.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Baseline,
    /// Everything at once: controls, progress, a scrolling list, live text cells and animated tiles.
    Dashboard,
}

impl Page {
    pub const ALL: [Page; 2] = [Page::Baseline, Page::Dashboard];

    pub fn id(self) -> &'static str {
        match self {
            Page::Baseline => "baseline",
            Page::Dashboard => "dashboard",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::Baseline => "Baseline",
            Page::Dashboard => "Dashboard",
        }
    }

    pub fn from_id(id: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn index(self) -> usize {
        Page::ALL.iter().position(|p| *p == self).unwrap()
    }

    /// Pages with a running five-second script. The others are measured at rest.
    pub fn active(self) -> bool {
        self == Page::Dashboard
    }

    /// Images the page must have loaded before it is ready: each artwork as a PNG
    /// tile, an SVG tile and a list icon.
    pub fn expected_assets(self) -> usize {
        match self {
            Page::Baseline => 0,
            Page::Dashboard => 3 * ASSETS.len(),
        }
    }
}

/// Width of each of the Dashboard's two columns. Left: controls over progress.
/// Right: the list, the text cells and the tiles, top to bottom.
pub const COLUMN_W: i32 = WINDOW_W / 2;
pub const LIST_H: i32 = 200;
pub const CELLS_H: i32 = 200;
pub const TILES_H: i32 = PAGE_H - LIST_H - CELLS_H;

/// The twelve artworks, in grid order (row-major, four columns by three rows).
pub const ASSETS: [&str; 12] = [
    "circle", "square", "triangle", "diamond", "hexagon", "star", "ring", "cross", "heart", "moon",
    "bolt", "wave",
];
/// Directory holding `png/` and `svg/`. `LDUB_ASSETS` overrides the path baked in
/// at build time (the build container mounts the repo at the same path as the host).
pub fn assets_dir() -> std::path::PathBuf {
    match std::env::var_os("LDUB_ASSETS") {
        Some(p) => p.into(),
        None => concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
    }
}

pub fn png_path(i: usize) -> std::path::PathBuf {
    assets_dir().join("png").join(format!("{}.png", ASSETS[i]))
}

pub fn svg_path(i: usize) -> std::path::PathBuf {
    assets_dir().join("svg").join(format!("{}.svg", ASSETS[i]))
}

/// Script time within the current period.
pub fn phase(elapsed: f64) -> f64 {
    elapsed.rem_euclid(PERIOD)
}

/// Indices of the schedule `times` (each within one period) crossed when the
/// elapsed script time moves from `prev` (exclusive) to `now` (inclusive).
/// A slow app that skips past several entries still performs every one, in order.
pub fn crossed(prev: f64, now: f64, times: &[f64]) -> Vec<usize> {
    let mut out: Vec<(f64, usize)> = Vec::new();
    if now <= prev {
        return Vec::new();
    }
    let first = (prev / PERIOD).floor() as i64;
    let last = (now / PERIOD).floor() as i64;
    for cycle in first..=last {
        let base = cycle as f64 * PERIOD;
        for (i, t) in times.iter().enumerate() {
            let at = base + t;
            if at > prev && at <= now {
                out.push((at, i));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, i)| i).collect()
}

/// A checkpoint failure, with a human-readable reason.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckError(pub String);

/// Compare a checkpoint reported by an app against the shared expectation.
/// `t` is the script time (within the period) at which the app sampled `values`.
pub fn verify(page: Page, name: &str, t: f64, values: &[(&str, f64)]) -> Result<(), CheckError> {
    let get = |k: &str| {
        values
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| *v)
            .ok_or_else(|| CheckError(format!("{}:{name}: missing value {k}", page.id())))
    };
    let near = |k: &str, want: f64, tol: f64| -> Result<(), CheckError> {
        let got = get(k)?;
        if (got - want).abs() <= tol {
            Ok(())
        } else {
            Err(CheckError(format!(
                "{}:{name}@{t:.3}: {k}={got:.3}, expected {want:.3}±{tol}",
                page.id()
            )))
        }
    };
    let has = |checks: &[(f64, &str)]| checks.iter().any(|c| c.1 == name);
    if page != Page::Dashboard {
        return Err(CheckError(format!("{}: page has no checkpoints", page.id())));
    }
    if has(motion::CHECKS) {
        // Render-thread motion (Qt animators, Rune sequences) has no readable value;
        // those checkpoints are verified by screenshots instead.
        if values.iter().any(|(k, v)| *k == "unobservable" && *v == 1.0) {
            return Ok(());
        }
        motion::verify(name, t, &near)
    } else if has(controls::CHECKS) {
        controls::verify(name, t, &near)
    } else if has(progress::CHECKS) {
        progress::verify(name, t, &near)
    } else if has(scrolling::CHECKS) {
        scrolling::verify(name, t, &near)
    } else if has(cells::CHECKS) {
        cells::verify(name, t, &near)
    } else {
        Err(CheckError(format!("{}: unknown checkpoint {name}", page.id())))
    }
}

/// Checkpoint names and nominal script times for a page.
pub fn checkpoints(page: Page) -> &'static [(f64, &'static str)] {
    static ALL: std::sync::LazyLock<Vec<(f64, &str)>> = std::sync::LazyLock::new(|| {
        [controls::CHECKS, progress::CHECKS, motion::CHECKS, scrolling::CHECKS, cells::CHECKS].concat()
    });
    match page {
        Page::Baseline => &[],
        Page::Dashboard => &ALL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossed_handles_wrap_and_skips() {
        let times = [1.0, 4.0];
        assert_eq!(crossed(0.0, 0.5, &times), Vec::<usize>::new());
        assert_eq!(crossed(0.5, 1.0, &times), vec![0]);
        // A late frame that jumps over the wrap still performs both, in order.
        assert_eq!(crossed(3.9, 6.5, &times), vec![1, 0]);
        // Several missed periods replay every action.
        assert_eq!(crossed(0.0, 10.0, &times).len(), 4);
    }

    #[test]
    fn page_ids_round_trip() {
        for p in Page::ALL {
            assert_eq!(Page::from_id(p.id()), Some(p));
        }
    }

    #[test]
    fn every_checkpoint_passes_against_its_own_expectation() {
        let names: std::collections::HashSet<_> = checkpoints(Page::Dashboard).iter().map(|c| c.1).collect();
        assert_eq!(names.len(), checkpoints(Page::Dashboard).len(), "names must be unique");
        for &(t, name) in checkpoints(Page::Dashboard) {
            let vals: Vec<(&str, f64)> = [
                controls::expected(t).values(),
                progress::values(t),
                motion::values(t),
                vec![("offset", scrolling::offset(t)), ("cell", cells::value(0, t) as f64)],
            ]
            .concat();
            verify(Page::Dashboard, name, t, &vals).unwrap();
        }
    }
}
