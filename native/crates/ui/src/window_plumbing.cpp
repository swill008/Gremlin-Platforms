// SPDX-License-Identifier: GPL-3.0-only
// H26 window plumbing: the Qt and native parts (see include/gremlin_ui_window_plumbing.h).
#include "gremlin_ui_window_plumbing.h"
#include "gremlin_ui_window_trace.h"
#include "gremlin_ui/src/window_plumbing_python.cxxqt.h"
#include "gremlin_ui/src/window_trace_model.cxxqt.h"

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

} // namespace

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

void gremlin_ui_set_context_property(uint64_t engine, const QString& name, uint64_t object)
{
    auto* qml = qobject_cast<QQmlEngine*>(as_object(engine));
    if (qml != nullptr) {
        qml->rootContext()->setContextProperty(name, as_object(object));
    }
}
