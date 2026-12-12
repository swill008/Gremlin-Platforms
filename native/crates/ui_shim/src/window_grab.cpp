// SPDX-License-Identifier: GPL-3.0-only
// The eyedropper's window grab: gremlin/ui/hardware_profile.py `color_at` and
// gremlin/ui/debug_mode.py `hidden_frames`. The window must be a QQuickWindow made on the
// calling (GUI) thread; the caller keeps it alive for the call.
#include "gremlin_pictures_shim.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QObject>
#include <QtGui/QGuiApplication>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>

namespace gremlin_pictures {

namespace {

// debug_mode.FRAME_NAME: the red frame every program window carries in debug mode.
const char kFrameName[] = "gremlinDebugFrame";

QQuickItem* frame_of(QQuickWindow* window)
{
    QQuickItem* root = window->contentItem();
    return root != nullptr ? root->findChild<QQuickItem*>(QString::fromLatin1(kFrameName)) : nullptr;
}

}  // namespace

rust::String color_at_window(std::size_t window, double x, double y)
{
    auto* quick = qobject_cast<QQuickWindow*>(reinterpret_cast<QObject*>(window));
    if (quick == nullptr)
        return rust::String();
    // The red debug frame is not part of what the user picks from (hidden_frames).
    QQuickItem* frame = frame_of(quick);
    const double before = frame != nullptr ? frame->opacity() : 1.0;
    if (frame != nullptr)
        frame->setOpacity(0.0);
    const QImage image = quick->grabWindow();
    if (frame != nullptr)
        frame->setOpacity(before);
    return color_at_image(image, x, y);
}

// Test seam: the off-screen application, made once (and kept for the process). The platform
// is set here, through Qt's own environment access: Rust's `set_var` does not reach the C
// runtime Qt reads on Windows. Returns the platform the application runs on, which a test
// checks before it touches anything.
rust::String test_app_start()
{
    static int argc = 1;
    static char arg0[] = "gremlin_pictures_test";
    static char* argv[] = {arg0, nullptr};
    if (QCoreApplication::instance() == nullptr) {
        qputenv("QT_QPA_PLATFORM", "offscreen");
        new QGuiApplication(argc, argv);
    }
    return rust::String(QGuiApplication::platformName().toStdString());
}

// Test seam: a QQuickWindow of one colour on the software scene graph, with the debug frame
// item when asked. Nothing is shown on a screen (the tests run on the offscreen platform).
std::size_t test_window_new(std::int32_t width, std::int32_t height, std::uint32_t colour,
                            bool with_frame)
{
    // Never a window on a real screen: refused unless the platform is off-screen.
    if (!test_seam_allowed(rust::Str(QGuiApplication::platformName().toStdString())))
        return 0;
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
    auto* window = new QQuickWindow;
    window->resize(width, height);
    window->setColor(QColor::fromRgba(colour));
    if (with_frame) {
        auto* frame = new QQuickItem(window->contentItem());
        frame->setObjectName(QString::fromLatin1(kFrameName));
        frame->setOpacity(0.7);
    }
    window->show();
    QCoreApplication::processEvents();
    return reinterpret_cast<std::size_t>(window);
}

double test_window_frame_opacity(std::size_t window)
{
    auto* quick = qobject_cast<QQuickWindow*>(reinterpret_cast<QObject*>(window));
    QQuickItem* frame = quick != nullptr ? frame_of(quick) : nullptr;
    return frame != nullptr ? frame->opacity() : -1.0;
}

void test_window_free(std::size_t window)
{
    delete qobject_cast<QQuickWindow*>(reinterpret_cast<QObject*>(window));
}

}  // namespace gremlin_pictures
