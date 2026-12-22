// SPDX-License-Identifier: GPL-3.0-only
// MH-WIN: the unused-QML-memory release and the window trace's Qt parts (see
// include/gremlin_ui_window_trace.h); the Rust side is src/window_trace_model.rs.
#include "gremlin_ui_window_trace.h"
#include "gremlin_ui/src/window_trace_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtGui/QGuiApplication>
#include <QtGui/QScreen>
#include <QtGui/QWindow>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlProperty>
#include <QtQuick/QQuickWindow>

#ifdef Q_OS_WIN
#include <windows.h>
#endif

namespace {

QObject* as_object(uint64_t address)
{
    return reinterpret_cast<QObject*>(static_cast<uintptr_t>(address));
}

uint64_t address_of(const QObject* obj)
{
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(obj));
}

} // namespace

// ---- Unused QML memory ------------------------------------------------------------------

namespace {
const char* const kReleaseName = "gremlinMemoryRelease";
const char* const kReleaseTimer = "gremlinMemoryReleaseTimer";

QTimer* release_timer(const MemoryRelease& release)
{
    const auto* self = static_cast<const QObject*>(&release);
    return self->findChild<QTimer*>(QString::fromLatin1(kReleaseTimer),
                                    Qt::FindDirectChildrenOnly);
}
} // namespace

uint64_t gremlin_ui_mr_expose(uint64_t engine, int32_t delay_ms)
{
    // Python: of(engine) or MemoryRelease(engine).
    if (const uint64_t found = gremlin_ui_mr_of(engine)) {
        return found;
    }
    auto* self = new MemoryRelease();
    self->setParent(as_object(engine));
    self->setObjectName(QString::fromLatin1(kReleaseName));
    auto* timer = new QTimer(self);
    timer->setObjectName(QString::fromLatin1(kReleaseTimer));
    timer->setSingleShot(true);
    timer->setInterval(delay_ms);
    QObject::connect(timer, &QTimer::timeout, self,
                     [self]() { QMetaObject::invokeMethod(self, "_run", Qt::DirectConnection); });
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(static_cast<QObject*>(self)));
}

uint64_t gremlin_ui_mr_engine(const MemoryRelease& release)
{
    QObject* parent = static_cast<const QObject*>(&release)->parent();
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(parent));
}

void gremlin_ui_mr_start(const MemoryRelease& release)
{
    if (auto* timer = release_timer(release)) {
        timer->start();
    }
}

void gremlin_ui_mr_stop(const MemoryRelease& release)
{
    if (auto* timer = release_timer(release)) {
        timer->stop();
    }
}

bool gremlin_ui_mr_pending(const MemoryRelease& release)
{
    auto* timer = release_timer(release);
    return timer != nullptr && timer->isActive();
}

uint64_t gremlin_ui_mr_of(uint64_t engine)
{
    QObject* owner = as_object(engine);
    if (owner == nullptr) {
        return 0;
    }
    // Python: engine.findChild(QObject, name) (recursive), a MemoryRelease only.
    for (auto* found : owner->findChildren<QObject*>(QString::fromLatin1(kReleaseName))) {
        if (qobject_cast<MemoryRelease*>(found) != nullptr) {
            return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(found));
        }
        break;
    }
    return 0;
}

bool gremlin_ui_mr_release(uint64_t engine)
{
    auto* qml = qobject_cast<QQmlEngine*>(as_object(engine));
    if (qml == nullptr || QCoreApplication::closingDown()) {
        return false;
    }
    if (const uint64_t waiting = gremlin_ui_mr_of(engine)) {
        gremlin_ui_mr_stop(*reinterpret_cast<MemoryRelease*>(static_cast<uintptr_t>(waiting)));
    }
    qml->collectGarbage();
    gremlin_ui_mr_py_collect();
    qml->trimComponentCache();
    // The Memory row's "memory release" line (the window-closed lines follow it).
    gremlin_ui_mem_event(QStringLiteral("release"), QString());
    return true;
}

// ---- Window tracing ---------------------------------------------------------------------

namespace {
QPointer<QObject> g_trace;
QPointer<QWindow> g_trace_window;
bool g_trace_attached = false;
QPointer<QQmlEngine> g_trace_engine;
const char* const kSettleTimer = "gremlinTraceSettle";
const char* const kActiveTimer = "gremlinTraceActive";
constexpr int kSettleMs = 500;

QTimer* trace_timer(int which)
{
    if (g_trace.isNull()) {
        return nullptr;
    }
    return g_trace->findChild<QTimer*>(
        QString::fromLatin1(which == 0 ? kSettleTimer : kActiveTimer),
        Qt::FindDirectChildrenOnly);
}

QString screen_name(QScreen* screen)
{
    return screen != nullptr ? screen->name() : QString();
}

void call(const char* slot)
{
    if (!g_trace.isNull()) {
        QMetaObject::invokeMethod(g_trace.data(), slot, Qt::DirectConnection);
    }
}
} // namespace

uint64_t gremlin_ui_wt_bridge()
{
    if (g_trace.isNull()) {
        auto* made = new WindowTrace();
        g_trace = made;
        auto* settle = new QTimer(made);
        settle->setObjectName(QString::fromLatin1(kSettleTimer));
        settle->setSingleShot(true);
        settle->setInterval(kSettleMs);
        QObject::connect(settle, &QTimer::timeout, made, []() { call("_moved"); });
        auto* active = new QTimer(made);
        active->setObjectName(QString::fromLatin1(kActiveTimer));
        active->setSingleShot(true);
        QObject::connect(active, &QTimer::timeout, made, []() { call("_activeLine"); });
    }
    return address_of(g_trace.data());
}

void gremlin_ui_wt_attach(uint64_t window, uint64_t engine)
{
    auto* win = qobject_cast<QWindow*>(as_object(window));
    QObject* bridge = as_object(gremlin_ui_wt_bridge());
    if (win == nullptr) {
        return;
    }
    g_trace_window = win;
    g_trace_attached = true;
    g_trace_engine = qobject_cast<QQmlEngine*>(as_object(engine));
    QMetaObject::invokeMethod(bridge, "_attached", Qt::DirectConnection,
                              Q_ARG(QString, screen_name(win->screen())),
                              Q_ARG(bool, win->screen() != nullptr),
                              Q_ARG(int, static_cast<int>(win->windowStates().toInt())));
    QObject::connect(win, &QWindow::visibilityChanged, bridge,
                     [bridge](QWindow::Visibility v) {
                         QMetaObject::invokeMethod(bridge, "_visibility", Qt::DirectConnection,
                                                   Q_ARG(int, static_cast<int>(v)));
                     });
    QObject::connect(win, &QWindow::windowStateChanged, bridge,
                     [bridge](Qt::WindowState s) {
                         QMetaObject::invokeMethod(bridge, "_windowState",
                                                   Qt::DirectConnection,
                                                   Q_ARG(int, static_cast<int>(s)));
                     });
    auto settle = [](int) { gremlin_ui_wt_timer_start(0, -1); };
    QObject::connect(win, &QWindow::xChanged, bridge, settle);
    QObject::connect(win, &QWindow::yChanged, bridge, settle);
    QObject::connect(win, &QWindow::widthChanged, bridge, settle);
    QObject::connect(win, &QWindow::heightChanged, bridge, settle);
    QObject::connect(win, &QWindow::screenChanged, bridge, [bridge](QScreen* screen) {
        QMetaObject::invokeMethod(bridge, "_screenChanged", Qt::DirectConnection,
                                  Q_ARG(QString, screen_name(screen)),
                                  Q_ARG(bool, screen != nullptr));
    });
    QObject::connect(win, &QWindow::activeChanged, bridge, []() { call("_activeChanged"); });
    if (auto* app = qobject_cast<QGuiApplication*>(QCoreApplication::instance())) {
        QObject::connect(app, &QGuiApplication::screenAdded, bridge, [bridge](QScreen* s) {
            const QRect g = s->geometry();
            QMetaObject::invokeMethod(bridge, "_screenAdded", Qt::DirectConnection,
                                      Q_ARG(QString, s->name()), Q_ARG(int, g.width()),
                                      Q_ARG(int, g.height()), Q_ARG(int, g.x()),
                                      Q_ARG(int, g.y()));
        });
        QObject::connect(app, &QGuiApplication::screenRemoved, bridge, [bridge](QScreen* s) {
            QMetaObject::invokeMethod(bridge, "_screenRemoved", Qt::DirectConnection,
                                      Q_ARG(QString, s->name()));
        });
        QObject::connect(app, &QGuiApplication::primaryScreenChanged, bridge,
                         [bridge](QScreen* s) {
                             QMetaObject::invokeMethod(bridge, "_primaryChanged",
                                                       Qt::DirectConnection,
                                                       Q_ARG(QString, screen_name(s)),
                                                       Q_ARG(bool, s != nullptr));
                         });
    }
    QQmlProperty prop(win, QStringLiteral("trayed"));
    if (prop.isValid() && prop.hasNotifySignal()) {
        prop.connectNotifySignal(bridge,
                                 bridge->metaObject()->indexOfMethod("_trayedChanged()"));
    }
    QMetaObject::invokeMethod(bridge, "_rememberAll", Qt::DirectConnection);
}

QString gremlin_ui_wt_read()
{
    QWindow* win = g_trace_window.data();
    if (win == nullptr) {
        // Attached, then destroyed: Python still held the dead wrapper.
        return g_trace_attached ? QStringLiteral("\"gone\"") : QStringLiteral("null");
    }
    QJsonObject o;
    o.insert(QStringLiteral("visible"), win->isVisible());
    o.insert(QStringLiteral("visibility"), static_cast<int>(win->visibility()));
    o.insert(QStringLiteral("state"), static_cast<int>(win->windowStates().toInt()));
    o.insert(QStringLiteral("x"), win->x());
    o.insert(QStringLiteral("y"), win->y());
    o.insert(QStringLiteral("w"), win->width());
    o.insert(QStringLiteral("h"), win->height());
    if (QScreen* s = win->screen()) {
        o.insert(QStringLiteral("screen"),
                 QJsonArray{s->name(), s->devicePixelRatio()});
    } else {
        o.insert(QStringLiteral("screen"), QJsonValue());
    }
    o.insert(QStringLiteral("active"), win->isActive());
    // Python: QQmlProperty.read(window, "trayed"); None when it has none, else bool().
    const QVariant trayed = QQmlProperty::read(win, QStringLiteral("trayed"));
    o.insert(QStringLiteral("trayed"),
             trayed.isValid() ? QJsonValue(trayed.toBool()) : QJsonValue());
    return QString::fromUtf8(QJsonDocument(o).toJson(QJsonDocument::Compact));
}

QString gremlin_ui_wt_ui_state()
{
    QQmlEngine* engine = g_trace_engine.data();
    if (engine == nullptr) {
        return QStringLiteral("null");
    }
    const QVariant ui = engine->rootContext()->contextProperty(QStringLiteral("uiState"));
    QObject* obj = ui.value<QObject*>();
    if (obj == nullptr) {
        return QStringLiteral("null");
    }
    // Python: str(ui.property(name)); a missing property reads None.
    auto text = [obj](const char* name) {
        const QVariant v = obj->property(name);
        return v.isValid() ? v.toString() : QStringLiteral("None");
    };
    const QJsonArray pair{text("currentRoom"), text("currentTab")};
    return QString::fromUtf8(QJsonDocument(pair).toJson(QJsonDocument::Compact));
}

void gremlin_ui_wt_timer_start(int32_t which, int32_t ms)
{
    if (QTimer* timer = trace_timer(which)) {
        if (ms < 0) {
            timer->start();
        } else {
            timer->start(ms);
        }
    }
}

bool gremlin_ui_wt_timer_active(int32_t which)
{
    QTimer* timer = trace_timer(which);
    return timer != nullptr && timer->isActive();
}

// ---- Memory while hidden to the tray ----------------------------------------------------

namespace {
void tray_note(const char* text)
{
    gremlin_ui_wp_note(QString::fromLatin1(text));
}
} // namespace

bool gremlin_ui_tray_enter(uint64_t window, uint64_t engine, int32_t delay_ms,
                           const QString& window_type, const QString& engine_type)
{
    QObject* win = as_object(window);
    if (win == nullptr || !QMetaObject::invokeMethod(win, "enterTray")) {
        return false;
    }
    // Let the pages finish unloading before the clean-up. Python's timer had no context
    // object: it fires whatever became of the window or engine, and a gone one was reported
    // to the host (`gremlin_ui_wp_deleted`: Python's RuntimeError into sys.excepthook; the
    // Rust program's error log line).
    QPointer<QObject> guard_win(win);
    QPointer<QObject> eng(as_object(engine));
    const bool had_engine = engine != 0;
    QTimer::singleShot(delay_ms, QCoreApplication::instance(),
                       [guard_win, eng, had_engine, window_type, engine_type]() {
                           auto* w = qobject_cast<QWindow*>(guard_win.data());
                           if (w == nullptr) {
                               gremlin_ui_wp_deleted(window_type);
                               return;
                           }
                           if (w->isVisible() || QCoreApplication::closingDown()) {
                               tray_note("tray: release skipped");
                               return;
                           }
                           if (had_engine && eng.isNull()) {
                               gremlin_ui_wp_deleted(engine_type);
                               return;
                           }
                           gremlin_ui_tray_release(address_of(w), address_of(eng.data()));
                       });
    return true;
}

bool gremlin_ui_tray_leave(uint64_t window)
{
    QObject* win = as_object(window);
    return win != nullptr && QMetaObject::invokeMethod(win, "leaveTray");
}

void gremlin_ui_tray_release(uint64_t window, uint64_t engine)
{
    auto* win = qobject_cast<QWindow*>(as_object(window));
    if (win == nullptr) {
        return;
    }
    if (win->isVisible() || QCoreApplication::closingDown()) {
        tray_note("tray: release skipped");
        return;
    }
    gremlin_ui_mr_release(engine);
    if (auto* quick = qobject_cast<QQuickWindow*>(win)) {
        quick->releaseResources();
    }
    gremlin_ui_trim_working_set();
    tray_note("tray: release done");
    gremlin_ui_mem_event(QStringLiteral("tray-in"), QString());
}

void gremlin_ui_trim_working_set()
{
#ifdef Q_OS_WIN
    // Python: SetProcessWorkingSetSize(GetCurrentProcess(), -1, -1); its result unused.
    SetProcessWorkingSetSize(GetCurrentProcess(), static_cast<SIZE_T>(-1),
                             static_cast<SIZE_T>(-1));
#endif
}

void gremlin_ui_release_hidden_graphics(uint64_t window)
{
    if (auto* quick = qobject_cast<QQuickWindow*>(as_object(window))) {
        quick->setPersistentSceneGraph(false);
        quick->setPersistentGraphics(false);
    }
}
