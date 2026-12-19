//! Progress page: two determinate bars moving in opposite directions with
//! percentage labels, plus one indeterminate indicator.

use crate::PERIOD;

/// Fraction (0..=1) of the rising bar at script time `t`.
pub fn rising(t: f64) -> f64 {
    (t / PERIOD).clamp(0.0, 1.0)
}

/// Fraction (0..=1) of the falling bar at script time `t`.
pub fn falling(t: f64) -> f64 {
    1.0 - rising(t)
}

/// Percentage label for a fraction, e.g. "37%".
pub fn label(fraction: f64) -> String {
    format!("{}%", (fraction * 100.0).round() as i64)
}

pub const CHECKS: &[(f64, &str)] = &[(1.25, "bars-quarter"), (3.75, "bars-three-quarters")];

pub fn values(t: f64) -> Vec<(&'static str, f64)> {
    vec![("rising", rising(t)), ("falling", falling(t))]
}

/// 3% is 150 ms of travel.
const TOL: f64 = 0.03;

pub(crate) fn verify(
    _name: &str,
    t: f64,
    near: &dyn Fn(&str, f64, f64) -> Result<(), crate::CheckError>,
) -> Result<(), crate::CheckError> {
    near("rising", rising(t), TOL)?;
    near("falling", falling(t), TOL)
}
