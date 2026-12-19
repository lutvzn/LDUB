//! Controls page: two labeled sliders, a switch, a checkbox, a Reset button and an
//! eight-option dropdown. Each period sweeps the sliders, toggles the switch and
//! checkbox, opens the dropdown, selects an option and presses Reset.

use crate::ease::{Ease, Key, key, sample};

pub const SLIDER_MIN: f64 = 0.0;
pub const SLIDER_MAX: f64 = 100.0;
pub const SLIDER_A_LABEL: &str = "Alpha";
pub const SLIDER_B_LABEL: &str = "Beta";
pub const SWITCH_LABEL: &str = "Switch";
pub const CHECK_LABEL: &str = "Checkbox";
pub const BUTTON_LABEL: &str = "Reset";
pub const DROPDOWN_LABEL: &str = "Planet";

/// Values Reset restores.
pub const DEFAULT_A: f64 = 0.0;
pub const DEFAULT_B: f64 = 100.0;
pub const DEFAULT_SELECTED: u32 = 0;

pub const OPTIONS: [&str; 8] =
    ["Mercury", "Venus", "Earth", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune"];

/// Sweep tracks; they apply from 0 s until `SWEEP_END`, then the sliders hold.
pub const SWEEP_END: f64 = 1.5;
pub const SLIDER_A: &[Key] = &[key(0.0, 0.0, Ease::Linear), key(SWEEP_END, 100.0, Ease::InOut)];
pub const SLIDER_B: &[Key] = &[key(0.0, 100.0, Ease::Linear), key(SWEEP_END, 0.0, Ease::InOut)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    SwitchOn,
    CheckOn,
    OpenMenu,
    /// Choose this option index from the open dropdown, which closes it.
    Select(u32),
    /// Press the Reset button: sliders, switch, checkbox and dropdown return to defaults.
    Reset,
}

pub const SELECT_INDEX: u32 = 5;

pub const ACTIONS: &[(f64, Action)] = &[
    (1.8, Action::SwitchOn),
    (2.1, Action::CheckOn),
    (2.5, Action::OpenMenu),
    (3.3, Action::Select(SELECT_INDEX)),
    (4.0, Action::Reset),
];

pub fn action_times() -> Vec<f64> {
    ACTIONS.iter().map(|a| a.0).collect()
}

/// Checkpoints sit at least 0.2 s away from every action.
pub const CHECKS: &[(f64, &str)] = &[
    (0.75, "sweep"),
    (2.3, "toggled"),
    (2.9, "menu-open"),
    (3.7, "selected"),
    (4.5, "reset"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub a: f64,
    pub b: f64,
    pub switch: bool,
    pub check: bool,
    pub menu_open: bool,
    pub selected: u32,
}

impl State {
    pub fn values(&self) -> Vec<(&'static str, f64)> {
        vec![
            ("a", self.a),
            ("b", self.b),
            ("switch", self.switch as u8 as f64),
            ("check", self.check as u8 as f64),
            ("menu_open", self.menu_open as u8 as f64),
            ("selected", self.selected as f64),
        ]
    }
}

/// Slider values the script sets while sweeping, or `None` once the sweep ended.
pub fn sweep(t: f64) -> Option<(f64, f64)> {
    (t <= SWEEP_END).then(|| (sample(SLIDER_A, t), sample(SLIDER_B, t)))
}

/// Expected visible state at script time `t`.
pub fn expected(t: f64) -> State {
    let after = |at: f64| t >= at;
    let mut s = State {
        a: sample(SLIDER_A, t),
        b: sample(SLIDER_B, t),
        switch: after(1.8),
        check: after(2.1),
        menu_open: after(2.5) && !after(3.3),
        selected: if after(3.3) { SELECT_INDEX } else { DEFAULT_SELECTED },
    };
    if after(4.0) {
        s = State {
            a: DEFAULT_A,
            b: DEFAULT_B,
            switch: false,
            check: false,
            menu_open: false,
            selected: DEFAULT_SELECTED,
        };
    }
    s
}

/// Slider tolerance covers one late frame at 30 Hz on the steepest part of the sweep.
const SLIDER_TOL: f64 = 5.0;

pub(crate) fn verify(
    name: &str,
    t: f64,
    near: &dyn Fn(&str, f64, f64) -> Result<(), crate::CheckError>,
) -> Result<(), crate::CheckError> {
    let e = expected(t);
    if name == "sweep" {
        near("a", e.a, SLIDER_TOL)?;
        near("b", e.b, SLIDER_TOL)?;
        return Ok(());
    }
    near("a", e.a, SLIDER_TOL)?;
    near("b", e.b, SLIDER_TOL)?;
    near("switch", e.switch as u8 as f64, 0.0)?;
    near("check", e.check as u8 as f64, 0.0)?;
    near("menu_open", e.menu_open as u8 as f64, 0.0)?;
    near("selected", e.selected as f64, 0.0)
}
