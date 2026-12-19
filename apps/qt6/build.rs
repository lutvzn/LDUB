use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn qmake(var: &str) -> String {
    let qmake = std::env::var("QMAKE").unwrap_or_else(|_| "qmake6".into());
    let out = std::process::Command::new(qmake).args(["-query", var]).output().expect("qmake");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn main() {
    let (headers, version) = (qmake("QT_INSTALL_HEADERS"), qmake("QT_VERSION"));
    CxxQtBuilder::new_qml_module(QmlModule::new("dev.ldub").qml_files([
        "qml/Main.qml",
        "qml/Schedule.qml",
        "qml/ControlsPage.qml",
        "qml/DashboardPage.qml",
        "qml/CellsGrid.qml",
        "qml/ProgressPage.qml",
        "qml/MotionPage.qml",
        "qml/ScrollingPage.qml",
    ]))
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .files(["src/bridge.rs", "src/ffi.rs"])
    .cpp_file("src/window.cpp")
    // Private QPA header (qplatformnativeinterface.h) for the window's wl_surface.
    .include_dir(format!("{headers}/QtGui/{version}"))
    .include_dir(format!("{headers}/QtGui/{version}/QtGui"))
    .build();
    println!("cargo:rerun-if-changed=src/window.cpp");
    println!("cargo:rerun-if-changed=src/window.h");
}
