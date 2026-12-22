// SPDX-License-Identifier: GPL-3.0-only
// The Redraws row's Qt part (01 S226; see include/gremlin_ui_frame_counter.h): built with
// `qt_base`; the program turns it on and off from `app/src/frames_wiring.rs` as the row changes.
#include "gremlin_ui_frame_counter.h"
#include "gremlin_ui/src/frame_counter.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QHash>
#include <QtCore/QList>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickWindow>

#include <atomic>
#include <chrono>
#include <memory>
#include <utility>

namespace {

int64_t now_ns()
{
    return std::chrono::duration_cast<std::chrono::nanoseconds>(
               std::chrono::steady_clock::now().time_since_epoch())
        .count();
}

// The main window: the first root object of its QML engine (graphics_options.cpp's rule).
bool is_main_window(QQuickWindow* window)
{
    auto* engine = qobject_cast<QQmlApplicationEngine*>(qmlEngine(window));
    if (engine == nullptr) {
        return false;
    }
    const QList<QObject*> roots = engine->rootObjects();
    return !roots.isEmpty() && roots.first() == window;
}

QString window_name(QQuickWindow* window)
{
    if (is_main_window(window)) {
        return QStringLiteral("Main window");
    }
    if (!window->title().isEmpty()) {
        return window->title();
    }
    if (!window->objectName().isEmpty()) {
        return window->objectName();
    }
    return QString::fromLatin1(window->metaObject()->className());
}

bool is_input(QEvent::Type type)
{
    switch (type) {
    case QEvent::MouseButtonPress:
    case QEvent::MouseButtonRelease:
    case QEvent::MouseButtonDblClick:
    case QEvent::MouseMove:
    case QEvent::Wheel:
    case QEvent::KeyPress:
    case QEvent::KeyRelease:
    case QEvent::TouchBegin:
    case QEvent::TouchUpdate:
    case QEvent::TouchEnd:
    case QEvent::TabletPress:
    case QEvent::TabletMove:
    case QEvent::TabletRelease:
    case QEvent::Enter:
    case QEvent::Leave:
        return true;
    default:
        return false;
    }
}

// One followed window's connections. Its frame's start is kept in a shared atomic, written on
// whichever thread synchronizes (Qt's render thread with the threaded render loop).
struct Followed {
    QMetaObject::Connection sync;
    QMetaObject::Connection swapped;
    QMetaObject::Connection gone;
};

// Follows the windows while on; the application owns it, and it lives as long as the
// application (a render thread may still be swapping when the row goes off).
class FrameFollower : public QObject {
public:
    explicit FrameFollower(QObject* app) : QObject(app) {}

    ~FrameFollower() override { drop_all(); }

    bool following() const { return m_on; }

    void start(QCoreApplication* app)
    {
        m_on = true;
        app->installEventFilter(this);
        if (qobject_cast<QGuiApplication*>(app) == nullptr) {
            return;
        }
        for (QWindow* top : QGuiApplication::topLevelWindows()) {
            if (auto* quick = qobject_cast<QQuickWindow*>(top)) {
                follow(quick);
            }
        }
    }

    void stop(QCoreApplication* app)
    {
        m_on = false;
        app->removeEventFilter(this);
        drop_all();
    }

    // The event always goes on.
    bool eventFilter(QObject* obj, QEvent* event) override
    {
        const QEvent::Type type = event->type();
        if (type == QEvent::Show) {
            if (auto* quick = qobject_cast<QQuickWindow*>(obj)) {
                follow(quick);
            }
        } else if (is_input(type)) {
            if (auto* quick = qobject_cast<QQuickWindow*>(obj)) {
                gremlin_ui_frames_input(window_name(quick));
            }
        }
        return false;
    }

private:
    void follow(QQuickWindow* window)
    {
        if (!m_on || m_followed.contains(window)) {
            return;
        }
        auto started = std::make_shared<std::atomic<int64_t>>(0);
        Followed f;
        f.sync = QObject::connect(
            window, &QQuickWindow::beforeSynchronizing, window,
            [started]() { started->store(now_ns(), std::memory_order_relaxed); },
            Qt::DirectConnection);
        f.swapped = QObject::connect(
            window, &QQuickWindow::frameSwapped, this,
            [this, window, started]() {
                const int64_t begun = started->load(std::memory_order_relaxed);
                const double ms = begun > 0 ? double(now_ns() - begun) / 1.0e6 : 0.0;
                if (QThread::currentThread() == thread()) {
                    report(window, ms);
                } else {
                    QMetaObject::invokeMethod(
                        this, [this, window, ms]() { report(window, ms); },
                        Qt::QueuedConnection);
                }
            },
            Qt::DirectConnection);
        f.gone = QObject::connect(window, &QObject::destroyed, this,
                                  [this, window]() { m_followed.remove(window); });
        m_followed.insert(window, f);
    }

    // Window thread: the window is still followed (not destroyed, the row still on).
    void report(QQuickWindow* window, double ms)
    {
        if (!m_on || !m_followed.contains(window)) {
            return;
        }
        gremlin_ui_frames_frame(window_name(window), ms);
    }

    void drop_all()
    {
        for (const Followed& f : std::as_const(m_followed)) {
            QObject::disconnect(f.sync);
            QObject::disconnect(f.swapped);
            QObject::disconnect(f.gone);
        }
        m_followed.clear();
    }

    bool m_on = false;
    QHash<QQuickWindow*, Followed> m_followed;
};

} // namespace

bool gremlin_ui_frames_follow(bool on)
{
    static QPointer<FrameFollower> follower;
    auto* app = QCoreApplication::instance();
    if (app == nullptr) {
        return false;
    }
    if (on) {
        if (follower.isNull()) {
            follower = new FrameFollower(app);
        }
        if (!follower->following()) {
            follower->start(app);
        }
        return true;
    }
    if (!follower.isNull() && follower->following()) {
        follower->stop(app);
    }
    return false;
}
