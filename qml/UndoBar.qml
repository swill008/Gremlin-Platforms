// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 01 S143 (D-01-SHARED-PIECES): the Undo / Redo pair with the last change
// beside it, as the Device Library's status bar (10 S53a, D-10-STATUS-LAST).
// The window keeps its own Ctrl+Z / Ctrl+Y shortcuts.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

RowLayout {
    id: _root

    property bool canUndo: false
    property bool canRedo: false
    // The change each button puts back or redoes, shown as its tooltip.
    property string undoTip: ""
    property string redoTip: ""
    // Why a greyed button is greyed, as its tooltip (gripe 76); "" shows nothing.
    property string undoOffTip: ""
    property string redoOffTip: ""
    // "Last change: X"; "Undone: X" wins while set (the newest step was an Undo).
    property string lastChange: ""
    property string undone: ""

    // While both buttons are held for a reason (a box's settings dialog is open, 05 S36),
    // the bar says that reason, not the step Undo would have put back.
    readonly property bool held: !canUndo && !canRedo && undoOffTip.length > 0

    readonly property string shownText: held ? undoOffTip : (undone.length ? undone : lastChange)

    // The ids of the hosting window's own Undo and Redo actions (13 S120):
    // each window that shows this bar declares them and names them here.
    property string undoActionId: ""
    property string redoActionId: ""

    signal undo()
    signal redo()

    spacing: Style.dp(4)

    Button {
        id: _undo
        objectName: "undoBarUndo"
        actionId: _root.undoActionId
        text: "Undo"
        flat: true
        enabled: _root.canUndo
        font.pixelSize: Style.fontSize
        // The style fades a greyed button to 20%, unreadable; this keeps it legible.
        contentItem: Label {
            text: _undo.text
            font: _undo.font
            color: _undo.enabled ? Style.fg : Style.fgDisabled
            // Qt's own Label fades to 20% when it is disabled.
            opacity: 1
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        // Undo and Redo sit side by side (gripe 111): the style's wide side padding left a gap.
        leftPadding: Style.dp(5)
        rightPadding: Style.dp(5)
        onClicked: _root.undo()
        // A HoverHandler, as the Library's status bar: hovered isn't set
        // everywhere (off-screen, touch).
        HoverHandler { id: _undoHover }
        // A greyed button shows its reason (DisabledReason), not the step it would put back.
        ToolTip.visible: _undoHover.hovered && _undo.enabled && _root.undoTip.length > 0
        ToolTip.text: _undo.enabled ? _root.undoTip : _root.undoOffTip
    }

    Button {
        id: _redo
        objectName: "undoBarRedo"
        actionId: _root.redoActionId
        text: "Redo"
        flat: true
        enabled: _root.canRedo
        font.pixelSize: Style.fontSize
        // The style fades a greyed button to 20%, unreadable; this keeps it legible.
        contentItem: Label {
            text: _redo.text
            font: _redo.font
            color: _redo.enabled ? Style.fg : Style.fgDisabled
            // Qt's own Label fades to 20% when it is disabled.
            opacity: 1
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        // Undo and Redo sit side by side (gripe 111): the style's wide side padding left a gap.
        leftPadding: Style.dp(5)
        rightPadding: Style.dp(5)
        onClicked: _root.redo()
        // A HoverHandler, as the Library's status bar: hovered isn't set
        // everywhere (off-screen, touch).
        HoverHandler { id: _redoHover }
        ToolTip.visible: _redoHover.hovered && _redo.enabled && _root.redoTip.length > 0
        ToolTip.text: _redo.enabled ? _root.redoTip : _root.redoOffTip
    }

    DisabledReason { target: _undo; reason: _root.undoOffTip }
    DisabledReason { target: _redo; reason: _root.redoOffTip }

    Label {
        id: _text
        objectName: "undoBarText"
        Layout.fillWidth: true
        visible: text.length > 0
        text: _root.shownText
        elide: Text.ElideRight
        font.pixelSize: Style.dp(12)
        color: Style.fgSoft
        HoverHandler { id: _textHover }
        ToolTip.visible: _textHover.hovered && _text.truncated
        ToolTip.text: text
    }
}
