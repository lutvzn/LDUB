//! Dashboard tiles: a grid of artwork tiles, each fading, sliding, scaling or
//! rotating (tile `i` uses track `i % 4`). Tile `i` shows artwork `i % 12`, as PNG
//! or SVG in alternating runs of twelve ([`is_svg`]).

use crate::ease::{Ease, Key, key, sample};

pub const COLS: usize = 8;
pub const ROWS: usize = 4;
pub const COUNT: usize = COLS * ROWS;
/// Small enough that a rotating tile stays inside its grid cell.
pub const TILE: f64 = 32.0;
/// Artwork size inside a tile.
pub const ART: f64 = 24.0;
/// Tile fill colours (sRGB hex) so every app paints the same tiles.
pub const COLORS: [&str; 4] = ["#3b82f6", "#10b981", "#f59e0b", "#ef4444"];

pub fn is_svg(i: usize) -> bool {
    (i / crate::ASSETS.len()) % 2 == 1
}

/// Top-left corner of tile `i` within the tile area.
pub fn origin(i: usize) -> (f64, f64) {
    let (w, h) = (crate::COLUMN_W as f64 / COLS as f64, crate::TILES_H as f64 / ROWS as f64);
    ((i % COLS) as f64 * w, (i / COLS) as f64 * h + (h - TILE) / 2.0)
}

pub const FADE: &[Key] =
    &[key(0.0, 1.0, Ease::Linear), key(2.5, 0.2, Ease::InOut), key(5.0, 1.0, Ease::InOut)];
/// Horizontal offset in logical pixels.
pub const SLIDE: &[Key] =
    &[key(0.0, 0.0, Ease::Linear), key(2.5, 20.0, Ease::InOut), key(5.0, 0.0, Ease::InOut)];
pub const SCALE: &[Key] =
    &[key(0.0, 1.0, Ease::Linear), key(2.5, 0.5, Ease::InOut), key(5.0, 1.0, Ease::InOut)];
/// Clockwise rotation in degrees about the tile centre.
pub const ROTATE: &[Key] = &[key(0.0, 0.0, Ease::Linear), key(5.0, 360.0, Ease::Linear)];

pub const TRACKS: [&[Key]; 4] = [FADE, SLIDE, SCALE, ROTATE];

pub fn opacity(t: f64) -> f64 {
    sample(FADE, t)
}
pub fn slide(t: f64) -> f64 {
    sample(SLIDE, t)
}
pub fn scale(t: f64) -> f64 {
    sample(SCALE, t)
}
pub fn rotate(t: f64) -> f64 {
    sample(ROTATE, t)
}

pub const CHECKS: &[(f64, &str)] = &[(1.25, "tiles-quarter"), (2.5, "tiles-half"), (3.75, "tiles-three-quarters")];

pub fn values(t: f64) -> Vec<(&'static str, f64)> {
    vec![("opacity", opacity(t)), ("slide", slide(t)), ("scale", scale(t)), ("rotate", rotate(t))]
}

pub(crate) fn verify(
    _name: &str,
    t: f64,
    near: &dyn Fn(&str, f64, f64) -> Result<(), crate::CheckError>,
) -> Result<(), crate::CheckError> {
    near("opacity", opacity(t), 0.05)?;
    near("slide", slide(t), 8.0)?;
    near("scale", scale(t), 0.03)?;
    near("rotate", rotate(t), 6.0)
}
