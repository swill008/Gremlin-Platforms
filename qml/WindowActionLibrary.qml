// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Menus
import Gremlin.Style
import "helpers.js" as Helpers
import "action_library_actions.js" as LibraryActions

// The Action Library window (16 S151-S175, S201, S210; 01 S262): one window for the whole program,
// opened by MainWindows.openActionLibrary(row) (Tools › Mapping › Action Library, the palette,
// the docked panel's Open Library and (i)); opening it again raises it. The details of the selected
// item are on the left (ActionLibraryDetails, with How it flows at 1.3 times the small sizes); the
// list is on the right at its own width (ActionLibraryList) under Find and Import Flow… (one
// row), Show and Level (one row) and Fits. It owns one ActionLibrary {} (every word is made in Rust;
// this file lays them out). Its key is `actionLibrary` (13 S179): every button, filter, row,
// menu row and key runs a declared action of action_library_actions.js through act(id, args)
// (R2). Show and Level are kept by the element (01 S262); Find starts empty and Fits starts as
// the kind of the control the Binding Flow Editor shows, else any control (16 S155). On focus
// the folder is read again (16 S170). The window keeps its size and place (ToolWindowMemory).
//
// What other files call: selectRow(row), renameRow(row), describeRow(row) (the docked panel's
// (i), Rename… and Edit Description…, 16 S161, S172).
ApplicationWindow {
    id: _win
    objectName: "actionLibraryWindow"
    font.pixelSize: Style.fontSize

    // ToolWindowMemory sets the saved or default size when the window opens.
    width: 1100
    height: 760
    minimumWidth: Style.fitWidth(Style.dp(800), Screen)
    minimumHeight: Style.fitHeight(Style.dp(420), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: "Action Library"

    // ---- what other files reach ------------------------------------------------------------
    property alias library: _lib
    readonly property alias list: _list
    readonly property alias details: _details
    readonly property alias itemMenu: _itemMenu
    readonly property alias findField: _find
    readonly property alias files: _files

    ActionLibrary {
        id: _lib
        remember: true
    }

    ToolWindowMemory {
        host: _win
        name: "action-library"
        defaultWidth: Style.dp(1100)
        defaultHeight: Style.dp(760)
    }

    readonly property var listData: _parse(_lib.listJson) || ({})

    function _parse(text) {
        try {
            return JSON.parse(String(text || ""))
        } catch (e) {
            return null
        }
    }

    // ---- the window's members ----------------------------------------------------------------

    // Selects `row`, its key or its shown name (16 S151, S161; Helpers.createHere raises the
    // window): "" or the answer's {error, code} / refusal.
    function selectRow(row) {
        if (String(row || "").length === 0)
            return ""
        var r = act("select", { row: String(row) })
        return r === undefined ? "" : r
    }

    // The docked panel's Rename… (16 S172): the window on that item with its Rename box open.
    function renameRow(row) {
        var r = selectRow(row)
        if (r !== "")
            return r
        r = act("rename", { row: String(row) })
        return r === undefined ? "" : r
    }

    // The docked panel's Edit Description… (16 S172, B-Q3 a): the window on that item with its
    // description ready to type.
    function describeRow(row) {
        var r = selectRow(row)
        if (r !== "")
            return r
        r = act("describe", { row: String(row) })
        return r === undefined ? "" : r
    }

    // Runs one of the window's declared actions (R2); kind is what the user used (01 S227).
    function act(id, args, kind) {
        return runAction("actionLibrary." + id, args, kind)
    }

    // The same by its full id (the item menu's and the buttons' rows carry it).
    function runAction(fullId, args, kind) {
        if (!_actions.length)
            return undefined
        return Commands.runOwn(_actions, String(fullId), args || {}, kind)
    }

    // ---- what the declared actions call (action_library_actions.js) -------------------------

    function focusList() {
        _list.forceActiveFocus()
    }

    function setFindText(text) {
        if (_find.text !== text)
            _find.text = text
    }

    function openRename(row) {
        if (_lib.selected !== row)
            _lib.select(row)
        _details.openRename()
    }

    function openDescription(row) {
        if (_lib.selected !== row)
            _lib.select(row)
        _details.openDescription()
    }

    // The item menu of a list row (16 S171), the row selected first (10 S43).
    function openItemMenu(row, item, x, y) {
        if (!row)
            return
        act("select", { row: String(row.key) }, "click")
        _itemMenu.openFor(_lib.menuJson(String(row.key), "window"), String(row.name), item, x, y)
    }

    // The kind of the control the Binding Flow Editor shows ("button", "axis", "hat"), "" when
    // it shows several, none, or a key, or is closed (16 S155; the panel's `control_input`).
    function _editorControlInput() {
        var editor = Helpers.windowOf("WindowBindingFlowEditor.qml")
        if (!editor || !editor.editor)
            return ""
        var j = _parse(editor.editor.libraryJson) || {}
        return String(j.control_input || "")
    }

    // 16 S170: a file put in the folder by hand shows when the window gets focus.
    onActiveChanged: if (active) _lib.reload()

    // ---- the action list (13 S118-S127, S179) ------------------------------------------------

    // The key its actions are declared under (window_tools.cpp reads it for the window calls).
    property string windowKey: "actionLibrary"
    property string _actions: ""

    Component.onCompleted: {
        _actions = Commands.openWindow(_win, _win.windowKey)
        Commands.defineActions(_actions, LibraryActions.list(_win))
        _lib.startFits(_editorControlInput())
    }

    onClosing: _closeActions()
    Component.onDestruction: _closeActions()

    function _closeActions() {
        if (!_actions.length)
            return
        var t = _actions
        _actions = ""
        Commands.closeWindow(t)
    }

    // C's shared file boxes over this window's element (16 S184-S187): the Open and Save boxes and
    // the one message of refused files; the import selects the last added row (Rust).
    FlowFileBoxes {
        id: _files
        backend: _lib
    }

    ActionLibraryItemMenu {
        id: _itemMenu
        run: function(id, args) { return _win.runAction(id, args, "menu-item") }
    }

    // A choice of small buttons with its label (Show, Level; picture G5-proposed-C2).
    component ChoiceRow: RowLayout {
        id: _choice
        property string label: ""
        property string part: ""
        property var choices: []
        property string current: ""
        spacing: Style.dp(4)
        Label {
            text: _choice.label
            font.pixelSize: Style.dp(12)
            color: Style.fgMuted
            // The owner's short word (Show, Level); a longer one is cut (09 S196).
            elide: Text.ElideRight
            Layout.maximumWidth: Style.dp(80)
        }
        Repeater {
            model: _choice.choices
            delegate: Button {
                required property var modelData
                objectName: "actionLibrary" + _choice.part + ":" + modelData[0]
                actionId: "actionLibrary.filter"
                text: modelData[1]
                checked: _choice.current === modelData[0]
                font.pixelSize: Style.dp(12)
                padding: Style.dp(4)
                onClicked: {
                    var args = {}
                    args[_choice.part.toLowerCase()] = modelData[0]
                    _win.act("filter", args, "button")
                }
            }
        }
    }

    readonly property var _fitsWords: ["any", "button", "axis", "hat"]

    // The details with How it flows on the left, the list with its filters on the right at its
    // own width (16 S152; picture G5-proposed-C2, user 2026-12-24, questions 63 and 64 c).
    RowLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(12)

        ActionLibraryDetails {
            id: _details
            Layout.fillWidth: true
            Layout.fillHeight: true
            lib: _lib
            row: _list.rowOf(_list.selected)
            run: function(id, args) { return _win.runAction(id, args, "button") }
        }

        // The list with its filters above it, the first row just under the title bar.
        ColumnLayout {
            id: _listColumn
            objectName: "actionLibraryListColumn"
            Layout.preferredWidth: Style.dp(460)
            // Its own width: the fill rows inside it must not make it share the details' room.
            Layout.fillWidth: false
            Layout.minimumWidth: Style.dp(420)
            Layout.fillHeight: true
            spacing: Style.dp(6)

            // Find, with Import Flow… at its right end (16 S152).
            RowLayout {
                id: _top
                objectName: "actionLibraryTop"
                Layout.fillWidth: true
                spacing: Style.dp(8)
                TextField {
                    id: _find
                    objectName: "actionLibraryFind"
                    property string actionId: "actionLibrary.filter"
                    Layout.fillWidth: true
                    placeholderText: "Find an action or a flow…"
                    selectByMouse: true
                    onTextEdited: _win.act("filter", { find: _find.text }, "typing")
                }
                Button {
                    objectName: "actionLibraryImport"
                    actionId: "actionLibrary.importFlow"
                    text: "Import Flow…"
                    onClicked: _win.act("importFlow", {}, "button")
                }
            }
            // Show and Level on one row.
            RowLayout {
                objectName: "actionLibraryFilterRow"
                Layout.fillWidth: true
                spacing: Style.dp(12)
                ChoiceRow {
                    label: "Show"
                    part: "Show"
                    choices: [["all", "All"], ["actions", "Actions"], ["flows", "Flows"]]
                    current: String(_win.listData.show || "all")
                }
                ChoiceRow {
                    label: "Level"
                    part: "Level"
                    choices: [["any", "Any"], ["simple", "Simple"], ["advanced", "Advanced"]]
                    current: String(_win.listData.level || "any")
                }
                Item { Layout.fillWidth: true }
            }
            // Fits under them at the full width.
            RowLayout {
                Layout.fillWidth: true
                spacing: Style.dp(4)
                Label {
                    text: "Fits"
                    font.pixelSize: Style.dp(12)
                    color: Style.fgMuted
                }
                ComboBox {
                    id: _fits
                    objectName: "actionLibraryFits"
                    property string actionId: "actionLibrary.filter"
                    Layout.fillWidth: true
                    model: ["any control", "a button", "an axis", "a hat"]
                    currentIndex: Math.max(0, _win._fitsWords.indexOf(String(_win.listData.fits || "any")))
                    onActivated: (index) => {
                        _win.act("filter", { fits: _win._fitsWords[index] }, "pick")
                        currentIndex = Qt.binding(function() {
                            return Math.max(0, _win._fitsWords.indexOf(String(_win.listData.fits || "any")))
                        })
                    }
                }
            }

            // The extra room above the list.
            Item {
                Layout.preferredHeight: Style.libraryDetailsGap - _listColumn.spacing
            }

            ActionLibraryList {
                id: _list
                Layout.fillWidth: true
                Layout.fillHeight: true
                listData: _win.listData
                lib: _lib
                act: function(id, args, kind) { return _win.act(id, args, kind) }
                openMenu: function(row, item, x, y) { _win.openItemMenu(row, item, x, y) }
            }
        }
    }

    // .gflow files dropped from Explorer anywhere on the window are imported (16 S187, S206).
    GflowDrop {
        anchors.fill: parent
        host: _files
    }

    // Rename… on the selected row (01 S135: F2 opens the Rename box).
    Shortcut {
        sequence: "F2"
        enabled: _win.active && !_details.renameField.open
        onActivated: {
            if (_lib.selected.length)
                _win.act("rename", { row: _lib.selected }, "shortcut")
        }
    }
}
