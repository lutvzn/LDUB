//! Dashboard text cells: a grid of numbers that all change on every frame, so
//! each toolkit has to reshape and repaint a lot of text.

use crate::PERIOD;

pub const COLS: usize = 20;
pub const ROWS: usize = 14;
/// Text size in logical pixels, small enough for every cell to fit.
pub const FONT_PX: i32 = 10;
pub const COUNT: usize = COLS * ROWS;
/// Counts per second; above the display refresh rate so no cell repeats between frames.
pub const RATE: f64 = 200.0;
pub const STEP: usize = 37;

/// Number shown in cell `i` at script time `t`, 0..1000.
pub fn value(i: usize, t: f64) -> u32 {
    ((t.rem_euclid(PERIOD) * RATE) as u32 + (i * STEP) as u32) % 1000
}

pub fn text(i: usize, t: f64) -> String {
    format!("{:03}", value(i, t))
}

pub const CHECKS: &[(f64, &str)] = &[(1.0, "cells-early"), (3.0, "cells-late")];

pub(crate) fn verify(
    _name: &str,
    t: f64,
    near: &dyn Fn(&str, f64, f64) -> Result<(), crate::CheckError>,
) -> Result<(), crate::CheckError> {
    // 30 counts is 150 ms.
    near("cell", value(0, t) as f64, 30.0)
}
