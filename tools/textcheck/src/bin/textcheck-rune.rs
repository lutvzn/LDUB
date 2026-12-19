//! Rune: a rune-kit TextInput, Checkbox and Slider, printing each change.

// cxx-qt's build script links its Qt init code into every binary of this crate.
use cxx_qt as _;
use cxx_qt_lib as _;
use rune::{AppSpec, Cx, El, TextEdit, col};
use rune_kit::{Checkbox, Kit, Slider, TextInput};
use std::cell::RefCell;

thread_local! {
    // The view gets `&State`, so the last printed text lives here.
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}

#[derive(Default)]
struct State {
    edit: TextEdit,
    check: bool,
    level: f32,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    LAST.with_borrow_mut(|last| {
        if *last != s.edit.text {
            println!("text: {}", s.edit.text);
            last.clone_from(&s.edit.text);
        }
    });
    let k = Kit::neutral(cx.system_dark());
    let input = TextInput::new(&s.edit)
        .label("Name")
        .placeholder("Type here")
        .on_edit(|s: &mut State| &mut s.edit)
        .build(&k);
    let check = Checkbox::new(s.check)
        .label("Enabled")
        .on_toggle(|s: &mut State| {
            s.check = !s.check;
            println!("check: {}", s.check);
        })
        .build(&k);
    let slider = Slider::new("level", s.level)
        .range(0.0..=100.0)
        .step(1.0)
        .label("Level")
        .hide_label()
        .on_change(|s: &mut State, v: f32, _done: bool| {
            s.level = v;
            println!("slider: {v}");
        })
        .build(&k);
    col().w_full().h_full().center().gap(12.0).child(input).child(check).child(col().w(280.0).child(slider))
}

fn main() {
    rune::run(AppSpec::new("Text check · Rune", (480.0, 240.0), State::default, view));
}
