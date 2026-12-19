#pragma once
#include <QtQml/QQmlApplicationEngine>
#include "rust/cxx.h"

void ldub_set_app_id();
// Hook the loaded Qt Quick window so every rendered frame requests Wayland
// presentation feedback before the swap. Returns false off Wayland.
bool ldub_attach(QQmlApplicationEngine& engine);
rust::String ldub_qt_version();
