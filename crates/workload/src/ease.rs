//! Keyframe tracks and easing curves shared by every implementation.

/// Easing of the segment that arrives at a key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    Linear,
    /// CSS `ease-in-out`: `cubic-bezier(0.42, 0, 0.58, 1)`.
    InOut,
}

impl Ease {
    /// Cubic Bézier control points `(x1, y1, x2, y2)` for toolkits that take them
    /// (Qt `Easing.BezierSpline`, Rune `Easing::cubic`).
    pub const fn bezier(self) -> [f64; 4] {
        match self {
            Ease::Linear => [0.0, 0.0, 1.0, 1.0],
            Ease::InOut => [0.42, 0.0, 0.58, 1.0],
        }
    }

    pub fn apply(self, x: f64) -> f64 {
        match self {
            Ease::Linear => x,
            Ease::InOut => {
                let [x1, y1, x2, y2] = self.bezier();
                cubic_bezier(x1, y1, x2, y2, x)
            }
        }
    }
}

/// A key at script time `t` with value `v`; `ease` shapes the segment arriving here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub t: f64,
    pub v: f64,
    pub ease: Ease,
}

pub const fn key(t: f64, v: f64, ease: Ease) -> Key {
    Key { t, v, ease }
}

/// Sample a track at script time `t`. Holds the first and last values outside the keys.
pub fn sample(keys: &[Key], t: f64) -> f64 {
    let first = keys.first().expect("track needs keys");
    if t <= first.t {
        return first.v;
    }
    for w in keys.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t <= b.t {
            let x = (t - a.t) / (b.t - a.t);
            return a.v + (b.v - a.v) * b.ease.apply(x);
        }
    }
    keys.last().unwrap().v
}

/// Solve a unit cubic Bézier for `y` at `x` (Newton steps with a bisection fallback).
pub fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let bez = |p1: f64, p2: f64, s: f64| {
        let u = 1.0 - s;
        3.0 * u * u * s * p1 + 3.0 * u * s * s * p2 + s * s * s
    };
    let d = |p1: f64, p2: f64, s: f64| {
        let u = 1.0 - s;
        3.0 * u * u * p1 + 6.0 * u * s * (p2 - p1) + 3.0 * s * s * (1.0 - p2)
    };
    let mut s = x;
    for _ in 0..8 {
        let err = bez(x1, x2, s) - x;
        if err.abs() < 1e-7 {
            return bez(y1, y2, s);
        }
        let slope = d(x1, x2, s);
        if slope.abs() < 1e-6 {
            break;
        }
        s -= err / slope;
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    s = x;
    for _ in 0..50 {
        let v = bez(x1, x2, s);
        if (v - x).abs() < 1e-7 {
            break;
        }
        if v < x {
            lo = s;
        } else {
            hi = s;
        }
        s = (lo + hi) / 2.0;
    }
    bez(y1, y2, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_in_out_is_symmetric() {
        assert!((Ease::InOut.apply(0.5) - 0.5).abs() < 1e-6);
        assert!((Ease::InOut.apply(0.25) + Ease::InOut.apply(0.75) - 1.0).abs() < 1e-6);
        assert_eq!(Ease::InOut.apply(0.0), 0.0);
        assert!((Ease::InOut.apply(1.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn sample_holds_and_interpolates() {
        let k = [key(0.0, 0.0, Ease::Linear), key(2.0, 10.0, Ease::Linear)];
        assert_eq!(sample(&k, -1.0), 0.0);
        assert_eq!(sample(&k, 1.0), 5.0);
        assert_eq!(sample(&k, 3.0), 10.0);
    }
}
