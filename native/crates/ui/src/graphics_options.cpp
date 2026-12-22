// SPDX-License-Identifier: GPL-3.0-only
// Graphics options at start (01 S221-S223; see include/gremlin_ui_graphics_options.h): built with
// `qt_base`; the Rust program calls both functions from `app/src/graphics_start.rs`.
#include "gremlin_ui_graphics_options.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QList>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickGraphicsDevice>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>

#ifdef Q_OS_WIN
#include <unknwn.h>
#endif

namespace {

// The main window: the first root object of its QML engine (the rule window_tools.cpp's window
// list uses). Asked when a window hides, long after the main window's load has finished.
bool is_main_window(QQuickWindow* window)
{
    auto* engine = qobject_cast<QQmlApplicationEngine*>(qmlEngine(window));
    if (engine == nullptr) {
        return false;
    }
    const QList<QObject*> roots = engine->rootObjects();
    return !roots.isEmpty() && roots.first() == window;
}

// A menu or a tip shown as its own window is not a tool window.
bool is_popup(const QWindow* window)
{
    const Qt::WindowType type = window->type();
    return type == Qt::Popup || type == Qt::ToolTip;
}

// Follows every window's show and hide for the two start switches; the application owns it.
class GraphicsFollower : public QObject {
public:
    GraphicsFollower(QObject* app, bool release_hidden, bool shared_device)
        : QObject(app), m_release(release_hidden), m_shared(shared_device)
    {
    }

    ~GraphicsFollower() override
    {
#ifdef Q_OS_WIN
        if (m_device != nullptr) {
            static_cast<IUnknown*>(m_context)->Release();
            static_cast<IUnknown*>(m_device)->Release();
        }
#endif
    }

    // The event always goes on: the window's own show or hide runs after this.
    bool eventFilter(QObject* obj, QEvent* event) override
    {
        const QEvent::Type type = event->type();
        if (type != QEvent::Show && type != QEvent::Hide) {
            return false;
        }
        auto* window = qobject_cast<QQuickWindow*>(obj);
        if (window == nullptr) {
            return false;
        }
        if (type == QEvent::Show) {
            if (m_shared) {
                share_device(window);
            }
        } else if (m_release) {
            release_when_hidden(window);
        }
        return false;
    }

private:
    // 01 S221. The two settings are read when the window's hide releases its scene graph, so
    // they are set here, before the window's own hide runs; the main window is left alone (the
    // tray releases it, 01 S87). releaseResources() runs once the hide is done, for the render
    // loops whose hide keeps the device.
    void release_when_hidden(QQuickWindow* window)
    {
        if (is_popup(window) || is_main_window(window)) {
            return;
        }
        window->setPersistentSceneGraph(false);
        window->setPersistentGraphics(false);
        QPointer<QQuickWindow> guard(window);
        QMetaObject::invokeMethod(
            this,
            [guard]() {
                if (!guard.isNull() && !guard->isVisible()) {
                    guard->releaseResources();
                }
            },
            Qt::QueuedConnection);
    }

    // 01 S222. The Show event comes before the window is exposed, so its scene graph has not
    // started: a window that has no device yet gets the shared one.
    void share_device(QQuickWindow* window)
    {
#ifdef Q_OS_WIN
        if (window->rhi() != nullptr || !window->graphicsDevice().isNull()) {
            return;
        }
        if (m_device == nullptr) {
            take_device(window);
        }
        if (m_device != nullptr) {
            window->setGraphicsDevice(
                QQuickGraphicsDevice::fromDeviceAndContext(m_device, m_context));
        }
#else
        Q_UNUSED(window);
#endif
    }

#ifdef Q_OS_WIN
    // The device of the first other window that draws with Direct3D 11; one reference each to
    // the device and its context is kept, so they outlive that window.
    void take_device(QQuickWindow* asking)
    {
        for (QWindow* top : QGuiApplication::topLevelWindows()) {
            auto* quick = qobject_cast<QQuickWindow*>(top);
            if (quick == nullptr || quick == asking || quick->rhi() == nullptr) {
                continue;
            }
            QSGRendererInterface* renderer = quick->rendererInterface();
            if (renderer == nullptr
                || renderer->graphicsApi() != QSGRendererInterface::Direct3D11) {
                continue;
            }
            void* device = renderer->getResource(quick, QSGRendererInterface::DeviceResource);
            void* context =
                renderer->getResource(quick, QSGRendererInterface::DeviceContextResource);
            if (device == nullptr || context == nullptr) {
                continue;
            }
            static_cast<IUnknown*>(device)->AddRef();
            static_cast<IUnknown*>(context)->AddRef();
            m_device = device;
            m_context = context;
            return;
        }
    }

    void* m_device = nullptr;
    void* m_context = nullptr;
#endif

    bool m_release;
    bool m_shared;
};

} // namespace

void gremlin_ui_gfx_use_software()
{
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
}

void gremlin_ui_gfx_follow_windows(bool release_hidden, bool shared_device)
{
    static QPointer<QObject> installed;
    QObject* app = QCoreApplication::instance();
    if ((!release_hidden && !shared_device) || app == nullptr || !installed.isNull()) {
        return;
    }
    auto* follower = new GraphicsFollower(app, release_hidden, shared_device);
    app->installEventFilter(follower);
    installed = follower;
}
