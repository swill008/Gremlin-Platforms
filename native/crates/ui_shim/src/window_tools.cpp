// SPDX-License-Identifier: GPL-3.0-only
// The control API's window tools, Qt half (see include/gremlin_window_tools_shim.h).
#include "gremlin_window_tools_shim.h"
#include "gremlin_debug_frame.h"
#include "gremlin_ui_shim/src/window_tools_ffi.cxx.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QDir>
#include <QtCore/QFileInfo>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QPointer>
#include <QtCore/QSemaphore>
#include <QtCore/QSet>
#include <QtCore/QThread>
#include <QtCore/QTimer>
#include <QtCore/QUrl>
#include <QtGui/QClipboard>
#include <QtGui/QColor>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtGui/QKeySequence>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtGui/QScreen>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlComponent>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlListReference>
#include <QtQml/QQmlEngine>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtWidgets/QApplication>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <map>
#include <memory>
#include <unordered_set>
#include <vector>

QT_BEGIN_NAMESPACE
// Qt Gui's in-process window-system entry points (exported; declared by QtTest's headers):
// the event is queued to the window as the platform would queue it and delivered at once on
// this thread. Nothing goes through the operating system.
Q_GUI_EXPORT void qt_handleKeyEvent(QWindow* w, QEvent::Type t, int k,
                                    Qt::KeyboardModifiers mods, const QString& text,
                                    bool autorep, ushort count);
Q_GUI_EXPORT void qt_handleMouseEvent(QWindow* window, const QPointF& local,
                                      const QPointF& global, Qt::MouseButtons state,
                                      Qt::MouseButton button, QEvent::Type type,
                                      Qt::KeyboardModifiers mods, int timestamp);
QT_END_NAMESPACE

namespace gremlin_window_tools {

namespace {

// The class bits of window_plumbing::windows::class (1-64) and tools::class (128-1024).
const std::pair<const char*, int> kClasses[] = {
    {"QQuickAbstractButton", 1}, {"QQuickMouseArea", 2},  {"QQuickTextInput", 4},
    {"QQuickTextEdit", 8},       {"QQuickText", 16},      {"QQuickSpinBox", 32},
    {"QQuickLoader", 64},        {"QQuickComboBox", 128}, {"QQuickSlider", 256},
    {"QQuickTabBar", 512},       {"QQuickPopupItem", 1024},
    {"QQuickFlickable", 2048},   {"QQuickRangeSlider", 4096}};

std::vector<QPointer<QQuickItem>> g_items;
int g_clock = 100000;  // the mouse events' clock (ms)

QString qtext(rust::Str s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

rust::String rtext(const QString& s)
{
    return rust::String(s.toStdString());
}

rust::String compact(const QJsonValue& v)
{
    if (v.isNull())
        return rust::String("null");
    const QJsonDocument doc = v.isArray() ? QJsonDocument(v.toArray()) : QJsonDocument(v.toObject());
    return rust::String(doc.toJson(QJsonDocument::Compact).toStdString());
}

QQuickWindow* window_of(std::size_t address)
{
    for (QWindow* w : QGuiApplication::topLevelWindows()) {
        if (reinterpret_cast<std::size_t>(w) == address)
            return qobject_cast<QQuickWindow*>(w);
    }
    return nullptr;
}

QQuickItem* item_of(std::int32_t id)
{
    if (id < 0 || static_cast<std::size_t>(id) >= g_items.size())
        return nullptr;
    return g_items[static_cast<std::size_t>(id)].data();
}

QJsonValue string_or_null(const QVariant& value)
{
    return value.metaType().id() == QMetaType::QString ? QJsonValue(value.toString()) : QJsonValue();
}

QString colour_name(const QVariant& value)
{
    if (value.metaType().id() != QMetaType::QColor)
        return QString();
    const QColor c = value.value<QColor>();
    if (!c.isValid())
        return QString();
    return c.alpha() == 255 ? c.name(QColor::HexRgb) : c.name(QColor::HexArgb);
}

// The item's own colour, else its background's (a Control's).
QString colour_of(const QQuickItem* item)
{
    const QString own = colour_name(item->property("color"));
    if (!own.isEmpty())
        return own;
    const auto* background = item->property("background").value<QQuickItem*>();
    return background != nullptr ? colour_name(background->property("color")) : QString();
}

// An attached object (they are the item's QObject children) of class `cls`.
QObject* attached(const QQuickItem* item, const char* cls)
{
    for (QObject* child : item->children()) {
        if (child->inherits(cls))
            return child;
    }
    return nullptr;
}

// S116: whether the item can be the selected one: it declares `selected` or `highlighted`,
// is a tab button or sits in a list view. `applies` is false for any other item.
bool selected_of(const QQuickItem* item, bool* applies)
{
    *applies = true;
    for (const char* name : {"selected", "highlighted"}) {
        const QVariant v = item->property(name);
        if (v.metaType().id() == QMetaType::Bool)
            return v.toBool();
    }
    if (item->inherits("QQuickTabButton"))
        return item->property("checked").toBool();
    if (QObject* view = attached(item, "QQuickItemViewAttached"))
        return view->property("isCurrentItem").toBool();
    *applies = false;
    return false;
}

// S127: a QML string property (actionId, noAction), "" when the item has none.
QString string_property(const QQuickItem* item, const char* name)
{
    const QVariant v = item->property(name);
    return v.metaType().id() == QMetaType::QString ? v.toString() : QString();
}

// S117: the kind of a popup: from its Qt class, else its own `popupKind` property, else "popup".
QString popup_kind_of(const QObject* popup)
{
    if (popup->inherits("QQuickMenu"))
        return QStringLiteral("menu");
    if (popup->inherits("QQuickToolTip"))
        return QStringLiteral("tooltip");
    if (popup->inherits("QQuickDialog"))
        return QStringLiteral("message");
    const QObject* owner = popup->parent();
    if (owner != nullptr && owner->inherits("QQuickComboBox"))
        return QStringLiteral("list");
    const QVariant own = popup->property("popupKind");
    if (own.metaType().id() == QMetaType::QString && !own.toString().isEmpty())
        return own.toString();
    return QStringLiteral("popup");
}

QString tooltip_of(const QQuickItem* item)
{
    QObject* tip = attached(item, "QQuickToolTipAttached");
    return tip != nullptr ? tip->property("text").toString() : QString();
}

// A range slider's two handles (its `first` and `second` nodes), null when missing.
QObject* range_node(const QQuickItem* item, const char* which)
{
    return item->property(which).value<QObject*>();
}

// The scale of a decimal box's inner spin box: the FloatSpinBox above it (its Loader's
// parent) has `decimalFactor` (10^decimals); 1 for any other spin box (13 S44).
int decimal_factor(const QQuickItem* spin)
{
    const QObject* up = spin->parent();
    for (int i = 0; i < 3 && up != nullptr; ++i, up = up->parent()) {
        const QVariant factor = up->property("decimalFactor");
        if (factor.isValid() && factor.toInt() > 1)
            return factor.toInt();
    }
    return 1;
}

QJsonValue value_of(const QQuickItem* item, int classes)
{
    if (classes & 4096) {
        const QObject* first = range_node(item, "first");
        const QObject* second = range_node(item, "second");
        if (first == nullptr || second == nullptr)
            return QJsonValue();
        return QJsonArray{first->property("value").toDouble(), second->property("value").toDouble()};
    }
    if (classes & 128)
        return item->property("currentText").toString();
    if (classes & 32) {
        const int factor = decimal_factor(item);
        const int whole = item->property("value").toInt();
        return factor > 1 ? QJsonValue(static_cast<double>(whole) / factor) : QJsonValue(whole);
    }
    if (classes & 256)
        return item->property("value").toDouble();
    if (classes & 512) {
        const auto* current = item->property("currentItem").value<QQuickItem*>();
        return current != nullptr ? current->property("text").toString() : QString();
    }
    return QJsonValue();
}

// Test mode: a running QML animation is finished before each walk (test.animations).
std::atomic<bool> g_animations_off{false};
std::atomic<bool> g_effects_asked_off{false};
void finish_animations(QQuickWindow* w);

// The shortcut a menu item shows (its action's), "" for none.
QString shortcut_of(const QQuickItem* item)
{
    const QObject* action = item->property("action").value<QObject*>();
    if (action == nullptr)
        return QString();
    const QVariant shortcut = action->property("shortcut");
    return shortcut.canConvert<QKeySequence>()
        ? shortcut.value<QKeySequence>().toString(QKeySequence::NativeText)
        : shortcut.toString();
}

// Python's _walk (window_plumbing.cpp cw_node) with the details: an item hidden (or of
// opacity 0) is left out with everything under it.
QJsonValue node(QQuickItem* item)
{
    if (!item->isVisible() || item->opacity() <= 0)
        return QJsonValue();
    const int id = static_cast<int>(g_items.size());
    g_items.emplace_back(item);
    int classes = 0;
    for (const auto& [name, bit] : kClasses) {
        if (item->inherits(name))
            classes |= bit;
    }
    QJsonArray children;
    for (QQuickItem* child : item->childItems()) {
        const QJsonValue n = node(child);
        if (!n.isNull())
            children.append(n);
    }
    const QRectF r = item->mapRectToScene(QRectF(0, 0, item->width(), item->height()));
    QJsonObject o;
    o.insert(QStringLiteral("id"), id);
    o.insert(QStringLiteral("ptr"), QString::number(reinterpret_cast<quintptr>(item)));
    o.insert(QStringLiteral("classes"), classes);
    o.insert(QStringLiteral("objectName"), item->objectName());
    o.insert(QStringLiteral("text"), string_or_null(item->property("text")));
    o.insert(QStringLiteral("readOnly"), item->property("readOnly").toBool());
    o.insert(QStringLiteral("checkable"), item->property("checkable").toBool());
    o.insert(QStringLiteral("checked"), item->property("checked").toBool());
    o.insert(QStringLiteral("enabled"), item->isEnabled());
    o.insert(QStringLiteral("placeholder"), string_or_null(item->property("placeholderText")));
    o.insert(QStringLiteral("x"), std::round(r.x()));
    o.insert(QStringLiteral("y"), std::round(r.y()));
    o.insert(QStringLiteral("width"), std::round(r.width()));
    o.insert(QStringLiteral("height"), std::round(r.height()));
    o.insert(QStringLiteral("focus"), item->hasActiveFocus());
    o.insert(QStringLiteral("color"), colour_of(item));
    bool selected_applies = false;
    const bool selected = selected_of(item, &selected_applies);
    if (selected_applies)
        o.insert(QStringLiteral("selected"), selected);
    o.insert(QStringLiteral("actionId"), string_property(item, "actionId"));
    o.insert(QStringLiteral("noAction"), string_property(item, "noAction"));
    o.insert(QStringLiteral("tooltip"), tooltip_of(item));
    o.insert(QStringLiteral("visible"), item->isVisible());
    o.insert(QStringLiteral("opacity"), item->opacity());
    // An item that declares a side panel (QML properties `open` and `panelWidth`, 13 S52).
    const QVariant open = item->property("open");
    const QVariant panel_width = item->property("panelWidth");
    if (open.metaType().id() == QMetaType::Bool && panel_width.metaType().id() == QMetaType::Double) {
        o.insert(QStringLiteral("open"), open.toBool());
        o.insert(QStringLiteral("panelWidth"), panel_width.toDouble());
    }
    if (classes & 1024) {
        const QObject* popup = item->parent();
        const QString name = popup != nullptr ? popup->objectName() : QString();
        o.insert(QStringLiteral("popup"), name.isEmpty() ? QStringLiteral("popup") : name);
        if (popup != nullptr) {
            const bool is_menu = popup->inherits("QQuickMenu");
            o.insert(QStringLiteral("popupKind"), popup_kind_of(popup));
            if (is_menu) {
                o.insert(QStringLiteral("popupTitle"), popup->property("title").toString());
                const QObject* parent_menu = popup->property("parentMenu").value<QObject*>();
                if (parent_menu != nullptr) {
                    o.insert(QStringLiteral("parentMenu"),
                             parent_menu->objectName().isEmpty() ? QStringLiteral("popup")
                                                                 : parent_menu->objectName());
                }
            }
        }
    }
    if (item->inherits("QQuickMenuSeparator"))
        o.insert(QStringLiteral("separator"), true);
    if (item->inherits("QQuickMenuItem")) {
        const QObject* sub = item->property("subMenu").value<QObject*>();
        if (sub != nullptr) {
            o.insert(QStringLiteral("submenu"), true);
            o.insert(QStringLiteral("subOpen"), sub->property("visible").toBool());
        }
        const QString shortcut = shortcut_of(item);
        if (!shortcut.isEmpty())
            o.insert(QStringLiteral("shortcut"), shortcut);
    }
    o.insert(QStringLiteral("value"), value_of(item, classes));
    o.insert(QStringLiteral("children"), children);
    return o;
}

Qt::MouseButton button_of(std::int32_t bit)
{
    switch (bit) {
    case 2:
        return Qt::RightButton;
    case 4:
        return Qt::MiddleButton;
    default:
        return Qt::LeftButton;
    }
}

// Lets queued events (activation, geometry) arrive; never user input from elsewhere.
void settle()
{
    QCoreApplication::processEvents(QEventLoop::ExcludeUserInputEvents);
}

bool offscreen()
{
    return QGuiApplication::platformName() == QLatin1String("offscreen");
}

}  // namespace

rust::String windows_json()
{
    QJsonArray out;
    for (QWindow* w : QGuiApplication::topLevelWindows()) {
        auto* quick = qobject_cast<QQuickWindow*>(w);
        if (quick == nullptr)
            continue;
        bool is_main = false;
        if (auto* engine = qobject_cast<QQmlApplicationEngine*>(qmlEngine(quick))) {
            const QList<QObject*> roots = engine->rootObjects();
            is_main = !roots.isEmpty() && roots.first() == quick;
        }
        out.append(QJsonObject{{QStringLiteral("ptr"), QString::number(reinterpret_cast<quintptr>(quick))},
                               {QStringLiteral("title"), quick->title()},
                               {QStringLiteral("visible"), quick->isVisible()},
                               {QStringLiteral("main"), is_main},
                               {QStringLiteral("key"), quick->property("windowKey").toString()}});
    }
    return compact(out);
}

rust::String unsaved_windows_json()
{
    // A window answers for its own edits through a QML function: hasUnsavedWork() on the
    // tool windows, and on the main window the open page's displayUnsaved() and the Device
    // mapping editor's deviceMappingEditorNeedsLeave() (the questions its close asks).
    auto asks = [](QQuickWindow* w, const char* method) {
        // Asked only where the function exists: invokeMethod on a missing one logs a warning.
        const QByteArray signature = QByteArray(method) + "()";
        if (w->metaObject()->indexOfMethod(signature.constData()) < 0)
            return false;
        QVariant answer;
        const bool called = QMetaObject::invokeMethod(w, method, Q_RETURN_ARG(QVariant, answer));
        return called && answer.toBool();
    };
    QJsonArray out;
    for (QWindow* top : QGuiApplication::topLevelWindows()) {
        auto* quick = qobject_cast<QQuickWindow*>(top);
        if (quick == nullptr || !quick->isVisible())
            continue;
        if (asks(quick, "hasUnsavedWork") || asks(quick, "displayUnsaved")
            || asks(quick, "deviceMappingEditorNeedsLeave"))
            out.append(quick->title());
    }
    return compact(out);
}

rust::String busy_windows_json()
{
    // A window that can't let the program end now, whatever is discarded (the update window
    // while it converts, 13 S61), says why through its QML busyReason(): a sentence, or "".
    QJsonArray out;
    for (QWindow* top : QGuiApplication::topLevelWindows()) {
        auto* quick = qobject_cast<QQuickWindow*>(top);
        if (quick == nullptr || !quick->isVisible())
            continue;
        // Asked only where the function exists: invokeMethod on a missing one logs a warning.
        if (quick->metaObject()->indexOfMethod("busyReason()") < 0)
            continue;
        QVariant answer;
        if (!QMetaObject::invokeMethod(quick, "busyReason", Q_RETURN_ARG(QVariant, answer)))
            continue;
        const QString reason = answer.toString();
        if (!reason.isEmpty())
            out.append(reason);
    }
    return compact(out);
}

rust::String items_json(std::size_t window)
{
    g_items.clear();
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String("null");
    if (g_animations_off.load())
        finish_animations(w);
    QQuickItem* content = w->contentItem();
    QQuickItem* root = content->parentItem() != nullptr ? content->parentItem() : content;
    return compact(node(root));
}

rust::String window_geometry(std::size_t window)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String("null");
    return compact(QJsonObject{{QStringLiteral("x"), w->x()},
                               {QStringLiteral("y"), w->y()},
                               {QStringLiteral("width"), w->width()},
                               {QStringLiteral("height"), w->height()}});
}

std::int32_t focused_id(std::size_t window)
{
    QQuickWindow* w = window_of(window);
    QQuickItem* focus = w != nullptr ? w->activeFocusItem() : nullptr;
    if (focus == nullptr)
        return -1;
    for (std::size_t i = 0; i < g_items.size(); ++i) {
        if (g_items[i].data() == focus)
            return static_cast<std::int32_t>(i);
    }
    return -1;
}

void activate(std::size_t window)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr || QGuiApplication::focusWindow() == w)
        return;
    w->requestActivate();
    settle();
}

bool focus_item(std::int32_t id)
{
    QQuickItem* item = item_of(id);
    if (item == nullptr)
        return false;
    item->forceActiveFocus(Qt::OtherFocusReason);
    return true;
}

void key(std::size_t window, std::int32_t key, std::int32_t modifiers, rust::Str text,
         bool press)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return;
    qt_handleKeyEvent(w, press ? QEvent::KeyPress : QEvent::KeyRelease, key,
                      Qt::KeyboardModifiers(modifiers), qtext(text), false, 1);
}

void mouse(std::size_t window, std::int32_t kind, double x, double y, std::int32_t button,
           std::int32_t held, std::int32_t gap_ms)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return;
    g_clock += gap_ms > 0 ? gap_ms : 1;
    const QPointF local(x, y);
    const QPointF global = w->mapToGlobal(local);
    const QEvent::Type type = kind == 0   ? QEvent::MouseButtonPress
                              : kind == 1 ? QEvent::MouseButtonRelease
                                          : QEvent::MouseMove;
    Qt::MouseButtons state;
    for (int bit : {1, 2, 4}) {
        if (held & bit)
            state |= button_of(bit);
    }
    qt_handleMouseEvent(w, local, global, state, kind == 2 ? Qt::NoButton : button_of(button),
                        type, Qt::NoModifier, g_clock);
}

rust::String resize(std::size_t window, std::int32_t width, std::int32_t height)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String("null");
    const QSize low = w->minimumSize();
    const QSize high = w->maximumSize();
    w->resize(qBound(low.width(), int(width), high.width()),
              qBound(low.height(), int(height), high.height()));
    settle();
    return rtext(QStringLiteral("%1x%2").arg(w->width()).arg(w->height()));
}

rust::String set_value(std::int32_t id, std::int32_t kind, rust::Str text, double number,
                       bool by_index)
{
    QQuickItem* item = item_of(id);
    if (item == nullptr)
        return rust::String("null");
    const QString want = qtext(text);
    const auto missing = [] { return compact(QJsonObject{{QStringLiteral("missing"), true}}); };
    if (kind == 1 || kind == 4) {
        const int count = item->property("count").toInt();
        int index = -1;
        if (by_index) {
            index = static_cast<int>(number);
        } else {
            // Exact first, then any case (the tools' name rule).
            for (const Qt::CaseSensitivity cs : {Qt::CaseSensitive, Qt::CaseInsensitive}) {
                for (int i = 0; i < count && index < 0; ++i) {
                    QString shown;
                    if (kind == 1) {
                        QMetaObject::invokeMethod(item, "textAt", Q_RETURN_ARG(QString, shown),
                                                  Q_ARG(int, i));
                    } else {
                        QQuickItem* tab = nullptr;
                        QMetaObject::invokeMethod(item, "itemAt", Q_RETURN_ARG(QQuickItem*, tab),
                                                  Q_ARG(int, i));
                        shown = tab != nullptr ? tab->property("text").toString() : QString();
                    }
                    if (QString::compare(shown.simplified(), want.simplified(), cs) == 0)
                        index = i;
                }
                if (index >= 0)
                    break;
            }
        }
        if (index < 0 || index >= count)
            return missing();
        item->setProperty("currentIndex", index);
        if (kind == 1)
            QMetaObject::invokeMethod(item, "activated", Q_ARG(int, index));
    } else if (kind == 2) {
        item->setProperty("value", static_cast<int>(std::lround(number * decimal_factor(item))));
        QMetaObject::invokeMethod(item, "valueModified");
    } else if (kind == 3) {
        item->setProperty("value", number);
        QMetaObject::invokeMethod(item, "moved");
    } else if (kind == 5) {
        // `text` is the JSON [low, high]; the handle that would cross the other goes second.
        const QJsonArray pair = QJsonDocument::fromJson(want.toUtf8()).array();
        QObject* first = range_node(item, "first");
        QObject* second = range_node(item, "second");
        if (pair.size() != 2 || first == nullptr || second == nullptr)
            return rust::String("null");
        const double low = pair[0].toDouble();
        const double high = pair[1].toDouble();
        const bool second_first = low > second->property("value").toDouble();
        QObject* order[2] = {second_first ? second : first, second_first ? first : second};
        const double to[2] = {second_first ? high : low, second_first ? low : high};
        for (int i = 0; i < 2; ++i) {
            order[i]->setProperty("value", to[i]);
            QMetaObject::invokeMethod(order[i], "moved");
        }
    } else {
        return rust::String("null");
    }
    int classes = 0;
    for (const auto& [name, bit] : kClasses) {
        if (item->inherits(name))
            classes |= bit;
    }
    return compact(QJsonObject{{QStringLiteral("value"), value_of(item, classes)}});
}

rust::String platform_name()
{
    return rtext(QGuiApplication::platformName());
}

bool clipboard_text(rust::String& out)
{
    if (!offscreen() || qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr)
        return false;
    out = rtext(QGuiApplication::clipboard()->text());
    return true;
}

bool clipboard_set_text(rust::Str text)
{
    if (!offscreen() || qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr)
        return false;
    QGuiApplication::clipboard()->setText(qtext(text));
    return true;
}

namespace {

// Every object under the window (its own and its content item's children, once each).
QList<QPointer<QObject>> objects_under(QQuickWindow* w, const char* cls)
{
    QSet<QObject*> seen;
    QList<QPointer<QObject>> out;
    for (QObject* root : {static_cast<QObject*>(w), static_cast<QObject*>(w->contentItem())}) {
        if (root == nullptr)
            continue;
        for (QObject* o : root->findChildren<QObject*>()) {
            if (o->inherits(cls) && !seen.contains(o)) {
                seen.insert(o);
                out.append(QPointer<QObject>(o));
            }
        }
    }
    return out;
}

// What test mode took off a popup or scroll bar, to put back when animations run again.
struct SavedFade {
    QPointer<QObject> object;
    QVariant enter, exit;                      // a popup's transitions
    QList<QPointer<QObject>> transitions;      // a scroll bar's or indicator's
};
std::vector<SavedFade> g_saved_fades;

// The controls already done (every one in `g_saved_fades`, also those with nothing to take off),
// so a poll finds a new control by a set lookup, not a scan of the saved list.
std::unordered_set<QObject*> g_faded;

bool fade_saved(QObject* o)
{
    return g_faded.count(o) != 0;
}

// Forgets the controls that were deleted: their saved state is gone with them, and a new
// object made at the same address must not be taken for one already done.
void fades_forget_deleted()
{
    g_saved_fades.erase(std::remove_if(g_saved_fades.begin(), g_saved_fades.end(),
                                       [](const SavedFade& s) { return s.object.isNull(); }),
                        g_saved_fades.end());
    g_faded.clear();
    for (const SavedFade& s : g_saved_fades)
        g_faded.insert(s.object.data());
}

// Qt Controls' own popup enter/exit transitions and scroll bar / scroll indicator fades are
// Transition objects, not running animation objects, so `complete()` cannot finish them: they
// are taken off the controls (user 3a, 2026-12-19). A popup then opens and closes in one step,
// a scroll bar changes state at once. Each control is done once; `fades_restore` puts them back.
void fades_off(QQuickWindow* w)
{
    fades_forget_deleted();
    for (const QPointer<QObject>& p : objects_under(w, "QQuickPopup")) {
        if (p.isNull() || fade_saved(p.data()))
            continue;
        SavedFade s;
        s.object = p;
        s.enter = p->property("enter");
        s.exit = p->property("exit");
        // A null of the property's own pointer type (a plain null QObject* is refused).
        for (const char* name : {"enter", "exit"}) {
            const QMetaProperty mp = p->metaObject()->property(p->metaObject()->indexOfProperty(name));
            mp.write(p.data(), QVariant(mp.metaType()));
        }
        g_saved_fades.push_back(s);
        g_faded.insert(p.data());
    }
    for (const char* cls : {"QQuickScrollBar", "QQuickScrollIndicator"}) {
        for (const QPointer<QObject>& p : objects_under(w, cls)) {
            if (p.isNull() || fade_saved(p.data()))
                continue;
            SavedFade s;
            s.object = p;
            QQmlListReference list(p.data(), "transitions");
            if (list.isValid()) {
                for (qsizetype i = 0; i < list.count(); ++i)
                    s.transitions.append(QPointer<QObject>(list.at(i)));
                list.clear();
            }
            // Kept even with nothing taken off: it is done, and forgotten when deleted.
            g_saved_fades.push_back(s);
            g_faded.insert(p.data());
        }
    }
}

void fades_restore()
{
    for (SavedFade& s : g_saved_fades) {
        if (s.object.isNull())
            continue;
        if (s.object->inherits("QQuickPopup")) {
            s.object->setProperty("enter", s.enter);
            s.object->setProperty("exit", s.exit);
        } else {
            QQmlListReference list(s.object.data(), "transitions");
            for (const QPointer<QObject>& t : s.transitions)
                if (!t.isNull())
                    list.append(t.data());
        }
    }
    g_saved_fades.clear();
    g_faded.clear();
}

// Test mode: every running QML animation (a Behavior's, a NumberAnimation ...) goes to its end
// values at once, as `complete()` does; an endless one (an indicator) is left running. The
// popup and scroll bar transitions of Qt Controls come off (`fades_off`).
void finish_animations(QQuickWindow* w)
{
    fades_off(w);
    for (const QPointer<QObject>& animation : objects_under(w, "QQuickAbstractAnimation")) {
        if (animation.isNull() || !animation->property("running").toBool())
            continue;
        if (animation->property("loops").toInt() == -2)
            continue;
        QMetaObject::invokeMethod(animation.data(), "complete");
    }
}

// A QML Menu as data: {name, title, open, items:[{text, name, enabled, checked, shortcut,
// separator, submenu, submenu_items}]}; sub menus nest to `depth` 4.
QJsonObject menu_json(QObject* menu, int depth)
{
    QJsonArray items;
    const int count = menu->property("count").toInt();
    for (int i = 0; i < count; ++i) {
        QQuickItem* it = nullptr;
        QMetaObject::invokeMethod(menu, "itemAt", Q_RETURN_ARG(QQuickItem*, it), Q_ARG(int, i));
        if (it == nullptr)
            continue;
        QJsonObject entry;
        const bool separator = it->inherits("QQuickMenuSeparator");
        entry.insert(QStringLiteral("text"), it->property("text").toString());
        entry.insert(QStringLiteral("name"), it->objectName());
        entry.insert(QStringLiteral("enabled"), !separator && it->isEnabled());
        entry.insert(QStringLiteral("checked"), it->property("checked").toBool());
        entry.insert(QStringLiteral("shortcut"), shortcut_of(it));
        entry.insert(QStringLiteral("separator"), separator);
        QObject* sub = it->property("subMenu").value<QObject*>();
        entry.insert(QStringLiteral("submenu"), sub != nullptr);
        if (sub != nullptr && depth < 4)
            entry.insert(QStringLiteral("submenu_items"),
                         menu_json(sub, depth + 1).value(QStringLiteral("items")));
        items.append(entry);
    }
    QJsonObject o;
    o.insert(QStringLiteral("name"), menu->objectName());
    o.insert(QStringLiteral("title"), menu->property("title").toString());
    o.insert(QStringLiteral("open"), menu->property("visible").toBool());
    o.insert(QStringLiteral("items"), items);
    return o;
}

// Answers each shown QML FileDialog / FolderDialog once (test mode).
//
// Where the window system has no file dialog of its own (the off-screen one), Qt's FileDialog
// shows its own QML dialog: a QQuickFileDialogImpl / QQuickFolderDialogImpl popup under the
// window, while the FileDialog object itself stays `visible: false` (its platform handle's
// show() answers false before the popup has opened). So the popups are answered as well, and
// a FileDialog object only when no popup of its kind is shown (one answer per dialog).
class DialogWatch : public QObject {
public:
    // The watch once installed (the main thread's object); nullptr before.
    static inline QPointer<DialogWatch> g_watch;

    explicit DialogWatch(QObject* parent) : QObject(parent)
    {
        m_timer.setInterval(100);
        QObject::connect(&m_timer, &QTimer::timeout, this, [this] { scan(); });
        m_timer.start();
    }

    // Shown file and folder dialogs the scan hasn't answered yet (main thread only).
    std::size_t pending() const
    {
        std::size_t n = 0;
        for (const QPointer<QObject>& dialog : shown_dialogs())
            if (!dialog.isNull() && !m_answered.contains(dialog))
                ++n;
        return n;
    }

private:
    static bool shown(const QPointer<QObject>& dialog)
    {
        return !dialog.isNull() && dialog->property("visible").toBool();
    }

    // Each shown file and folder dialog under every window: the FileDialog objects (visible
    // when the window system's own dialog is up) and the QML fallback popups, once each.
    static QList<QPointer<QObject>> shown_dialogs()
    {
        QList<QPointer<QObject>> popups;
        QList<QPointer<QObject>> objects;
        bool popup_file = false;
        bool popup_folder = false;
        for (QWindow* top : QGuiApplication::topLevelWindows()) {
            auto* w = qobject_cast<QQuickWindow*>(top);
            if (w == nullptr)
                continue;
            for (const QPointer<QObject>& dialog : objects_under(w, "QQuickFileDialogImpl")) {
                if (shown(dialog) && !popups.contains(dialog)) {
                    popups.append(dialog);
                    popup_file = true;
                }
            }
            for (const QPointer<QObject>& dialog : objects_under(w, "QQuickFolderDialogImpl")) {
                if (shown(dialog) && !popups.contains(dialog)) {
                    popups.append(dialog);
                    popup_folder = true;
                }
            }
            for (const QPointer<QObject>& dialog : objects_under(w, "QQuickAbstractDialog")) {
                if (shown(dialog) && !objects.contains(dialog))
                    objects.append(dialog);
            }
        }
        for (const QPointer<QObject>& dialog : objects) {
            const bool folder = dialog->inherits("QQuickFolderDialog");
            if (!folder && !dialog->inherits("QQuickFileDialog"))
                continue;
            if (folder ? !popup_folder : !popup_file)
                popups.append(dialog);
        }
        return popups;
    }

    void scan()
    {
        // Answered dialogs that have closed may be answered again when they open again.
        for (auto it = m_answered.begin(); it != m_answered.end();) {
            if (it->isNull() || !(*it)->property("visible").toBool())
                it = m_answered.erase(it);
            else
                ++it;
        }
        for (const QPointer<QObject>& dialog : shown_dialogs()) {
            if (dialog.isNull() || m_answered.contains(dialog))
                continue;
            const bool folder = dialog->inherits("QQuickFolderDialog")
                || dialog->inherits("QQuickFolderDialogImpl");
            const QString answer = QString::fromStdString(
                std::string(take_dialog_answer(folder ? "folder" : "file")));
            if (answer.isEmpty() || answer == QStringLiteral("\x01")) {
                QMetaObject::invokeMethod(dialog.data(), "reject");
            } else {
                dialog->setProperty(folder ? "selectedFolder" : "selectedFile",
                                    QUrl::fromLocalFile(answer));
                // done(Accepted), not accept(): the file and folder dialogs' accept()
                // takes the selection back from their own (unused) view.
                if (!QMetaObject::invokeMethod(dialog.data(), "done", Q_ARG(int, 1)))
                    QMetaObject::invokeMethod(dialog.data(), "accept");
            }
            // One still shown after its answer isn't answered again until it closes;
            // one that closed is answered afresh when it opens again, however soon.
            if (shown(dialog))
                m_answered.append(dialog);
        }
    }

    QTimer m_timer;
    QList<QPointer<QObject>> m_answered;
};

}  // namespace

std::int32_t fire_timers(std::size_t window, rust::Str name)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return -1;
    const QString want = qtext(name);
    std::int32_t fired = 0;
    for (const QPointer<QObject>& timer : objects_under(w, "QQmlTimer")) {
        if (timer.isNull() || !timer->property("running").toBool())
            continue;
        if (!want.isEmpty() && timer->objectName() != want)
            continue;
        // As QQmlTimer's own timeout: a one-shot timer stops first, a repeating one goes on.
        if (timer->property("repeat").toBool())
            QMetaObject::invokeMethod(timer.data(), "restart");
        else
            timer->setProperty("running", false);
        if (!timer.isNull())
            QMetaObject::invokeMethod(timer.data(), "triggered");
        ++fired;
    }
    return fired;
}

void dialog_watch_install()
{
    static QPointer<QObject> watch;
    if (watch.isNull() && QCoreApplication::instance() != nullptr) {
        watch = new DialogWatch(QCoreApplication::instance());
        DialogWatch::g_watch = static_cast<DialogWatch*>(watch.data());
    }
}

// wait.idle (13 S63): file dialogs shown that the watch hasn't answered yet; 0 with no watch.
// Asks the main thread when called from another one, with a bounded wait: 0 when the
// application is closing, or when the main thread does not answer in time (a blocking queued
// call would hang the API thread for good once the event loop has stopped). `g_watch` is a plain
// QPointer written on the main thread (`dialog_watch_install`): another thread never reads it,
// the hop (posted to the application object) reads it on the main thread.
std::size_t dialogs_pending()
{
    QCoreApplication* app = QCoreApplication::instance();
    if (app == nullptr || QCoreApplication::closingDown())
        return 0;
    if (QThread::currentThread() == app->thread())
        return DialogWatch::g_watch.isNull() ? 0 : DialogWatch::g_watch->pending();
    struct Answer {
        std::atomic<std::size_t> n{0};
        QSemaphore done;
    };
    auto answer = std::make_shared<Answer>();
    QMetaObject::invokeMethod(
        app,
        [answer] {
            const QPointer<DialogWatch>& watch = DialogWatch::g_watch;
            answer->n = watch.isNull() ? 0 : watch->pending();
            answer->done.release();
        },
        Qt::QueuedConnection);
    constexpr int kAskMs = 2000;
    return answer->done.tryAcquire(1, kAskMs) ? answer->n.load() : 0;
}

// ---- window.close, window.press, window.type, window.screenshot (13 S29) ----------------------

namespace {
// Items a queued click waits on (window.press answers before the click runs).
std::map<std::int32_t, QPointer<QQuickItem>> g_held;

void send_plain_key(QObject* target, QEvent::Type kind, int key, const QString& text = QString())
{
    QKeyEvent event(kind, key, Qt::NoModifier, text);
    QCoreApplication::sendEvent(target, &event);
}
}  // namespace

bool close_window(std::size_t window)
{
    QPointer<QQuickWindow> w = window_of(window);
    if (w.isNull())
        return false;
    w->close();
    return !w.isNull() && w->isVisible();
}

std::int32_t hold_item(std::int32_t id)
{
    static std::int32_t next = 0;
    g_held.emplace(++next, QPointer<QQuickItem>(item_of(id)));
    return next;
}

bool click_held(std::int32_t held)
{
    const auto found = g_held.find(held);
    if (found == g_held.end())
        return false;
    QQuickItem* item = found->second.data();
    g_held.erase(found);
    if (item == nullptr)
        return false;
    if (item->metaObject()->indexOfMethod("click()") >= 0) {
        QMetaObject::invokeMethod(item, "click");
        return true;
    }
    QQuickWindow* window = item->window();
    if (window == nullptr)
        return true;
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

rust::String field_text(std::int32_t id)
{
    QQuickItem* field = item_of(id);
    if (field == nullptr)
        return rust::String("null");
    return compact(QJsonArray{string_or_null(field->property("text"))});
}

void type_keys(std::int32_t id, rust::Str text)
{
    QQuickItem* field = item_of(id);
    if (field == nullptr)
        return;
    QMetaObject::invokeMethod(field, "selectAll");
    const QString all = qtext(text);
    if (all.isEmpty()) {
        send_plain_key(field, QEvent::KeyPress, Qt::Key_Delete);
        send_plain_key(field, QEvent::KeyRelease, Qt::Key_Delete);
    }
    // One press and release per character (code point): key 0 and the character.
    for (const char32_t cp : all.toUcs4()) {
        const QString ch = QString::fromUcs4(&cp, 1);
        send_plain_key(field, QEvent::KeyPress, 0, ch);
        send_plain_key(field, QEvent::KeyRelease, 0, ch);
    }
}

void set_text(std::int32_t id, rust::Str text)
{
    if (QQuickItem* field = item_of(id))
        field->setProperty("text", qtext(text));
}

void finish_edit(std::int32_t id, bool in_spin_box)
{
    QQuickItem* field = item_of(id);
    if (field == nullptr)
        return;
    if (field->metaObject()->indexOfMethod("editingFinished()") >= 0)
        QMetaObject::invokeMethod(field, "editingFinished");
    QQuickItem* box = field->parentItem();
    if (in_spin_box && box != nullptr) {
        // A spin box takes the typed number on Enter, as the user's would.
        send_plain_key(box, QEvent::KeyPress, Qt::Key_Return);
        send_plain_key(box, QEvent::KeyRelease, Qt::Key_Return);
    }
}

rust::String folder_of(rust::Str path)
{
    const QDir folder = QFileInfo(qtext(path)).absoluteDir();
    return rtext((folder.exists() ? QStringLiteral("1") : QStringLiteral("0")) +
                 folder.absolutePath());
}

namespace {

// The window tools' one grab: grabWindow() with the debug frame hidden
// (debug_mode.hidden_frames: the red frame is not in a picture).
QImage grab_hidden(QQuickWindow* w)
{
    gremlin_debug_frame::HiddenFrames hidden(w);
    return w->grabWindow();
}

}  // namespace

rust::String grab_window(std::size_t window, rust::Str path)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String("null");
    const QImage image = grab_hidden(w);
    if (image.isNull())
        return rust::String("null");
    if (!image.save(qtext(path)))
        return rust::String("nosave");
    return rtext(QStringLiteral("%1x%2").arg(image.width()).arg(image.height()));
}

QImage grab_window_image(std::size_t window)
{
    QQuickWindow* w = window_of(window);
    return w == nullptr ? QImage() : grab_hidden(w);
}

rust::String grab_window_rect(std::size_t window, rust::Str path, std::int32_t x,
                              std::int32_t y, std::int32_t width, std::int32_t height)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String("null");
    const QImage image = grab_hidden(w);
    if (image.isNull())
        return rust::String("null");
    // The rectangle is in the window's own pixels; the picture may have more per pixel.
    const qreal ratio = image.devicePixelRatio();
    const QRect rect = QRect(qRound(x * ratio), qRound(y * ratio), qRound(width * ratio),
                             qRound(height * ratio))
                           .intersected(image.rect());
    if (rect.isEmpty())
        return rust::String("empty");
    const QImage part = image.copy(rect);
    if (!part.save(qtext(path)))
        return rust::String("nosave");
    return rtext(QStringLiteral("%1x%2")
                     .arg(qRound(part.width() / ratio))
                     .arg(qRound(part.height() / ratio)));
}

rust::String scroll_item(std::int32_t id, std::int32_t mode, double amount, std::int32_t target)
{
    QQuickItem* flick = item_of(id);
    if (flick == nullptr)
        return rust::String("null");
    auto* content = flick->property("contentItem").value<QQuickItem*>();
    const QVariant current = flick->property("contentY");
    if (!current.isValid() || content == nullptr) {
        return compact(QJsonObject{{QStringLiteral("refused"),
                                    QStringLiteral("The item is not a scrolling list.")}});
    }
    QQuickItem* goal = target >= 0 ? item_of(target) : nullptr;
    const double view = flick->height();
    const double origin = flick->property("originY").toDouble();
    const double top = origin - flick->property("topMargin").toDouble();
    const double bottom =
        qMax(top, origin + flick->property("contentHeight").toDouble() +
                      flick->property("bottomMargin").toDouble() - view);
    const auto area = [&]() {
        return goal->mapRectToItem(content, QRectF(0, 0, goal->width(), goal->height()));
    };
    const double now = current.toDouble();
    double to = now;
    if (mode == 0) {
        to = now + amount;
    } else if (mode == 1) {
        to = top;
    } else if (mode == 2) {
        to = bottom;
    } else if (mode == 3) {
        if (goal == nullptr)
            return rust::String("null");
        const QRectF r = area();
        if (r.top() < now)
            to = r.top();
        else if (r.bottom() > now + view)
            to = r.bottom() - view;
    } else if (mode == 4) {
        to = now + amount * view;
    }
    to = qBound(top, to, bottom);
    QMetaObject::invokeMethod(flick, "cancelFlick");
    flick->setProperty("contentY", to);
    QMetaObject::invokeMethod(flick, "returnToBounds");
    const double after = flick->property("contentY").toDouble();
    QJsonObject o;
    o.insert(QStringLiteral("contentY"), std::round(after));
    o.insert(QStringLiteral("atStart"), after <= top + 0.5);
    o.insert(QStringLiteral("atEnd"), after >= bottom - 0.5);
    if (goal != nullptr) {
        const QRectF r = area();
        o.insert(QStringLiteral("visibleAfter"),
                 r.top() >= after - 0.5 && r.bottom() <= after + view + 0.5);
    }
    return compact(o);
}

rust::String menu_read(std::size_t window, rust::Str name)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String("null");
    const QString want = qtext(name);
    for (const QPointer<QObject>& menu : objects_under(w, "QQuickMenu")) {
        if (!menu.isNull() && menu->objectName() == want)
            return compact(menu_json(menu.data(), 0));
    }
    return rust::String("null");
}

rust::String window_source(std::size_t window)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String();
    const QQmlContext* context = qmlContext(w);
    return context != nullptr ? rtext(context->baseUrl().fileName()) : rust::String();
}

rust::String flow_chart_json(std::size_t window)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return rust::String();
    // The FlowEditor object itself (the Rust owner of the chart), never the canvas's copy.
    for (const QPointer<QObject>& editor : objects_under(w, "FlowEditor")) {
        if (!editor.isNull())
            return rtext(editor->property("chartJson").toString());
    }
    return rust::String();
}

void animations_set(bool off)
{
    g_animations_off.store(off);
    if (!off)
        fades_restore();
    // Qt's own effects (menu, combo and tooltip fades) follow the switch (user 3a, 2026-12-19).
    for (const Qt::UIEffect e : {Qt::UI_AnimateMenu, Qt::UI_FadeMenu, Qt::UI_AnimateCombo,
                                 Qt::UI_AnimateTooltip, Qt::UI_FadeTooltip})
        QApplication::setEffectEnabled(e, !off);
    g_effects_asked_off.store(off);
}

bool ui_effects_enabled()
{
    // Off-screen Qt's theme reports every effect off whatever is asked, so this is what was
    // asked of Qt at the last animations_set, not Qt's own answer.
    return !g_effects_asked_off.load();
}

rust::String help_book_json(rust::Str qml_root)
{
    // The Help book is QML code (qml/help/index.js, 01 S128): a throwaway engine imports it the
    // way the Help window does, and the loader hands back the whole book as one JSON text.
    // help_search.js decodes each body to its visible text, so the entity rules stay in one place.
    const QDir root(qtext(qml_root));
    const QString index = QUrl::fromLocalFile(root.filePath(QStringLiteral("help/index.js"))).toString();
    const QString search = QUrl::fromLocalFile(root.filePath(QStringLiteral("help_search.js"))).toString();
    const QString loader =
        QStringLiteral("import QtQml\nimport \"%1\" as Book\nimport \"%2\" as Search\n"
                       "QtObject {\n"
                       "    property string json: {\n"
                       "        var topics = Book.topics(\"\")\n"
                       "        return JSON.stringify({chapters: Book.chapters(), topics: topics,\n"
                       "            plain: topics.map(function (t) { return Search.plain(t.body) })})\n"
                       "    }\n"
                       "}\n")
            .arg(index, search);
    QQmlEngine engine;
    QQmlComponent component(&engine);
    component.setData(loader.toUtf8(), QUrl::fromLocalFile(root.filePath(QStringLiteral("help_loader.qml"))));
    QObject* object = component.create();
    if (object == nullptr) {
        QJsonObject error;
        error.insert(QStringLiteral("error"), component.errorString());
        return compact(error);
    }
    const QString json = object->property("json").toString();
    delete object;
    if (json.isEmpty()) {
        QJsonObject error;
        error.insert(QStringLiteral("error"), QStringLiteral("the Help book did not load"));
        return compact(error);
    }
    return rtext(json);
}

rust::String screens_json()
{
    QJsonArray out;
    const QScreen* primary = QGuiApplication::primaryScreen();
    for (const QScreen* s : QGuiApplication::screens()) {
        const QRect area = s->availableGeometry();
        out.append(QJsonObject{{QStringLiteral("name"), s->name()},
                               {QStringLiteral("x"), area.x()},
                               {QStringLiteral("y"), area.y()},
                               {QStringLiteral("width"), area.width()},
                               {QStringLiteral("height"), area.height()},
                               {QStringLiteral("scale"), s->devicePixelRatio()},
                               {QStringLiteral("refresh"), s->refreshRate()},
                               {QStringLiteral("primary"), s == primary}});
    }
    return compact(out);
}

bool move_window(std::size_t window, std::int32_t x, std::int32_t y)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return false;
    w->setPosition(x, y);
    return true;
}

bool set_window_state(std::size_t window, std::int32_t state)
{
    QQuickWindow* w = window_of(window);
    if (w == nullptr)
        return false;
    switch (state) {
    case 0:
        w->hide();
        break;
    case 2:
        w->showMinimized();
        break;
    case 3:
        w->showMaximized();
        break;
    default:
        w->showNormal();
        break;
    }
    return true;
}

}  // namespace gremlin_window_tools
