//! Plain CXX bridge to the window hooks in `window.cpp`.

#[cxx::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;
        include!("ldub-qt6/src/window.h");
        fn ldub_set_app_id();
        fn ldub_attach(engine: Pin<&mut QQmlApplicationEngine>) -> bool;
        fn ldub_qt_version() -> String;
    }

    extern "Rust" {
        fn ldub_present_frame(display: usize, surface: usize);
    }
}

fn ldub_present_frame(display: usize, surface: usize) {
    crate::present::frame(display, surface);
}
