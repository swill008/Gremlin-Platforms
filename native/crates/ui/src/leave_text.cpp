// SPDX-License-Identifier: GPL-3.0-only
// Leaving a text box (01 S134, D-01-LEAVE-TEXT): the application-wide event filter. Its own
// file so the Qt Quick Test runner (test/qml/runner) compiles this same code, not a copy.
#include "gremlin_ui_leave_text.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtGui/QGuiApplication>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

namespace {

QObject* as_object(uint64_t address)
{
    return reinterpret_cast<QObject*>(static_cast<uintptr_t>(address));
}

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
    // 0: the running application (the Rust program has no address to pass).
    QObject* owner = app != 0 ? as_object(app) : QCoreApplication::instance();
    auto* filter = new LeaveTextFilter(owner);
    if (owner != nullptr) {
        owner->installEventFilter(filter);
    }
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(static_cast<QObject*>(filter)));
}
