//! Scrolling page: a 1,000-row list of fixed-height rows with an icon and text,
//! scrolled down and back over the same distance every period.

use crate::ease::{Ease, Key, key, sample};

pub const ROWS: usize = 1000;
pub const ROW_H: f64 = 32.0;
pub const ICON: f64 = 24.0;
/// Scroll distance: 100 rows down, then back.
pub const DISTANCE: f64 = 100.0 * ROW_H;

pub const OFFSET: &[Key] = &[
    key(0.0, 0.0, Ease::Linear),
    key(2.5, DISTANCE, Ease::InOut),
    key(5.0, 0.0, Ease::InOut),
];

/// Vertical scroll offset in logical pixels at script time `t`.
pub fn offset(t: f64) -> f64 {
    sample(OFFSET, t)
}

/// Text of row `i`; the icon is artwork `i % 12`.
pub fn row_text(i: usize) -> String {
    format!("Row {:04} · {}", i + 1, crate::ASSETS[i % crate::ASSETS.len()])
}

pub const CHECKS: &[(f64, &str)] = &[(1.25, "list-down"), (2.5, "list-bottom"), (3.75, "list-up")];

pub(crate) fn verify(
    _name: &str,
    t: f64,
    near: &dyn Fn(&str, f64, f64) -> Result<(), crate::CheckError>,
) -> Result<(), crate::CheckError> {
    // Two rows covers a late frame at 30 Hz on the steepest part of the path.
    near("offset", offset(t), 2.0 * ROW_H)
}
