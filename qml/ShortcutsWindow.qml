// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Window
import QtQuick.Controls.Universal as U
import Gremlin.Menus
import Gremlin.Style
import "window_actions.js" as WindowActions

// Keyboard Shortcuts (Help > Keyboard Shortcuts…, Ctrl+K, 07 S135, 16 S58): every
// key and what it does, read from the menu bar as the window opens, then
// the mouse moves ("Mouse") and the keys no menu shows ("Keys"). Read-only:
// nothing in it runs a command. Remembers its place and size; Esc or its ×
// closes it.
//
//   ShortcutsWindow { menuBar: _menuBar; keyRows: [...]; mouseRows: [...] }
//   _shortcutsWin.openFor(_editorWin)
Window {
    id: _win

    // The owning editor window's ThemedMenuBar, or a list of its menus.
    property var menuBar: null
    // The name its size and place are kept under: each editor's window has its own.
    property string memoryName: "device-mapping-editor-shortcuts"
    // Its key in the action list (13 S6, S161): each editor's window has its own.
    property string windowKey: "shortcuts"
    // Keys with no menu item: [{ group: "Keys", text, keys }].
    property var keyRows: []
    // The mouse moves: [{ group: "Mouse", text, keys }].
    property var mouseRows: []

    // Pinned, it stays open when you click elsewhere; unpinned, a click
    // anywhere else closes it (user 2026-10-11). The owner keeps it.
    property bool pinned: false

    title: "Keyboard Shortcuts"
    // WindowSystemMenuHint: on Windows a Tool window draws its × only with
    // the system menu (Qt's windows plugin sets WS_SYSMENU from it; only a
    // Dialog gets one from the close hint alone).
    flags: Qt.Tool | Qt.WindowTitleHint | Qt.WindowSystemMenuHint | Qt.WindowCloseButtonHint
    // No width/height binding: ToolWindowMemory sets the size once when
    // the window opens (saved size, or its default fitted to the screen).
    minimumWidth: Style.fitWidth(Style.dp(240), Screen)
    minimumHeight: Style.fitHeight(Style.dp(160), Screen)
    color: Style.background
    U.Universal.theme: Style.theme

    ToolWindowMemory {
        host: _win
        name: _win.memoryName
        defaultWidth: Style.fitWidth(Style.dp(420), Screen)
        defaultHeight: Style.fitHeight(Style.dp(560), Screen)
    }

    // Shows it over its editor window with the menus read again, the search box
    // ready, and brings it to the front.
    function openFor(parentWindow) {
        if (!visible && parentWindow)
            transientParent = parentWindow
        _list.refresh()
        show()
        raise()
        requestActivate()
        _list.focusSearch()
    }


    // The control API's action list (13 S118-S127): declared once here; the
    // click runs the same function (act).
    property string _actions: ""
    function act(id, args) {
        return _actions.length ? Commands.runOwn(_actions, "shortcuts." + id, args || {}) : undefined
    }
    onVisibleChanged: {
        if (visible && !_actions.length) {
            _actions = Commands.openWindow(_win, _win.windowKey)
            Commands.defineActions(_actions, _declared())
        } else if (!visible) {
            _actions = WindowActions.closeWindow(_actions)
        }
    }
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)
    function _declared() {
        return [
        { id: "shortcuts.pin", text: "Pin", run: function(args) { _win.pinned = (args && args.on !== undefined) ? !!args.on : !_win.pinned },
          args: [ { name: "on", type: "bool", required: false, about: "On or off; left out, it flips." } ],
          checked: function() { return _win.pinned } },
        { id: "shortcuts.close", text: "Close", shortcut: "Esc", run: function() { _win.close() } }
        ]
    }

    Shortcut {
        property string actionId: "shortcuts.close"
        sequence: "Esc"
        onActivated: _win.act("close")
    }

    // A click outside it (the window loses focus) closes it unless pinned.
    onActiveChanged: {
        if (!active && visible && !pinned)
            close()
    }

    Label {
        id: _pin
        objectName: "shortcutsPin"
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: Style.dp(10)
        z: 2
        font.family: Style.iconFont
        font.pixelSize: Style.dp(14)
        text: _win.pinned ? "" : ""
        color: _win.pinned ? Style.accent : (_pinArea.containsMouse ? Style.fg : Style.fgMuted)
        MouseArea {
            property string actionId: "shortcuts.pin"
            id: _pinArea
            anchors.fill: parent
            anchors.margins: -Style.dp(4)
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: _win.act("pin")
        }
        ToolTip.visible: _pinArea.containsMouse
        ToolTip.text: _win.pinned ? "Unpin it and it closes when you click elsewhere" : "Pin it to keep it open when you click elsewhere"
    }

    ShortcutList {
        id: _list
        objectName: "shortcutsWindowList"
        anchors.fill: parent
        anchors.margins: Style.dp(8)
        anchors.topMargin: _pin.height + Style.dp(14)
        menuBar: _win.menuBar
        // Each row carries its group: Mouse, then Keys (glossary).
        mouseRows: (_win.mouseRows || []).concat(_win.keyRows || [])
    }
}
