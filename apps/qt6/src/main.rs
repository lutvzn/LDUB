//! LDUB in Qt 6: Quick Controls in QML, Rust state and actions through CXX-Qt.

mod bridge;
mod ffi;
mod present;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

fn main() {
    // Time-based animations, as the other apps have: the threaded render loop's default advances
    // them a fixed step per frame, which falls behind the shared script under load.
    // SAFETY: no other thread exists yet.
    unsafe { std::env::set_var("QSG_USE_SIMPLE_ANIMATION_DRIVER", "1") };
    ffi::ffi::ldub_set_app_id();
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/dev/ldub/qml/Main.qml"));
    }
    let attached = engine.as_mut().is_some_and(ffi::ffi::ldub_attach);
    if !attached {
        eprintln!("ldub-qt6: no Wayland QQuickWindow; presentation feedback unavailable");
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
