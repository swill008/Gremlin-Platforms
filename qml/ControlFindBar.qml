// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// The Find line, its filter checkboxes and the page's Undo bar, shared by the
// control pages (Device Bindings, Keyboard, Logical Device, OSC). The page
// turns changed() into a filter call on its model; the "Binding output not found"
// checkbox (D-05-CANT-SEND) is the bar's own and tells the model directly
// (layout.setCantSendOnly).
ColumnLayout {
    id: _bar

    property var layout: null
    property string namePrefix: "control"
    // The page's action key ("bindings", "logical", "keyboard", "osc"): the
    // bar's buttons and checkboxes are <key>.find.clear, <key>.find.filter and
    // <key>.find.cantSend (13 S119; the page declares them,
    // ControlMenu.findActions).
    property string actionKey: ""
    property string placeholder: ""
    property var typeChoices: [
        { label: "All types", value: "all" },
        { label: "Buttons", value: "button" },
        { label: "Axes", value: "axis" },
        { label: "Hats", value: "hat" }
    ]
    // [{label, name, checked}]: one select each, on a line of their own;
    // checked (optional, default off) is how the checkbox starts.
    property var filters: []
    property bool locked: false
    // False: no Undo / Redo bar (a view-only list).
    property bool showUndo: true
    // False: no "Binding output not found" checkbox (a list without actions to send).
    property bool showCantSend: true
    // Page-only header buttons, after Clear: buttons: [ Button { ... } ].
    property alias buttons: _extras.data

    // The box's tags and typed text. An alias, not a binding: changed() is sent
    // from the box's own queryChanged.
    readonly property alias text: _findText.query
    readonly property string typeValue: {
        var choice = typeChoices[_findType.currentIndex]
        return choice ? choice.value : ""
    }
    property int _tickRev: 0
    readonly property bool filtering: {
        _tickRev
        if (_findText.query.length > 0 || _findType.currentIndex > 0 || _cantSend.checked)
            return true
        for (var i = 0; i < _ticks.count; i++) {
            var box = _ticks.itemAt(i)
            if (box && box.checked)
                return true
        }
        return false
    }

    signal changed()
    // Sent by clear() before changed(), so a page resets its own Find
    // boxes (the Device Bindings page's Type and Output, S124) too.
    signal cleared()

    function isChecked(name) {
        for (var i = 0; i < _ticks.count; i++) {
            var box = _ticks.itemAt(i)
            if (box && box.name === name)
                return box.checked
        }
        return false
    }

    // The filter checkbox called `name` set on or off, as a click does.
    function setChecked(name, on) {
        for (var i = 0; i < _ticks.count; i++) {
            var box = _ticks.itemAt(i)
            if (box && box.name === name) {
                if (box.checked !== on)
                    box.click()
                return true
            }
        }
        return false
    }

    // The "Binding output not found" checkbox set on or off, as a click does.
    function setCantSend(on) {
        if (_cantSend.checked !== on)
            _cantSend.click()
    }

    function clear() {
        _findText.clear()
        _findType.currentIndex = 0
        for (var i = 0; i < _ticks.count; i++) {
            var box = _ticks.itemAt(i)
            if (box)
                box.checked = false
        }
        if (_cantSend.checked) {
            _cantSend.checked = false
            if (layout)
                layout.setCantSendOnly(false)
        }
        _tickRev++
        cleared()
        changed()
    }

    Layout.fillWidth: true
    spacing: Style.dp(6)

    RowLayout {
        Layout.fillWidth: true
        Layout.leftMargin: Style.dp(8)
        Layout.rightMargin: Style.dp(8)
        Layout.topMargin: Style.dp(8)
        spacing: Style.dp(8)
        Label {
            text: "Find"
            color: Style.fgMuted
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: Style.dp(5)
        }
        // The shared search box (01 S141): Ctrl+F, ×, Esc, "N found".
        SearchBox {
            id: _findText
            objectName: _bar.namePrefix + "Find"
            fieldName: _bar.namePrefix + "FindField"
            Layout.fillWidth: true
            Layout.minimumWidth: Style.dp(160) + tickRoom
            Layout.alignment: Qt.AlignTop
            tagWindow: "main"
            placeholder: _bar.placeholder
            count: _bar.layout ? _bar.layout.parentCount : 0
            onQueryChanged: _bar.changed()
        }
        ComboBox {
            id: _findType
            objectName: _bar.namePrefix + "FindType"
            Layout.alignment: Qt.AlignTop
            Layout.maximumWidth: Style.dp(240)
            model: _bar.typeChoices.map((c) => c.label)
            onActivated: _bar.changed()
        }
        Button {
            actionId: _bar.actionKey + ".find.clear"
            text: "Clear"
            Layout.alignment: Qt.AlignTop
            onClicked: _bar.clear()
        }
        RowLayout {
            id: _extras
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: false
            visible: children.length > 0
            spacing: Style.dp(8)
        }
        Label {
            // Why nothing here can be changed, and how to change it.
            objectName: _bar.namePrefix + "LockedNote"
            text: _bar.locked ? "Stop the profile to edit." : ""
            color: Style.fgMuted
            // Full width when there is room; shortened when the row is narrow,
            // not run off the window's edge.
            elide: Text.ElideRight
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            Layout.minimumWidth: Style.dp(40)
        }
    }
    // The filters, on a line of their own: they wrap when the page is
    // narrow instead of running under a side panel.
    Flow {
        Layout.fillWidth: true
        Layout.leftMargin: Style.dp(8)
        Layout.rightMargin: Style.dp(8)
        spacing: Style.dp(8)
        Repeater {
            id: _ticks
            model: _bar.filters
            delegate: CheckBox {
                actionId: _bar.actionKey + ".find.filter"
                required property var modelData
                readonly property string name: modelData.name
                text: modelData.label
                checked: !!modelData.checked
                onClicked: {
                    _bar._tickRev++
                    _bar.changed()
                }
            }
        }
        // Only inputs with an action that can't be sent (D-05-CANT-SEND).
        CheckBox {
            id: _cantSend
            actionId: _bar.actionKey + ".find.cantSend"
            objectName: "cantSendSelect"
            visible: _bar.showCantSend
            text: "Binding output not found"
            onClicked: {
                if (_bar.layout)
                    _bar.layout.setCantSendOnly(checked)
                _bar._tickRev++
                _bar.changed()
            }
        }
    }

    // The page's own Undo / Redo with the last change (01 S143);
    // the same rules as the menu items and Ctrl+Z / Ctrl+Y.
    UndoBar {
        objectName: _bar.namePrefix + "UndoBar"
        undoActionId: _bar.actionKey + ".undo"
        redoActionId: _bar.actionKey + ".redo"
        visible: _bar.showUndo
        Layout.fillWidth: true
        Layout.leftMargin: Style.dp(8)
        Layout.rightMargin: Style.dp(8)
        canUndo: _bar.showUndo && !!_bar.layout && _bar.layout.canUndo
        canRedo: _bar.showUndo && !!_bar.layout && _bar.layout.canRedo
        undoTip: _bar.layout ? _bar.layout.undoTip : ""
        // Why a greyed Undo or Redo waits (05 S36): the Run first, else an open settings
        // dialog (the page's settingsOpen, the open profile's one fact).
        undoOffTip: _bar.locked ? Style.stopToEdit
            : (!!_bar.layout && _bar.layout.settingsOpen ? "Close the box's settings to undo." : "")
        redoOffTip: _bar.locked ? Style.stopToEdit
            : (!!_bar.layout && _bar.layout.settingsOpen ? "Close the box's settings to redo." : "")
        redoTip: _bar.layout ? _bar.layout.redoTip : ""
        lastChange: _bar.layout ? _bar.layout.lastChange : ""
        undone: _bar.layout ? _bar.layout.undone : ""
        onUndo: _bar.layout.undo()
        onRedo: _bar.layout.redo()
    }
}
