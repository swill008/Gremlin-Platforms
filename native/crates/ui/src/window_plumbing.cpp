// SPDX-License-Identifier: GPL-3.0-only
// H26 window plumbing: the Qt and native parts (see include/gremlin_ui_window_plumbing.h).
#include "gremlin_ui_window_plumbing.h"
#include "gremlin_ui/src/window_plumbing_python.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QSet>
#include <QtCore/QTimer>
#include <QtGui/QGuiApplication>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtGui/QWindow>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtGui/QScreen>
#include <QtCore/QDir>
#include <QtCore/QFileInfo>
#include <QtGui/QImage>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlProperty>

#include <map>
#include <utility>
#include <vector>

#ifdef Q_OS_WIN
#include <windows.h>
#endif

namespace {

QObject* as_object(uint64_t address)
{
    return reinterpret_cast<QObject*>(static_cast<uintptr_t>(address));
}

// ---- Title bars ---------------------------------------------------------------------------

// Watches every window's title and writes the title bar's text (window_titles.TitleBars).
class TitleBars : public QObject {
public:
    TitleBars(QObject* app, QString program, bool native)
        : QObject(app), m_program(std::move(program)), m_native(native)
    {
    }

    // Python: a Show event of a QWindow watches it; the event always goes on.
    bool eventFilter(QObject* obj, QEvent* event) override
    {
        if (event->type() == QEvent::Show) {
            if (auto* window = qobject_cast<QWindow*>(obj)) {
                watch(window);
            }
        }
        return false;
    }

    void watch(QWindow* window)
    {
        if (!m_seen.contains(window)) {
            m_seen.insert(window);
            QObject::connect(window, &QWindow::windowTitleChanged, this,
                             [this, window](const QString&) { apply(window); });
            QObject::connect(window, &QObject::destroyed, this,
                             [this, window](QObject*) { m_seen.remove(window); });
        }
        apply(window);
    }

    void apply(QWindow* window)
    {
        const QString text = gremlin_ui_wp_format_title(window->title(), m_program);
        m_last = text;
        if (!m_native) {
            return;
        }
#ifdef Q_OS_WIN
        // Python: int(window.winId()) (which makes the native window), then
        // SetWindowTextW when the handle is not 0; its result is not looked at.
        const auto hwnd = reinterpret_cast<HWND>(window->winId());
        if (hwnd != nullptr) {
            SetWindowTextW(hwnd, reinterpret_cast<LPCWSTR>(text.utf16()));
        }
#endif
    }

    QString last() const { return m_last; }

private:
    QString m_program;
    bool m_native;
    QSet<QWindow*> m_seen;
    QString m_last;
};

} // namespace

uint64_t gremlin_ui_title_bars_new(uint64_t app, const QString& program, bool native,
                                   bool watch_shown)
{
    QObject* owner = as_object(app);
    auto* bars = new TitleBars(owner, program, native);
    if (watch_shown && owner != nullptr) {
        owner->installEventFilter(bars);
    }
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(static_cast<QObject*>(bars)));
}

void gremlin_ui_title_bars_watch(uint64_t bars, uint64_t window)
{
    auto* self = dynamic_cast<TitleBars*>(as_object(bars));
    auto* win = qobject_cast<QWindow*>(as_object(window));
    if (self != nullptr && win != nullptr) {
        self->watch(win);
    }
}

QString gremlin_ui_title_bars_last(uint64_t bars)
{
    auto* self = dynamic_cast<TitleBars*>(as_object(bars));
    return self != nullptr ? self->last() : QString();
}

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
    return true;
}

// ---- Memory while hidden to the tray ----------------------------------------------------

namespace {
uint64_t address_of(const QObject* obj)
{
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(obj));
}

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
    // object: it fires whatever became of the window or engine, and a gone one raised
    // RuntimeError into sys.excepthook (release(): window.isVisible(), then
    // release_unused(): engine.findChild). The same here, with Python's text.
    QPointer<QObject> guard_win(win);
    QPointer<QObject> eng(as_object(engine));
    const bool had_engine = engine != 0;
    QTimer::singleShot(delay_ms, QCoreApplication::instance(),
                       [guard_win, eng, had_engine, window_type, engine_type]() {
                           auto* w = qobject_cast<QWindow*>(guard_win.data());
                           if (w == nullptr) {
                               gremlin_ui_wp_raise_deleted(window_type);
                               return;
                           }
                           if (w->isVisible() || QCoreApplication::closingDown()) {
                               tray_note("tray: release skipped");
                               return;
                           }
                           if (had_engine && eng.isNull()) {
                               gremlin_ui_wp_raise_deleted(engine_type);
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

// ---- The control API's window calls -----------------------------------------------------

namespace {
std::vector<QPointer<QQuickWindow>> g_cw_windows;
std::vector<QPointer<QQuickItem>> g_cw_items;
// Items a queued click waits on (window.press answers before the click runs).
std::map<int32_t, QPointer<QQuickItem>> g_cw_held;

QQuickWindow* cw_window(int32_t id)
{
    if (id < 0 || static_cast<size_t>(id) >= g_cw_windows.size()) {
        return nullptr;
    }
    return g_cw_windows[static_cast<size_t>(id)].data();
}

QQuickItem* cw_item(int32_t id)
{
    if (id < 0 || static_cast<size_t>(id) >= g_cw_items.size()) {
        return nullptr;
    }
    return g_cw_items[static_cast<size_t>(id)].data();
}

QJsonValue string_or_null(const QVariant& value)
{
    return value.metaType().id() == QMetaType::QString ? QJsonValue(value.toString())
                                                        : QJsonValue();
}

// Python's _walk: an item hidden (or of opacity 0) is left out with everything under it.
QJsonValue cw_node(QQuickItem* item)
{
    if (!item->isVisible() || item->opacity() <= 0) {
        return QJsonValue();
    }
    const int id = static_cast<int>(g_cw_items.size());
    g_cw_items.emplace_back(item);
    int classes = 0;
    const std::pair<const char*, int> kinds[] = {
        {"QQuickAbstractButton", 1}, {"QQuickMouseArea", 2}, {"QQuickTextInput", 4},
        {"QQuickTextEdit", 8},       {"QQuickText", 16},     {"QQuickSpinBox", 32},
        {"QQuickLoader", 64}};
    for (const auto& [name, bit] : kinds) {
        if (item->inherits(name)) {
            classes |= bit;
        }
    }
    QJsonArray children;
    for (QQuickItem* child : item->childItems()) {
        const QJsonValue node = cw_node(child);
        if (!node.isNull()) {
            children.append(node);
        }
    }
    QJsonObject o;
    o.insert(QStringLiteral("id"), id);
    o.insert(QStringLiteral("classes"), classes);
    o.insert(QStringLiteral("objectName"), item->objectName());
    o.insert(QStringLiteral("text"), string_or_null(item->property("text")));
    o.insert(QStringLiteral("readOnly"), item->property("readOnly").toBool());
    o.insert(QStringLiteral("checkable"), item->property("checkable").toBool());
    o.insert(QStringLiteral("checked"), item->property("checked").toBool());
    o.insert(QStringLiteral("enabled"), item->isEnabled());
    o.insert(QStringLiteral("placeholder"), string_or_null(item->property("placeholderText")));
    o.insert(QStringLiteral("children"), children);
    return o;
}

void send_key(QObject* target, QEvent::Type kind, int key, const QString& text = QString())
{
    QKeyEvent event(kind, key, Qt::NoModifier, text);
    QCoreApplication::sendEvent(target, &event);
}
} // namespace

QString gremlin_ui_cw_windows()
{
    g_cw_windows.clear();
    QJsonArray out;
    for (QWindow* w : QGuiApplication::topLevelWindows()) {
        auto* quick = qobject_cast<QQuickWindow*>(w);
        if (quick == nullptr) {
            continue;
        }
        const int id = static_cast<int>(g_cw_windows.size());
        g_cw_windows.emplace_back(quick);
        out.append(QJsonObject{{QStringLiteral("id"), id},
                               {QStringLiteral("title"), quick->title()},
                               {QStringLiteral("visible"), quick->isVisible()}});
    }
    return QString::fromUtf8(QJsonDocument(out).toJson(QJsonDocument::Compact));
}

bool gremlin_ui_cw_is_main(int32_t id)
{
    QQuickWindow* w = cw_window(id);
    if (w == nullptr) {
        return false;
    }
    auto* engine = qobject_cast<QQmlApplicationEngine*>(qmlEngine(w));
    if (engine == nullptr) {
        return false;
    }
    const QList<QObject*> roots = engine->rootObjects();
    return !roots.isEmpty() && roots.first() == w;
}

QString gremlin_ui_cw_title(int32_t id)
{
    QQuickWindow* w = cw_window(id);
    return w != nullptr ? w->title() : QString();
}

bool gremlin_ui_cw_visible(int32_t id)
{
    QQuickWindow* w = cw_window(id);
    return w != nullptr && w->isVisible();
}

bool gremlin_ui_cw_close(int32_t id)
{
    QPointer<QQuickWindow> w = cw_window(id);
    if (w.isNull()) {
        return false;
    }
    w->close();
    return !w.isNull() && w->isVisible();
}

QString gremlin_ui_cw_items(int32_t window)
{
    g_cw_items.clear();
    QQuickWindow* w = cw_window(window);
    if (w == nullptr) {
        return QStringLiteral("null");
    }
    // The content item's parent is the root item: content plus overlay.
    QQuickItem* content = w->contentItem();
    QQuickItem* root = content->parentItem() != nullptr ? content->parentItem() : content;
    const QJsonValue node = cw_node(root);
    if (node.isNull()) {
        return QStringLiteral("null");
    }
    return QString::fromUtf8(QJsonDocument(node.toObject()).toJson(QJsonDocument::Compact));
}

int32_t gremlin_ui_cw_hold(int32_t id)
{
    static int32_t next = 0;
    g_cw_held.emplace(++next, QPointer<QQuickItem>(cw_item(id)));
    return next;
}

bool gremlin_ui_cw_click(int32_t held)
{
    const auto found = g_cw_held.find(held);
    if (found == g_cw_held.end()) {
        return false;
    }
    QQuickItem* item = found->second.data();
    g_cw_held.erase(found);
    if (item == nullptr) {
        return false;
    }
    if (item->metaObject()->indexOfMethod("click()") >= 0) {
        QMetaObject::invokeMethod(item, "click");
        return true;
    }
    QQuickWindow* window = item->window();
    if (window == nullptr) {
        return true;
    }
    const QPointF centre = item->mapToScene(QPointF(item->width() / 2, item->height() / 2));
    const QPointF glob(window->mapToGlobal(centre.toPoint()));
    const std::pair<QEvent::Type, Qt::MouseButtons> steps[] = {
        {QEvent::MouseButtonPress, Qt::LeftButton}, {QEvent::MouseButtonRelease, Qt::NoButton}};
    for (const auto& [kind, buttons] : steps) {
        QMouseEvent event(kind, centre, centre, glob, Qt::LeftButton, buttons, Qt::NoModifier);
        QGuiApplication::sendEvent(window, &event);
    }
    return true;
}

QString gremlin_ui_cw_field_text(int32_t id)
{
    QQuickItem* field = cw_item(id);
    if (field == nullptr) {
        return QStringLiteral("null");
    }
    const QJsonValue v = string_or_null(field->property("text"));
    return QString::fromUtf8(QJsonDocument(QJsonArray{v}).toJson(QJsonDocument::Compact));
}

void gremlin_ui_cw_type_keys(int32_t id, const QString& text)
{
    QQuickItem* field = cw_item(id);
    if (field == nullptr) {
        return;
    }
    QMetaObject::invokeMethod(field, "selectAll");
    if (text.isEmpty()) {
        send_key(field, QEvent::KeyPress, Qt::Key_Delete);
        send_key(field, QEvent::KeyRelease, Qt::Key_Delete);
    }
    // Python: one press and release per character (code point), key 0, the character.
    for (const char32_t cp : text.toUcs4()) {
        const QString ch = QString::fromUcs4(&cp, 1);
        send_key(field, QEvent::KeyPress, 0, ch);
        send_key(field, QEvent::KeyRelease, 0, ch);
    }
}

void gremlin_ui_cw_set_text(int32_t id, const QString& text)
{
    if (QQuickItem* field = cw_item(id)) {
        field->setProperty("text", text);
    }
}

void gremlin_ui_cw_finish(int32_t id, bool in_spin_box)
{
    QQuickItem* field = cw_item(id);
    if (field == nullptr) {
        return;
    }
    if (field->metaObject()->indexOfMethod("editingFinished()") >= 0) {
        QMetaObject::invokeMethod(field, "editingFinished");
    }
    QQuickItem* box = field->parentItem();
    if (in_spin_box && box != nullptr) {
        // A spin box takes the typed number on Enter, as the user's would.
        send_key(box, QEvent::KeyPress, Qt::Key_Return);
        send_key(box, QEvent::KeyRelease, Qt::Key_Return);
    }
}

QString gremlin_ui_cw_folder(const QString& path)
{
    const QDir folder = QFileInfo(path).absoluteDir();
    return (folder.exists() ? QStringLiteral("1") : QStringLiteral("0")) + folder.absolutePath();
}

QString gremlin_ui_cw_grab(int32_t window, const QString& path)
{
    QQuickWindow* w = cw_window(window);
    if (w == nullptr) {
        return QStringLiteral("null");
    }
    const QImage image = w->grabWindow();
    if (image.isNull()) {
        return QStringLiteral("null");
    }
    if (!image.save(path)) {
        return QStringLiteral("nosave");
    }
    return QStringLiteral("%1x%2").arg(image.width()).arg(image.height());
}

// ---- Leaving a text box -----------------------------------------------------------------

namespace {
const char* const kOptOut = "leaveTextOnEscape";

// The writable text box being typed in, if any.
QQuickItem* lt_editor(QQuickWindow* window)
{
    QQuickItem* item = window->activeFocusItem();
    if (item == nullptr
        || !(item->inherits("QQuickTextInput") || item->inherits("QQuickTextEdit"))) {
        return nullptr;
    }
    if (item->property("readOnly").toBool() || !item->isEnabled() || !item->isVisible()) {
        return nullptr;
    }
    return item;
}

bool lt_is_within(QQuickItem* item, const QQuickItem* ancestor)
{
    while (item != nullptr) {
        if (item == ancestor) {
            return true;
        }
        item = item->parentItem();
    }
    return false;
}

// What counts as inside the box: the box, with its own scroll area (scroll bars) or its
// spin box / combo box.
QQuickItem* lt_area(QQuickItem* editor)
{
    QQuickItem* parent = editor->parentItem();
    if (parent != nullptr
        && (parent->inherits("QQuickSpinBox") || parent->inherits("QQuickComboBox"))) {
        return parent;
    }
    // A TextArea alone in a Flickable or ScrollView: that is its scrolling.
    if (parent != nullptr && editor->inherits("QQuickTextArea")) {
        QQuickItem* flickable = parent->parentItem();
        if (flickable != nullptr && flickable->inherits("QQuickFlickable")
            && parent->childItems().size() == 1) {
            QQuickItem* view = flickable->parentItem();
            if (view != nullptr && view->inherits("QQuickScrollView")) {
                return view;
            }
            return flickable;
        }
    }
    return editor;
}

bool lt_contains(QQuickItem* item, const QPointF& scene_pos)
{
    return item->contains(item->mapFromScene(scene_pos));
}

// True when the press lands on an open popup or menu the box isn't in.
bool lt_on_popup(QQuickWindow* window, QQuickItem* editor, const QPointF& scene_pos)
{
    QQuickItem* root = window->contentItem();
    if (root == nullptr) {
        return false;
    }
    for (QQuickItem* overlay : root->childItems()) {
        if (!overlay->inherits("QQuickOverlay") || !overlay->isVisible()) {
            continue;
        }
        for (QQuickItem* popup : overlay->childItems()) {
            if (popup->inherits("QQuickPopupItem") && popup->isVisible()
                && !lt_is_within(editor, popup) && lt_contains(popup, scene_pos)) {
                return true;
            }
        }
    }
    return false;
}

// Python: `obj.property(name) is False`: only a bool false opts out (not a missing
// property, not 0).
bool lt_is_false(const QObject* obj)
{
    const QVariant value = obj->property(kOptOut);
    return value.isValid() && value.metaType().id() == QMetaType::Bool && !value.toBool();
}

bool lt_escape_opted_out(QQuickWindow* window, QQuickItem* editor)
{
    if (lt_is_false(window)) {
        return true;
    }
    for (QQuickItem* item = editor; item != nullptr; item = item->parentItem()) {
        if (lt_is_false(item)) {
            return true;
        }
    }
    return false;
}

// Takes the focus off the box; it saves as on any loss of focus.
void lt_leave(QQuickWindow* window, QQuickItem* editor)
{
    editor->setFocus(false);
    if (editor->hasActiveFocus()) {
        if (QQuickItem* root = window->contentItem()) {
            root->forceActiveFocus(Qt::OtherFocusReason);
        }
    }
}

bool lt_is_plain_escape(const QKeyEvent* event)
{
    const Qt::KeyboardModifiers modifiers = event->modifiers() & ~Qt::KeypadModifier;
    return event->key() == Qt::Key_Escape && modifiers == Qt::NoModifier;
}

// Application-wide event filter (leave_text.LeaveTextFilter).
class LeaveTextFilter : public QObject {
public:
    explicit LeaveTextFilter(QObject* app) : QObject(app) {}

    bool eventFilter(QObject* watched, QEvent* event) override
    {
        const QEvent::Type kind = event->type();
        if (kind == QEvent::MouseButtonPress) {
            if (auto* window = qobject_cast<QQuickWindow*>(watched)) {
                press(window, static_cast<QMouseEvent*>(event));
            }
            return false;
        }
        if (kind == QEvent::ShortcutOverride) {
            return shortcut_override(watched, static_cast<QKeyEvent*>(event));
        }
        if (kind == QEvent::KeyPress) {
            if (auto* window = qobject_cast<QQuickWindow*>(watched)) {
                return escape(window, static_cast<QKeyEvent*>(event));
            }
        }
        return false;
    }

private:
    static void press(QQuickWindow* window, QMouseEvent* event)
    {
        QQuickItem* editor = lt_editor(window);
        if (editor == nullptr) {
            return;
        }
        const QPointF pos = event->scenePosition();
        if (lt_contains(lt_area(editor), pos) || lt_on_popup(window, editor, pos)) {
            return;
        }
        // Before the press is delivered: the box saves first, then the pressed control
        // acts. The press itself is never taken.
        lt_leave(window, editor);
    }

    // Esc in a text box is the box's key, not a window shortcut's.
    static bool shortcut_override(QObject* watched, QKeyEvent* event)
    {
        auto* item = qobject_cast<QQuickItem*>(watched);
        if (item == nullptr || !lt_is_plain_escape(event)) {
            return false;
        }
        auto* window = qobject_cast<QQuickWindow*>(QGuiApplication::focusWindow());
        if (window == nullptr) {
            return false;
        }
        if (lt_editor(window) != item) {
            return false;
        }
        if (lt_escape_opted_out(window, item)) {
            return false;
        }
        event->accept();
        return true;
    }

    static bool escape(QQuickWindow* window, QKeyEvent* event)
    {
        if (!lt_is_plain_escape(event)) {
            return false;
        }
        QQuickItem* editor = lt_editor(window);
        if (editor == nullptr || lt_escape_opted_out(window, editor)) {
            return false;
        }
        // The box gets the Esc (its own Keys.onEscapePressed, e.g. a Rename cancel) and it
        // goes no further: nothing around the box acts on it.
        QPointer<QQuickItem> guard(editor);
        QCoreApplication::sendEvent(editor, event);
        if (guard.isNull()) {
            // Python raised on the gone item here; PySide then let the event go on.
            return false;
        }
        if (editor->hasActiveFocus()) {
            lt_leave(window, editor);
        }
        return true;
    }
};
} // namespace

uint64_t gremlin_ui_leave_text_install(uint64_t app)
{
    QObject* owner = as_object(app);
    auto* filter = new LeaveTextFilter(owner);
    if (owner != nullptr) {
        owner->installEventFilter(filter);
    }
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(static_cast<QObject*>(filter)));
}

void gremlin_ui_set_context_property(uint64_t engine, const QString& name, uint64_t object)
{
    auto* qml = qobject_cast<QQmlEngine*>(as_object(engine));
    if (qml != nullptr) {
        qml->rootContext()->setContextProperty(name, as_object(object));
    }
}
