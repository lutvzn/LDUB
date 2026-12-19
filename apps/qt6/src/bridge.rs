//! The `Workload` QML singleton: the shared spec as JSON, script time, checkpoints,
//! readiness and the automated quit. QML calls it on page mounts, schedule events
//! and checkpoints, never per frame.

use crate::present;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use ldub_workload::{self as wl, Page, args::Args, record};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, spec)]
        #[qproperty(bool, ready)]
        type Workload = super::WorkloadRust;

        /// Seconds since the mounted page's script origin (CLOCK_MONOTONIC).
        #[qinvokable]
        fn elapsed(self: &Workload) -> f64;

        /// A page mounted (or finished loading `assets` images).
        #[qinvokable]
        fn mounted(self: Pin<&mut Workload>, page: &QString, assets: i32);

        /// Called by a timer only until ready: drains presentation feedback.
        #[qinvokable]
        fn poll(self: Pin<&mut Workload>);

        #[qinvokable]
        fn check(self: &Workload, name: &QString, t: f64, values: &QString);

        /// Milliseconds after ready to quit, or 0 when interactive.
        #[qinvokable]
        #[cxx_name = "quitAfter"]
        fn quit_after(self: &Workload) -> i32;

        /// Flush buffered events before quitting.
        #[qinvokable]
        fn finish(self: &Workload);
    }
}

pub struct WorkloadRust {
    spec: QString,
    ready: bool,
    args: Args,
    page: Page,
    t0_ns: u64,
    assets: usize,
}

impl Default for WorkloadRust {
    fn default() -> Self {
        let args = Args::from_env();
        let page = args.start_page();
        Self {
            spec: QString::from(&spec_json(&args)),
            ready: false,
            page,
            args,
            t0_ns: record::mono_ns(),
            assets: 0,
        }
    }
}

impl qobject::Workload {
    fn elapsed(&self) -> f64 {
        (record::mono_ns() - self.rust().t0_ns) as f64 / 1e9
    }

    fn mounted(mut self: Pin<&mut Self>, page: &QString, assets: i32) {
        let page = Page::from_id(&String::from(page)).expect("known page");
        let mut r = self.as_mut().rust_mut();
        if r.page != page || r.t0_ns == 0 {
            record::note("mounted", page.id());
        }
        if r.page != page {
            r.t0_ns = record::mono_ns();
        }
        r.page = page;
        r.assets = assets.max(0) as usize;
    }

    fn poll(mut self: Pin<&mut Self>) {
        present::poll();
        let r = self.rust();
        if r.ready || r.assets < r.page.expected_assets() || present::last_present_ns() <= r.t0_ns {
            return;
        }
        record::ready("qt6", r.page, r.t0_ns, r.assets, &format!("Qt {}", qt_version()));
        self.as_mut().set_ready(true);
    }

    fn check(&self, name: &QString, t: f64, values: &QString) {
        let parsed: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&String::from(values)).unwrap_or_default();
        let vals: Vec<(&str, f64)> =
            parsed.iter().map(|(k, v)| (k.as_str(), v.as_f64().unwrap_or(f64::NAN))).collect();
        record::check(&String::from(name), t, &vals);
    }

    fn quit_after(&self) -> i32 {
        self.rust().args.quit_after.map_or(0, |s| (s * 1000.0).round() as i32)
    }

    fn finish(&self) {
        present::finish();
        if let Some(path) = &self.rust().args.events {
            if let Err(e) = record::flush(path) {
                eprintln!("ldub-qt6: writing events: {e}");
            }
        }
    }
}

fn qt_version() -> String {
    crate::ffi::ffi::ldub_qt_version()
}

fn keys(k: &[wl::Key]) -> serde_json::Value {
    k.iter().map(|k| serde_json::json!({"t": k.t, "v": k.v, "bezier": k.ease.bezier()})).collect()
}

fn checks(c: &[(f64, &str)]) -> serde_json::Value {
    c.iter().map(|(t, n)| serde_json::json!({"t": t, "name": n})).collect()
}

/// Everything QML needs from the shared crate, read once at startup.
fn spec_json(args: &Args) -> String {
    use wl::{controls as c, motion as m, scrolling as s};
    let url = |p: std::path::PathBuf| format!("file://{}", p.canonicalize().unwrap_or(p).display());
    let actions: Vec<serde_json::Value> = c::ACTIONS
        .iter()
        .map(|(t, a)| match a {
            c::Action::SwitchOn => serde_json::json!({"t": t, "kind": "switch-on"}),
            c::Action::CheckOn => serde_json::json!({"t": t, "kind": "check-on"}),
            c::Action::OpenMenu => serde_json::json!({"t": t, "kind": "open-menu"}),
            c::Action::Select(i) => serde_json::json!({"t": t, "kind": "select", "index": i}),
            c::Action::Reset => serde_json::json!({"t": t, "kind": "reset"}),
        })
        .collect();
    serde_json::json!({
        "pages": Page::ALL.map(|p| serde_json::json!({"id": p.id(), "title": p.title()})),
        "startPage": args.start_page().index(),
        "automated": args.automated(),
        "width": wl::WINDOW_W, "height": wl::WINDOW_H, "headerHeight": wl::HEADER_H, "pageHeight": wl::PAGE_H,
        "period": wl::PERIOD,
        "assets": wl::ASSETS,
        "columnWidth": wl::COLUMN_W, "listHeight": wl::LIST_H, "cellsHeight": wl::CELLS_H, "tilesHeight": wl::TILES_H,
        "cells": {
            "fontPx": wl::cells::FONT_PX, "cols": wl::cells::COLS, "rows": wl::cells::ROWS, "rate": wl::cells::RATE, "step": wl::cells::STEP,
            "checks": checks(wl::cells::CHECKS),
        },
        "png": (0..wl::ASSETS.len()).map(|i| url(wl::png_path(i))).collect::<Vec<_>>(),
        "svg": (0..wl::ASSETS.len()).map(|i| url(wl::svg_path(i))).collect::<Vec<_>>(),
        "controls": {
            "min": c::SLIDER_MIN, "max": c::SLIDER_MAX,
            "labels": {"a": c::SLIDER_A_LABEL, "b": c::SLIDER_B_LABEL, "switch": c::SWITCH_LABEL,
                       "check": c::CHECK_LABEL, "button": c::BUTTON_LABEL, "dropdown": c::DROPDOWN_LABEL},
            "options": c::OPTIONS,
            "defaults": {"a": c::DEFAULT_A, "b": c::DEFAULT_B, "selected": c::DEFAULT_SELECTED},
            "a": keys(c::SLIDER_A), "b": keys(c::SLIDER_B),
            "actions": actions, "checks": checks(c::CHECKS),
        },
        "progress": {"checks": checks(wl::progress::CHECKS)},
        "motion": {
            "tile": m::TILE, "art": m::ART, "count": m::COUNT, "colors": m::COLORS,
            "origins": (0..m::COUNT).map(|i| <[f64; 2]>::from(m::origin(i))).collect::<Vec<_>>(),
            "fade": keys(m::FADE), "slide": keys(m::SLIDE), "scale": keys(m::SCALE), "rotate": keys(m::ROTATE),
            "checks": checks(m::CHECKS),
        },
        "scrolling": {
            "rows": s::ROWS, "rowHeight": s::ROW_H, "icon": s::ICON, "offset": keys(s::OFFSET),
            "checks": checks(s::CHECKS),
        },
    })
    .to_string()
}
