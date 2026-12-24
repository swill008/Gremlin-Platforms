// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's right panel, Action Library (16 S64, S153-S161, S171, S189, S201,
// S205; 13 S176): Open Library (top right), the Find box, the Show and Level rows, the line
// "Fits: <control> (a button)" that switches the filter off and on with one click, and the four
// groups (Plain actions, Built-in flows, Mine, Imported) with their rows, all from the editor's
// library_json, the same items the Action Library window lists. A click selects a row
// (flowEditor.library.select; the selection is this panel's, nothing saved changes), hovering
// shows the first sentence of what it does, (i) opens the Library window on that row
// (flowEditor.library.open), Enter inserts it (flowEditor.flow.insert), and a row dragged onto
// the chart is placed there by the chart's drop (the drag key of section 3). Right-click, the
// Menu key and Shift+F10 open the item menu (the rows the program gives for the panel, each
// running its declared id); Delete asks to delete a flow of Mine or Imported. The Mine heading's
// menu and drop take selected boxes and flows (Save as Flow, S205). While the profile is
// running the rows are greyed and can't be dragged (S94).
// Part of WindowBindingFlowEditor.qml (_libraryPanel); names it uses are the window's.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Menus
import Gremlin.Style
import "confirm.js" as Confirm
import "helpers.js" as Helpers

Item {
    id: _library

    // The drag key the chart's drop area takes (addendum section 3).
    readonly property string dragKey: "application/x-gremlin-flow-item"
    // The drag key of the chart's selected boxes (S205), taken by the Mine heading.
    readonly property string boxesKey: "application/x-gremlin-flow-selection"

    readonly property var data_: {
        try {
            return JSON.parse(String(_win.editor.libraryJson || "{}")) || {}
        } catch (e) {
            return {}
        }
    }
    readonly property var fits: data_.fits || ({ text: "", on: false })
    // This panel's serving of the item menu's runs (Duplicate to Mine, Rename, Delete, ...):
    // the program's Action Library rules, not remembering Show or Level (S158).
    readonly property alias lib: _lib
    // The item menu and the Mine heading's menu (for the tests and for C-UI's rows).
    readonly property alias itemMenu: _itemMenu
    readonly property alias mineMenu: _mineMenu
    // The selected row's key, and the groups folded or opened by the user (by group key,
    // first as the editor gives them: Plain actions closed at first, 16 S154).
    property string selectedRow: ""
    property var _open: ({})
    // The row key whose name is being typed over (Rename), and the last refusal shown.
    property string renaming: ""
    property string message: ""

    function _json(text) {
        try {
            return JSON.parse(String(text))
        } catch (e) {
            return null
        }
    }

    function _groupKey(group) {
        return String(group.key !== undefined ? group.key : String(group.title).replace(/\s*\(\d+\)\s*$/, ""))
    }

    function _isOpen(group) {
        var key = _groupKey(group)
        return _open[key] !== undefined ? _open[key] : !!group.open
    }

    function _rowKey(row) {
        return String(row.key !== undefined ? row.key : row.name)
    }

    function _firstSentence(text) {
        var m = /^[^.!?]*[.!?]/.exec(String(text || ""))
        return m ? m[0] : String(text || "")
    }

    // Every row of every group, in the order shown.
    function allRows() {
        var all = []
        var groups = data_.groups || []
        for (var g = 0; g < groups.length; g++)
            all = all.concat(groups[g].rows || [])
        return all
    }

    // The lines of the list: a heading per group, then (when open) a kind heading (Plain
    // actions only, 16 S156) before the first row under it, then the rows.
    readonly property var rows: {
        var out = []
        var groups = data_.groups || []
        for (var g = 0; g < groups.length; g++) {
            var open = _isOpen(groups[g])
            out.push({ kind: "group", text: String(groups[g].title), key: _groupKey(groups[g]), open: open,
                       takesBoxes: !!groups[g].takesBoxes, name: "", what: "", enabled: true })
            if (!open)
                continue
            var rows = groups[g].rows || []
            var lastHeading = ""
            for (var r = 0; r < rows.length; r++) {
                // A kind heading (Map to, Axis and Hat, ...) before the first row under it (16 S156).
                var heading = String(rows[r].heading || "")
                if (heading.length > 0 && heading !== lastHeading)
                    out.push({ kind: "heading", text: heading, name: "", key: "", open: false, what: "", enabled: true })
                lastHeading = heading
                out.push({ kind: "row", text: String(rows[r].name), name: String(rows[r].name), key: _rowKey(rows[r]),
                           open: false, what: String(rows[r].first || _firstSentence(rows[r].what_it_does)),
                           enabled: rows[r].enabled !== false, flow: rows[r].kind === "flow",
                           levelTag: String(rows[r].levelTag || ""), origin: String(rows[r].origin || ""),
                           takesBoxes: false })
            }
        }
        return out
    }

    // flowEditor.library.select: the row by its key or shown name (13 S176, S124; one name two
    // rows is bad_args naming the keys).
    function selectRow(name) {
        var row = Commands.matchRow(allRows(), name, function(r) { return String(r.name) },
                                    function(r) { return _rowKey(r) })
        _pick(row)
    }

    // The row with this key (a Save as Flow selects the new item, S178): selected, its group opened.
    function selectKey(key) {
        var all = allRows()
        for (var i = 0; i < all.length; i++) {
            if (_rowKey(all[i]) === String(key)) {
                _pick(all[i])
                return true
            }
        }
        return false
    }

    function _pick(row) {
        selectedRow = _rowKey(row)
        var groups = data_.groups || []
        var f = Object.assign({}, _open)
        for (var k = 0; k < groups.length; k++) {
            if ((groups[k].rows || []).indexOf(row) >= 0)
                f[_groupKey(groups[k])] = true
        }
        _open = f
        _list.forceActiveFocus()
    }

    // The row line of the selected row (or null).
    function _selectedLine() {
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].kind === "row" && rows[i].key === selectedRow)
                return rows[i]
        }
        return null
    }

    // Up and Down move the selection one row (16 S201; headings and group lines are skipped).
    function _step(by) {
        var lines = rows.filter(function(l) { return l.kind === "row" })
        if (!lines.length)
            return
        var at = -1
        for (var i = 0; i < lines.length; i++) {
            if (lines[i].key === selectedRow)
                at = i
        }
        var to = Math.max(0, Math.min(lines.length - 1, at < 0 ? (by > 0 ? 0 : lines.length - 1) : at + by))
        _win.act("library.select", { row: lines[to].key })
    }

    // What flow.insert is given for a row: a Plain action's shown name, a flow's key.
    function _itemOf(line) {
        return line.flow ? line.key : line.name
    }

    // ---- What the panel's declared actions run (flow_library_actions.js) ------------------

    // The panel's list follows what the program's Library says: asks the editor to give its
    // list again (a change made through this panel's own runs).
    function refresh() {
        if (typeof _win.editor.libraryView === "function")
            _win.editor.libraryView("", "")
    }

    // flowEditor.library.open (16 S161): the Library window, on `row` when given. A sentence is
    // a refusal.
    function openLibrary(row) {
        var main = Helpers.mainWindow()
        if (!main || typeof main.openActionLibrary !== "function")
            return "The Action Library can't be opened here."
        main.openActionLibrary(row === undefined || row === null ? "" : String(row))
        return ""
    }

    // The answer of one of the Action Library element's runs: its text ("" done, a sentence,
    // or JSON), then the list is given again.
    function _ran(text) {
        var t = String(text === undefined || text === null ? "" : text)
        refresh()
        return t
    }

    function duplicateToMine(row) {
        var t = _ran(_lib.duplicate(String(row)))
        var j = _json(t)
        if (j && j.key !== undefined)
            selectKey(String(j.key))
        return t
    }

    // Rename and Edit Description: the rule of "may this row be changed" is the program's; a
    // rename of nothing answers a refusal sentence for a built-in or a Plain action, and bad_args
    // (no name) for a flow that can be renamed.
    function _editRefusal(row) {
        var t = String(_lib.rename(String(row), "") || "")
        var j = _json(t)
        if (j && j.code === "bad_args")
            return ""
        return t
    }

    function _lineOf(row) {
        var hit = Commands.matchRow(allRows(), row, function(r) { return String(r.name) },
                                    function(r) { return _rowKey(r) })
        return _rowKey(hit)
    }

    // Rename on the row (B-Q3 a): with a name, renames; without, types over the row's name.
    function rename(row, name) {
        if (name !== undefined) {
            var t = _ran(_lib.rename(String(row), String(name)))
            return t
        }
        var key = _lineOf(row)
        var no = _editRefusal(key)
        if (no.length)
            return no
        _pick(allRows().filter(function(r) { return _rowKey(r) === key })[0])
        renaming = key
        return ""
    }

    // Edit Description: with a description, sets it; without, opens the Library window on the
    // row, where the description is typed (B-Q3 a).
    function describe(row, description) {
        if (description !== undefined)
            return _ran(_lib.describe(String(row), String(description)))
        var key = _lineOf(row)
        var no = _editRefusal(key)
        if (no.length)
            return no
        return openLibrary(key)
    }

    // Delete asks first (13 S123; 01 S140): the question is the program's, and the delete runs
    // when it is answered Yes. Answers a refusal sentence or {error, code} as they come.
    function askDelete(row) {
        var key = _lineOf(row)
        var asked = _lib.deleteQuestion(key)
        var q = _json(asked)
        if (!q || q.title === undefined)
            return String(asked || "")
        Confirm.ask(_library, {
            title: String(q.title),
            text: String(q.text || ""),
            action: String(q.yes || "Delete"),
            cancelText: String(q.no || "Cancel"),
            onAccept: function() {
                var t = _ran(_lib.deleteRow(key))
                message = t.length && !_json(t) ? t : ""
            }
        })
        return ""
    }

    function showInFolder(row) {
        return _ran(_lib.showInFolder(String(row)))
    }

    // ---- The item menu (16 S171): the rows menu_json gives for the panel -------------------

    // TEMP (TMP-1253): removed at the B1 merge, when LIBWIN's LibraryItemRow.qml and ActionLibraryItemMenu.qml land: this inline menu becomes
    // ActionLibraryItemMenu.qml (contract 2.1), fed by the same menu_json rows.
    function buildItemMenu(key) {
        var m = _json(_lib.menuJson(String(key), "panel"))
        if (!m || !m.rows)
            return null
        var line = null
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].kind === "row" && rows[i].key === String(key))
                line = rows[i]
        }
        var list = m.rows.map(function(r) {
            var id = String(r.actionId).replace(/^flowEditor\./, "")
            var args = id.indexOf("library.") === 0 ? { row: String(key) }
                                                    : { item: line ? _itemOf(line) : String(key) }
            return MenuModel.action(String(r.text), function() { _win.act(id, args) },
                                    r.enabled !== false,
                                    { shownOff: true, tip: String(r.reason || ""), actionId: String(r.actionId),
                                      danger: id === "library.delete" })
        })
        return MenuModel.menu("flow-library-item", "", list, [])
    }

    // The Mine heading's menu rows (16 S171, S177): Save as Flow... (greyed with the editor's
    // reason) and Import Flow..., each running its declared id from flow_make_actions.js.
    function mineMenuRows() {
        var why = String(_win.editor.saveFlowReason || "")
        return [
            MenuModel.action("Save as Flow…", function() { _win.act("flow.save", {}) }, why.length === 0,
                             { shownOff: true, tip: why, actionId: "flowEditor.flow.save" }),
            MenuModel.action("Import Flow…", function() { _win.act("flow.import", {}) }, true,
                             { actionId: "flowEditor.flow.import" })
        ]
    }

    function openItemMenu(key, item, x, y) {
        _itemMenu.row = String(key)
        _itemMenu.openAt(item, x, y)
    }

    // The Menu key and Shift+F10 (16 S201): the menu of the selected row, beside its line.
    function openSelectedMenu() {
        var line = _selectedLine()
        if (!line)
            return
        for (var i = 0; i < rows.length; i++) {
            if (rows[i] === line) {
                var it = _list.itemAtIndex(i)
                openItemMenu(line.key, it ? it : _list, it ? Style.dp(40) : 0, it ? it.height : 0)
                return
            }
        }
    }

    ActionLibrary {
        id: _lib
        remember: false
    }

    ContextMenu {
        id: _itemMenu
        objectName: "flowLibraryItemMenu"
        property string row: ""
        build: function() { return _library.buildItemMenu(_itemMenu.row) }
    }

    ContextMenu {
        id: _mineMenu
        objectName: "flowLibraryMineMenu"
        build: function() { return MenuModel.menu("flow-library-mine", "", _library.mineMenuRows(), []) }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(8)
        spacing: Style.dp(6)

        RowLayout {
            Layout.fillWidth: true
            Item { Layout.fillWidth: true }
            Button {
                id: _openLibrary
                objectName: "flowLibraryOpen"
                property string actionId: "flowEditor.library.open"
                text: "Open Library"
                font.pixelSize: Style.dp(11)
                onClicked: _win.act("library.open", {})
            }
        }

        TextField {
            id: _find
            objectName: "flowLibraryFind"
            property string actionId: "flowEditor.library.filter"
            Layout.fillWidth: true
            placeholderText: "Find an action or a flow…"
            selectByMouse: true
            onTextEdited: _findTimer.restart()
            Timer {
                id: _findTimer
                interval: 150
                onTriggered: _win.act("library.filter", { find: _find.text })
            }
        }

        // Show (16 S152): the rows the list lists, kept by neither the panel nor the window.
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(4)
            Label {
                text: "Show:"
                font.pixelSize: Style.dp(11)
                color: Style.fgMuted
            }
            Repeater {
                model: [["All", "all"], ["Actions", "actions"], ["Flows", "flows"]]
                Button {
                    required property var modelData
                    property string actionId: "flowEditor.library.filter"
                    objectName: "flowLibraryShow_" + modelData[1]
                    text: modelData[0]
                    flat: String(_library.data_.show || "all") !== modelData[1]
                    highlighted: String(_library.data_.show || "all") === modelData[1]
                    font.pixelSize: Style.dp(11)
                    onClicked: _win.act("library.filter", { show: modelData[1] })
                }
            }
            Item { Layout.fillWidth: true }
        }

        // Level (16 S152, S168): narrows the flows only.
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(4)
            Label {
                text: "Level:"
                font.pixelSize: Style.dp(11)
                color: Style.fgMuted
            }
            Repeater {
                model: [["Any", "any"], ["Simple", "simple"], ["Advanced", "advanced"]]
                Button {
                    required property var modelData
                    property string actionId: "flowEditor.library.filter"
                    objectName: "flowLibraryLevel_" + modelData[1]
                    text: modelData[0]
                    flat: String(_library.data_.level || "any") !== modelData[1]
                    highlighted: String(_library.data_.level || "any") === modelData[1]
                    font.pixelSize: Style.dp(11)
                    onClicked: _win.act("library.filter", { level: modelData[1] })
                }
            }
            Item { Layout.fillWidth: true }
        }

        // Fits (16 S159, S160): a click switches it off ("Fits: any control"), a second click
        // follows the picked control again.
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: _fitsText.implicitHeight + Style.dp(8)
            radius: Style.dp(3)
            color: _fitsArea.containsMouse ? Style.bgHover : Style.bgRaised
            border.color: Style.line
            border.width: 1
            visible: String(_library.fits.text || "").length > 0
            Label {
                id: _fitsText
                objectName: "flowLibraryFits"
                anchors.verticalCenter: parent.verticalCenter
                x: Style.dp(6)
                width: parent.width - Style.dp(12)
                text: String(_library.fits.text || "")
                elide: Text.ElideRight
                font.pixelSize: Style.dp(11)
                color: _library.fits.on ? Style.fg : Style.fgMuted
            }
            MouseArea {
                id: _fitsArea
                property string actionId: "flowEditor.library.filter"
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: _win.act("library.filter", { fits: _library.fits.on ? "any" : "control" })
                ToolTip.visible: containsMouse
                ToolTip.text: _library.fits.on ? "Show every action"
                                               : "Show only what fits the picked control"
            }
        }

        ListView {
            id: _list
            objectName: "flowLibraryList"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: _library.rows
            ScrollBar.vertical: ScrollBar {}
            activeFocusOnTab: true
            // Enter on the selected row inserts it at the shown control (16 S189).
            Keys.onReturnPressed: _insertSelected()
            Keys.onEnterPressed: _insertSelected()
            Keys.onUpPressed: _library._step(-1)
            Keys.onDownPressed: _library._step(1)
            // Delete asks to delete a flow of Mine or Imported (16 S201; it answers for the others).
            Keys.onDeletePressed: {
                var line = _library._selectedLine()
                if (line && line.flow)
                    _win.act("library.delete", { row: line.key }, "shortcut")
            }
            Keys.onPressed: (event) => {
                if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
                    _library.openSelectedMenu()
                    event.accepted = true
                }
            }
            function _insertSelected() {
                var line = _library._selectedLine()
                if (line)
                    _win.act("flow.insert", { item: _library._itemOf(line) }, "shortcut")
            }

            // TEMP (TMP-1253): removed at the B1 merge, when LIBWIN's LibraryItemRow.qml and ActionLibraryItemMenu.qml land: this inline row drawing
            // becomes LibraryItemRow.qml (contract 2.1: one row for the window and the panel).
            delegate: Item {
                id: _row
                required property var modelData
                width: ListView.view.width
                height: Style.dp(26)
                readonly property bool isGroup: modelData.kind === "group"
                readonly property bool isHeading: modelData.kind === "heading"
                readonly property bool isRow: !isGroup && !isHeading
                readonly property bool picked: isRow && modelData.key === _library.selectedRow
                readonly property real tagWidth: isRow && modelData.levelTag.length ? Style.dp(64) : 0

                Rectangle {
                    anchors.fill: parent
                    radius: Style.dp(3)
                    color: _row.picked ? Style.bgSelected
                           : (_rowArea.containsMouse || _groupArea.containsMouse ? Style.bgHover : Style.clear)
                    border.color: _mineDrop.containsDrag ? Style.accent : Style.clear
                    border.width: 1
                }
                // The drag handle (16 S157): rows are dragged by their whole line, the dots show it.
                Label {
                    visible: _row.isRow
                    x: Style.dp(8)
                    anchors.verticalCenter: parent.verticalCenter
                    text: "\u283F"
                    font.pixelSize: Style.dp(12)
                    color: Style.fgMuted
                }
                Label {
                    id: _nameLabel
                    objectName: "flowLibraryRow"
                    // Read by the window.read of the control API (S116): the picked row.
                    readonly property bool selected: _row.picked
                    x: _row.isGroup ? Style.dp(4) : (_row.isHeading ? Style.dp(12) : Style.dp(24))
                    width: parent.width - x - Style.dp(6) - (_row.isRow ? _row.tagWidth + Style.dp(26) : 0)
                    anchors.verticalCenter: parent.verticalCenter
                    text: (_row.isGroup ? (_row.modelData.open ? "\u25BE " : "\u25B8 ") : "") + _row.modelData.text
                    elide: Text.ElideRight
                    font.pixelSize: Style.dp(12)
                    font.bold: _row.isGroup || _row.isHeading
                    visible: !_rename.open
                    color: _row.isHeading ? Style.fgMuted : (_row.modelData.enabled ? Style.fg : Style.fgDisabled)
                }
                // Rename on the row (16 S172; B-Q3 a).
                RenameField {
                    id: _rename
                    objectName: "flowLibraryRename"
                    x: _nameLabel.x
                    width: _nameLabel.width
                    anchors.verticalCenter: parent.verticalCenter
                    name: _row.modelData.name
                    // Opened by the panel's `renaming` (not bound: the box closes itself).
                    Connections {
                        target: _library
                        function onRenamingChanged() {
                            if (_row.isRow && _library.renaming === _row.modelData.key)
                                _rename.start()
                        }
                    }
                    onRenamed: (newName) => _win.act("library.rename", { row: _row.modelData.key, name: newName })
                    onEnded: if (_library.renaming === _row.modelData.key) _library.renaming = ""
                }
                // The level tag of a flow (Simple, Advanced; 16 S154).
                Label {
                    visible: _row.isRow && _row.tagWidth > 0
                    anchors.verticalCenter: parent.verticalCenter
                    x: parent.width - Style.dp(26) - width - Style.dp(4)
                    text: String(_row.modelData.levelTag || "")
                    font.pixelSize: Style.dp(10)
                    color: _row.modelData.levelTag === "Advanced" ? Style.warn : Style.okText
                }
                // The dragged copy (Drag.Internal, no system drag): the chart's DropArea takes the
                // drag key and reads the row's shown name from the dragged item's `flowItem`
                // (EDCANVAS's dragName). While it is dragged it is drawn over the whole window,
                // not clipped to this list; the release drops it.
                Item {
                    id: _ghost
                    property string flowItem: _row.modelData.name
                    z: 1000
                    width: _row.width
                    height: _row.height
                    Drag.active: _rowArea.drag.active
                    Drag.dragType: Drag.Internal
                    Drag.keys: [_library.dragKey]
                    Drag.hotSpot.x: Style.dp(12)
                    Drag.hotSpot.y: height / 2
                    Rectangle {
                        anchors.fill: parent
                        visible: _rowArea.drag.active
                        radius: Style.dp(3)
                        color: Style.bgRaised
                        border.color: Style.accent
                        opacity: 0.85
                        Label {
                            x: Style.dp(8)
                            width: parent.width - Style.dp(16)
                            anchors.verticalCenter: parent.verticalCenter
                            text: _row.modelData.text
                            elide: Text.ElideRight
                            font.pixelSize: Style.dp(12)
                            color: Style.fg
                        }
                    }
                }
                MouseArea {
                    id: _groupArea
                    property string noAction: "Only folds or unfolds the group."
                    anchors.fill: parent
                    visible: _row.isGroup
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: (mouse) => {
                        if (mouse.button === Qt.RightButton) {
                            if (_row.modelData.key === "mine" && _library.mineMenuRows().length > 0)
                                _mineMenu.openAt(_row, mouse.x, mouse.y)
                            return
                        }
                        var f = Object.assign({}, _library._open)
                        f[_row.modelData.key] = !_row.modelData.open
                        _library._open = f
                    }
                }
                // Selected boxes dropped on the Mine heading are kept as a flow (16 S205): Save as
                // Flow opens with the name filled. The drag is the chart's (group D).
                DropArea {
                    id: _mineDrop
                    anchors.fill: parent
                    enabled: _row.isGroup && _row.modelData.takesBoxes
                    keys: [_library.boxesKey]
                    onDropped: (drop) => {
                        drop.accept()
                        _win.act("flow.save", {})
                    }
                }
                MouseArea {
                    id: _rowArea
                    property string actionId: "flowEditor.library.select"
                    anchors.fill: parent
                    anchors.rightMargin: Style.dp(26)
                    visible: _row.isRow
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    // A greyed row still shows its card and can be picked to read (16 S92);
                    // only its drag stops (S94).
                    drag.target: _win.editor.running || !_row.modelData.enabled ? null : _ghost
                    drag.threshold: Style.dp(6)
                    onClicked: (mouse) => {
                        _win.act("library.select", { row: _row.modelData.key })
                        if (mouse.button === Qt.RightButton)
                            _library.openItemMenu(_row.modelData.key, _row, mouse.x, mouse.y)
                    }
                    drag.onActiveChanged: {
                        if (!drag.active)
                            return
                        var p = _ghost.mapToItem(_win.contentItem, 0, 0)
                        _ghost.parent = _win.contentItem
                        _ghost.x = p.x
                        _ghost.y = p.y
                    }
                    onReleased: {
                        if (_ghost.Drag.active)
                            _ghost.Drag.drop()
                        _putGhostBack()
                    }
                    onCanceled: _putGhostBack()
                    function _putGhostBack() {
                        _ghost.parent = _row
                        _ghost.x = 0
                        _ghost.y = 0
                    }
                    ToolTip.visible: containsMouse && !drag.active && _row.modelData.what.length > 0
                    ToolTip.text: _row.modelData.what
                }
                // (i): more in the Action Library (16 S161): opens the window on this row.
                MouseArea {
                    id: _infoArea
                    objectName: "flowLibraryInfo"
                    property string actionId: "flowEditor.library.open"
                    x: parent.width - Style.dp(24)
                    width: Style.dp(22)
                    height: parent.height
                    visible: _row.isRow
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: _win.act("library.open", { row: _row.modelData.key })
                    Label {
                        anchors.centerIn: parent
                        text: "\u24D8"
                        font.pixelSize: Style.dp(14)
                        color: _infoArea.containsMouse ? Style.fg : Style.fgMuted
                    }
                    ToolTip.visible: containsMouse
                    ToolTip.text: "More in the Action Library"
                }
            }
        }

        // The last refusal of a run made here (a Rename or a Delete the program refused).
        Label {
            Layout.fillWidth: true
            objectName: "flowLibraryMessage"
            visible: text.length > 0
            text: _library.message
            wrapMode: Text.WordWrap
            font.pixelSize: Style.dp(11)
            color: Style.dangerText
        }

        // The foot line (16 S157).
        Label {
            objectName: "flowLibraryFoot"
            Layout.fillWidth: true
            text: "Drag a row onto the chart or onto a control's box. (i): more in the Action Library."
            wrapMode: Text.WordWrap
            font.pixelSize: Style.dp(11)
            color: Style.fgMuted
        }
    }

    // The .gflow drop over the whole panel (S185, S205), after the ColumnLayout so it is above the list.
    GflowDrop { anchors.fill: parent; host: _win.makeFlows.files }
}
