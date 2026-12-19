//! Rune: a rune-kit TextInput, Checkbox, Slider and a short list, printing each change.

// cxx-qt's build script links its Qt init code into every binary of this crate.
use cxx_qt as _;
use cxx_qt_lib as _;
use rune::{AppSpec, Cx, Direction, El, TextEdit, col, el, text};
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
    // rune-kit has no list control: the list states its roles and takes arrow keys as a roving focus group.
    let list = col().key("fruit").role("list").label("Fruit").focus_group().w(280.0).gap(4.0).children(
        ["Apple", "Banana", "Cherry"].map(|name| el().key(name).role("listitem").label(name).focusable(true).child(text(name.to_owned()).font(k.ty.ui).color(k.c.text_base))),
    );
    // Rune leaves layout direction to the app: follow the locale, as GTK does by itself.
    let rtl = std::env::var("LANG").is_ok_and(|l| ["ar", "he", "fa", "ur"].iter().any(|p| l.starts_with(p)));
    col().dir(if rtl { Direction::Rtl } else { Direction::Ltr }).w_full().h_full().center().gap(12.0).child(input).child(check).child(col().w(280.0).child(slider)).child(list)
}

fn main() {
    rune::run(AppSpec::new("Text check · Rune", (480.0, 360.0), State::default, view));
}
