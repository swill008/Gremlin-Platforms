// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Library's one row of buttons (10 S80), each as wide as its words: the main one in the
// accent colour at the left, the red one at the far right, the rest between, and what doesn't
// fit under More.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Menus
import Gremlin.Style

Item {
    id: _bar
    // The action each button id runs (the window gives them: library.save, ...).
    readonly property var actionIds: Window.window && Window.window._buttonActions ? Window.window._buttonActions : ({})
    // An item's action: its own actionId, else the one the window gives its button id.
    function actionOf(entry) {
        return entry ? String(entry.actionId || actionIds[entry.id] || "") : ""
    }

    // [{id, text, kind: "main" | "plain" | "danger", enabled, tip, actionId?}]: tip says why a greyed one
    // is greyed. At most one danger.
    property var items: []
    // The ones that are always under More.
    property var moreItems: []

    signal chosen(string id)

    readonly property var _row: items.filter(i => i.kind !== "danger")
    readonly property var _red: items.find(i => i.kind === "danger") || null
    readonly property real _gap: Style.dp(5)
    // Counts the buttons' own width changes (new words, another UI scale).
    property int _widths: 0
    // How many of _row are shown; the rest go under More.
    readonly property int _shown: {
        _widths
        var room = width - (_red ? _redButton.implicitWidth + 2 * _gap : 0)
        var used = 0
        var ends = []
        for (var i = 0; i < _buttons.count; i++) {
            var b = _buttons.itemAt(i)
            used += (i ? _gap : 0) + (b ? b.implicitWidth : 0)
            ends.push(used)
        }
        if (!ends.length || (!moreItems.length && used <= room))
            return ends.length
        var n = ends.length
        while (n > 1 && ends[n - 1] + _gap + _more.implicitWidth > room)
            n -= 1
        return n
    }
    readonly property var _under: _row.slice(_shown).concat(moreItems)
    // In a very narrow pane the first button gives way, so it never reaches More or the red one.
    readonly property real _firstRoom: Math.max(Style.dp(40), width
        - (_red ? _redButton.width + 2 * _gap : 0)
        - (_under.length ? _more.implicitWidth + _gap : 0))

    implicitHeight: Style.dp(32)
    // A page took the row's place.
    onVisibleChanged: if (!visible) _menu.close()
    implicitWidth: Style.dp(200)

    Row {
        spacing: _bar._gap
        Repeater {
            id: _buttons
            // A count, not the list: the buttons stay while only their state changes, so a
            // refresh under the pointer never loses a click.
            model: _bar._row.length
            onItemAdded: _bar._widths += 1
            onItemRemoved: _bar._widths += 1
            delegate: Item {
                id: _slot
                required property int index
                readonly property var entry: _bar._row[index] || ({})
                visible: index < _bar._shown
                implicitWidth: _button.implicitWidth
                width: index === 0 ? Math.min(implicitWidth, _bar._firstRoom) : implicitWidth
                height: _bar.height
                onImplicitWidthChanged: _bar._widths += 1
                Button {
                    id: _button
                    objectName: "libraryButton_" + (_slot.entry.id || "")
                    actionId: _bar.actionOf(_slot.entry)
                    anchors.fill: parent
                    text: _slot.entry.text || ""
                    highlighted: _slot.entry.kind === "main"
                    leftPadding: Style.dp(12)
                    rightPadding: Style.dp(12)
                    enabled: _slot.entry.enabled !== false
                    onClicked: _bar.chosen(_slot.entry.id)
                    // Cut in a very narrow pane.
                    ToolTip.visible: hovered && _slot.width < _slot.implicitWidth
                    ToolTip.text: text
                }
                DisabledReason { target: _button; reason: _slot.entry.tip || "" }
            }
        }
        Button {
            id: _more
            objectName: "libraryButton_more"
            noAction: "Only opens the menu of the other buttons, which have actions."
            visible: _bar._under.length > 0
            height: _bar.height
            leftPadding: Style.dp(12)
            rightPadding: Style.dp(12)
            text: "More"
            contentItem: RowLayout {
                spacing: Style.dp(10)
                Label { text: _more.text; color: _more.U.Universal.foreground }
                Text {
                    text: "\uF282"
                    font.family: Style.iconFont
                    font.pixelSize: Style.dp(12)
                    color: _more.U.Universal.foreground
                }
            }
            onClicked: _menu.openBelow(_more)
        }
    }

    DangerButton {
        id: _redButton
        objectName: "libraryButton_" + (_bar._red ? _bar._red.id : "")
        actionId: _bar.actionOf(_bar._red)
        visible: _bar._red !== null
        anchors.right: parent.right
        width: Math.min(implicitWidth, _bar.width * 0.5)
        height: _bar.height
        leftPadding: Style.dp(12)
        rightPadding: Style.dp(12)
        text: _bar._red ? _bar._red.text : ""
        enabled: !!_bar._red && _bar._red.enabled !== false
        onClicked: _bar.chosen(_bar._red.id)
    }
    DisabledReason { target: _redButton; reason: _bar._red ? (_bar._red.tip || "") : "" }

    ContextMenu {
        id: _menu
        objectName: "libraryMoreMenu"
        build: function() {
            return MenuModel.menu("library-more", "", _bar._under.map(i =>
                MenuModel.action(i.text, function() { _bar.chosen(i.id) }, i.enabled !== false,
                                 { shownOff: true, tip: i.enabled !== false ? "" : (i.tip || ""),
                                   actionId: _bar.actionOf(i) })), [])
        }
    }
}
