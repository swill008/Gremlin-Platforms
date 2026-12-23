// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Templates as T

import Gremlin.Style
import "commands.js" as Commands

// A menu row in the program's style: lit with an accent bar under the
// pointer, its shortcut on the right. Given a command id it takes its name,
// shortcut, check mark and availability from the command list (commands.js).
T.MenuItem {
    id: control

    // 13 S119, S127: the action this control runs (its window's action list), or
    // why it has none. window.read rows give it as "action" (and "exempt").
    property string actionId: ""
    property string noAction: ""

    // A program-wide command; when set it supplies text, hint and enabled.
    property string command: ""
    // Shown on the right, e.g. a shortcut.
    property string hint: ""
    // Red text, for deletes.
    property bool danger: false
    // Wanted in the menu at all (ThemedMenu hides the row when false or when
    // it cannot be used).
    property bool shown: true
    // Listed in the window's command palette (Commands.defineFromMenu).
    property bool inPalette: true

    // A window's own menu item (13 S119): the window's owner token (Commands.openWindow).
    // With actionId set, the row takes its text, availability and check mark from that window
    // action and a click runs it (Commands.runOwn), as a button with the same actionId
    // does. Main-menu rows use command instead.
    property string owner: ""

    // Takes the command's or action's current state. ThemedMenu calls this as it opens.
    function refresh() {
        if (!command.length) {
            if (!owner.length || !actionId.length)
                return
            var s = Commands.actionState(owner, actionId)
            if (!s)
                return
            text = s.text
            if (s.shortcut.length)
                hint = s.shortcut
            checkable = s.checkable
            checked = s.checked
            if (s.visible !== undefined)
                shown = s.visible
            enabled = s.enabled
            return
        }
        text = Commands.textOf(command)
        hint = Commands.shortcutOf(command)
        checkable = Commands.isCheckable(command)
        checked = Commands.isChecked(command)
        shown = Commands.isVisible(command)
        enabled = Commands.isEnabled(command)
    }

    Component.onCompleted: refresh()
    onTriggered: {
        if (command.length)
            Commands.trigger(command, "menu-item")
        else if (owner.length && actionId.length)
            Commands.runOwn(owner, actionId, undefined, "menu-item")
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: Style.dp(10)
    rightPadding: Style.dp(8)
    topPadding: 0
    bottomPadding: 0
    font.pixelSize: Style.menuTextPx

    contentItem: Item {
        // A selected row keeps its shortcut: the check mark sits in its own column at
        // the right edge, the shortcut left of it (07 S133).
        readonly property bool hasTick: control.checkable && !control.subMenu
        readonly property real tickW: hasTick ? Style.dp(18) : 0
        readonly property real rightW: (_right.text.length ? _right.implicitWidth : 0) + tickW
        implicitWidth: _label.implicitWidth + (rightW > 0 ? rightW + Style.dp(24) : Style.dp(12))
        implicitHeight: Style.menuRowH
        Text {
            id: _label
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - (parent.rightW > 0 ? parent.rightW + Style.dp(12) : 0)
            text: control.text
            font: control.font
            color: !control.enabled ? Style.menuTextOff : (control.danger ? Style.menuDanger : Style.menuText)
            elide: Text.ElideRight
        }
        // The shortcut, or a submenu's arrow.
        Text {
            id: _right
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            anchors.rightMargin: parent.tickW
            text: control.subMenu ? "›" : control.hint
            font.pixelSize: control.subMenu ? Style.menuTextPx + Style.dp(1) : Style.menuTextPx - Style.dp(1)
            color: Style.menuHint
        }
        // The check mark of a row that can be selected.
        Text {
            id: _tick
            visible: parent.hasTick
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            width: parent.tickW
            horizontalAlignment: Text.AlignRight
            text: control.checked ? "\u2713" : ""
            font.pixelSize: Style.menuTextPx + Style.dp(1)
            color: Style.menuAccent
        }
    }

    // Drawn by the row above; MenuItem's own slots stay empty.
    arrow: Item {}
    indicator: Item {}

    background: MenuRowBackground {
        implicitWidth: Style.dp(160)
        implicitHeight: Style.menuRowH
        hot: control.enabled && (control.highlighted || control.hovered)
    }

    HoverHandler {
        cursorShape: control.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
    }
}
