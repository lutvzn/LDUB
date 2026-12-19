//! App-side recorder. Frame and checkpoint events are buffered in memory and
//! written once, when the app quits, so recording never wakes an idle app or
//! touches the disk while it is measured.
//!
//! Output is JSON Lines; timestamps are `CLOCK_MONOTONIC` nanoseconds, the clock
//! the runner samples with and Wayland presentation feedback reports.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Mutex;

static EVENTS: Mutex<String> = Mutex::new(String::new());

pub fn mono_ns() -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: valid out-pointer; CLOCK_MONOTONIC is always available on Linux.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// Convert a `std::time::Instant` (CLOCK_MONOTONIC on Linux) to monotonic nanoseconds.
pub fn instant_ns(at: std::time::Instant) -> u64 {
    let (now_i, now_ns) = (std::time::Instant::now(), mono_ns());
    if at <= now_i {
        now_ns - (now_i - at).as_nanos() as u64
    } else {
        now_ns + (at - now_i).as_nanos() as u64
    }
}

fn push(line: std::fmt::Arguments) {
    let mut ev = EVENTS.lock().unwrap();
    if ev.capacity() == 0 {
        ev.reserve(1 << 20);
    }
    ev.write_fmt(line).unwrap();
    ev.push('\n');
}

/// A main-window update the compositor presented at `ns` (presentation clock).
/// `seq` is the display refresh counter when the source provides one.
pub fn presented(ns: u64, refresh_ns: Option<u64>, seq: Option<u64>) {
    push(format_args!(
        r#"{{"e":"present","ns":{ns},"refresh_ns":{},"seq":{}}}"#,
        opt(refresh_ns),
        opt(seq)
    ));
}

/// A submitted update the compositor discarded (never shown). `at_ns` is when the
/// app learned about it.
pub fn discarded(at_ns: u64) {
    push(format_args!(r#"{{"e":"discard","ns":{at_ns}}}"#));
}

/// A frame cycle that ended without presentation feedback for an unknown reason.
pub fn unpresented(at_ns: u64) {
    push(format_args!(r#"{{"e":"unpresented","ns":{at_ns}}}"#));
}

/// A checkpoint: the visible state sampled at script time `t`.
pub fn check(name: &str, t: f64, values: &[(&str, f64)]) {
    let mut v = String::new();
    for (i, (k, x)) in values.iter().enumerate() {
        let _ = write!(v, "{}\"{}\":{}", if i > 0 { "," } else { "" }, esc(k), num(*x));
    }
    push(format_args!(
        r#"{{"e":"check","ns":{},"name":"{}","t":{},"values":{{{v}}}}}"#,
        mono_ns(),
        esc(name),
        num(t)
    ));
}

/// Free-form metadata (renderer, toolkit version, ...).
pub fn note(key: &str, value: &str) {
    push(format_args!(r#"{{"e":"note","key":"{}","value":"{}"}}"#, esc(key), esc(value)));
}

/// Tell the runner the window is visible with assets loaded. One line on stdout.
pub fn ready(app: &str, page: crate::Page, script_t0_ns: u64, assets: usize, toolkit: &str) {
    let now = mono_ns();
    push(format_args!(r#"{{"e":"ready","ns":{now},"assets":{assets}}}"#));
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        r#"LDUB-READY {{"ns":{now},"script_t0_ns":{script_t0_ns},"app":"{}","page":"{}","assets":{assets},"toolkit":"{}"}}"#,
        esc(app),
        page.id(),
        esc(toolkit)
    );
    let _ = out.flush();
}

/// Write every buffered event to `path`.
pub fn flush(path: &std::path::Path) -> std::io::Result<()> {
    let ev = std::mem::take(&mut *EVENTS.lock().unwrap());
    std::fs::write(path, ev)
}

fn opt(v: Option<u64>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

fn num(x: f64) -> String {
    if x.is_finite() { format!("{x}") } else { "null".into() }
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_json() {
        assert_eq!(esc("a\"b\\c\n"), "a\\\"b\\\\c\\u000a");
    }

    #[test]
    fn instant_round_trips() {
        let i = std::time::Instant::now();
        let a = mono_ns();
        let b = instant_ns(i);
        assert!(a.abs_diff(b) < 5_000_000);
    }
}
