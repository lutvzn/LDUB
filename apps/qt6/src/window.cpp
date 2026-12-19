#include "ldub-qt6/src/window.h"
#include "ldub-qt6/src/ffi.cxx.h"

#include <QtGui/QGuiApplication>
#include <QtGui/qguiapplication_platform.h>
#include <QtQuick/QQuickWindow>
#include <qpa/qplatformnativeinterface.h>

#include <atomic>

void ldub_set_app_id()
{
    QGuiApplication::setDesktopFileName(QStringLiteral("dev.ldub.qt6"));
}

rust::String ldub_qt_version()
{
    return rust::String(qVersion());
}

bool ldub_attach(QQmlApplicationEngine& engine)
{
    auto* window = qobject_cast<QQuickWindow*>(engine.rootObjects().value(0));
    auto* wayland = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>();
    if (!window || !wayland)
        return false;
    // Runs on the render thread right before Qt Quick swaps the frame, so the
    // feedback request lands on the commit of that frame.
    QObject::connect(
        window, &QQuickWindow::afterRendering, window,
        [window, wayland]() {
            static std::atomic<void*> surface { nullptr };
            void* s = surface.load();
            if (!s) {
                s = QGuiApplication::platformNativeInterface()->nativeResourceForWindow("surface", window);
                surface.store(s);
            }
            ldub_present_frame(reinterpret_cast<std::size_t>(wayland->display()), reinterpret_cast<std::size_t>(s));
        },
        Qt::DirectConnection);
    return true;
}
