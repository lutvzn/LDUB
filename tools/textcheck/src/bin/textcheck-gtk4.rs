//! GTK 4: an Entry, a CheckButton, a Scale and a short ListBox, printing each change.

// cxx-qt's build script links its Qt init code into every binary of this crate.
use cxx_qt as _;
use cxx_qt_lib as _;
use gtk::{gio, glib, prelude::*};

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("dev.ldub.textcheck.gtk4")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(|app| {
        let entry = gtk::Entry::builder().placeholder_text("Type here").width_chars(30).build();
        entry.update_property(&[gtk::accessible::Property::Label("Name")]);
        entry.connect_changed(|e| println!("text: {}", e.text()));
        let check = gtk::CheckButton::with_label("Enabled");
        check.connect_toggled(|c| println!("check: {}", c.is_active()));
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
        scale.update_property(&[gtk::accessible::Property::Label("Level")]);
        scale.connect_value_changed(|s| println!("slider: {}", s.value()));
        let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
        column.set_size_request(360, -1);
        column.set_halign(gtk::Align::Center);
        column.set_valign(gtk::Align::Center);
        column.append(&entry);
        column.append(&check);
        column.append(&scale);
        let list = gtk::ListBox::new();
        list.update_property(&[gtk::accessible::Property::Label("Fruit")]);
        for name in ["Apple", "Banana", "Cherry"] {
            list.append(&gtk::Label::new(Some(name)));
        }
        column.append(&list);
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Text check · GTK")
            .default_width(480)
            .default_height(360)
            .child(&column)
            .build();
        window.present();
        entry.grab_focus();
    });
    app.run_with_args::<&str>(&[])
}
