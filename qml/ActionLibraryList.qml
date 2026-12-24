// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style
import "library_drag.js" as LibraryDrag
import "helpers.js" as Helpers

// The Action Library window's list (16 S154, S201): the four folding groups with their counts
// (Plain actions closed at first, the others open; the folding is the Rust rules') and a
// LibraryItemRow for each item. A click selects (actionLibrary.select), a right-click selects
// and opens the item menu, and from the keyboard the arrows move the selection, the Menu key and
// Shift+F10 open the selected row's menu (as 10 S43) and Delete asks to delete a Mine or
// Imported item (16 S174). Every word is the element's list_json; the window's act(id, args)
// runs the declared actions.
FocusScope {
    id: _list
    objectName: "actionLibraryList"

    // The window's list_json, parsed.
    property var listData: ({})
    // function(id, args, kind): the window runs one of its declared actions (short id).
    property var act: null
    // function(row, item, x, y): the window opens the item menu of `row` (its list row object).
    property var openMenu: null
    // The window's ActionLibrary element (folding a group is the rules', not an action).
    property var lib: null
    readonly property string selected: String(listData.selected || "")
    readonly property alias view: _view

    // The groups and the shown rows, flat: a heading line per group, then its rows when open.
    readonly property var lines: {
        var out = []
        var groups = listData.groups || []
        for (var g = 0; g < groups.length; g++) {
            var group = groups[g]
            out.push({ kind: "group", key: String(group.key), text: String(group.title), open: !!group.open,
                       takesBoxes: !!group.takesBoxes })
            if (!group.open)
                continue
            var rows = group.rows || []
            for (var r = 0; r < rows.length; r++)
                out.push({ kind: "row", key: String(rows[r].key), text: String(rows[r].name), row: rows[r] })
        }
        return out
    }

    // The shown item rows in order (what the arrows move over).
    readonly property var itemRows: lines.filter(function(l) { return l.kind === "row" })

    function _run(id, args, kind) {
        return typeof act === "function" ? act(id, args, kind) : undefined
    }

    function _indexOfSelected() {
        for (var i = 0; i < itemRows.length; i++) {
            if (itemRows[i].key === selected)
                return i
        }
        return -1
    }

    function rowOf(key) {
        for (var i = 0; i < itemRows.length; i++) {
            if (itemRows[i].key === key)
                return itemRows[i].row
        }
        return null
    }

    // The arrows (16 S201): the next or the previous shown row.
    function step(by) {
        if (!itemRows.length)
            return
        var at = _indexOfSelected()
        var next = at < 0 ? (by > 0 ? 0 : itemRows.length - 1)
                          : Math.max(0, Math.min(itemRows.length - 1, at + by))
        _run("select", { row: itemRows[next].key }, "shortcut")
        _showSelected()
    }

    function _showSelected() {
        for (var i = 0; i < lines.length; i++) {
            if (lines[i].kind === "row" && lines[i].key === selected) {
                _view.positionViewAtIndex(i, ListView.Contain)
                return
            }
        }
    }

    // The Menu key and Shift+F10 (as 10 S43): the selected row's menu, under the row.
    function openSelectedMenu() {
        var row = rowOf(selected)
        if (!row || typeof openMenu !== "function")
            return
        for (var i = 0; i < lines.length; i++) {
            if (lines[i].kind === "row" && lines[i].key === selected) {
                var item = _view.itemAtIndex(i)
                if (item)
                    openMenu(row, item, Style.dp(24), item.height)
                return
            }
        }
    }

    // Delete (16 S201, S174): asks to delete a Mine or Imported item; other rows ignore it.
    function deleteSelected() {
        var row = rowOf(selected)
        if (row && (row.origin === "mine" || row.origin === "imported"))
            _run("delete", { row: selected }, "shortcut")
    }

    Keys.onUpPressed: step(-1)
    Keys.onDownPressed: step(1)
    Keys.onDeletePressed: deleteSelected()
    Keys.onPressed: (event) => {
        if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
            openSelectedMenu()
            event.accepted = true
        }
    }

    ListView {
        id: _view
        objectName: "actionLibraryListView"
        anchors.fill: parent
        clip: true
        focus: true
        // The arrows are the list's own (they select through the action), not the view's.
        keyNavigationEnabled: false
        boundsBehavior: Flickable.StopAtBounds
        model: _list.lines
        ScrollBar.vertical: ScrollBar {}

        delegate: Item {
            id: _line
            required property var modelData
            width: ListView.view.width
            height: Style.dp(26)

            // A group heading: a click folds or unfolds it.
            Item {
                anchors.fill: parent
                visible: _line.modelData.kind === "group"
                Label {
                    objectName: "actionLibraryGroup"
                    x: Style.dp(4)
                    width: parent.width - Style.dp(8)
                    anchors.verticalCenter: parent.verticalCenter
                    text: (_line.modelData.open ? "\u25BE " : "\u25B8 ") + _line.modelData.text
                    elide: Text.ElideRight
                    font.pixelSize: Style.dp(12)
                    font.bold: true
                    color: Style.fg
                }
                MouseArea {
                    objectName: "actionLibraryGroupArea"
                    property string noAction: "Only folds or unfolds the group."
                    anchors.fill: parent
                    enabled: _line.modelData.kind === "group"
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        _list.forceActiveFocus()
                        if (_list.lib)
                            _list.lib.toggleGroup(_line.modelData.key)
                    }
                }
                // The selected boxes dragged off the Binding Flow Editor's chart (FlowSelectionDrag,
                // 16 S205): only Mine's heading takes them (takesBoxes); the drop runs the editor's
                // declared flowEditor.flow.save with no name (C: Save as Flow opens, Name filled).
                DropArea {
                    objectName: "actionLibraryMineDrop"
                    anchors.fill: parent
                    keys: [LibraryDrag.SELECTION_MIME]
                    enabled: _line.modelData.kind === "group" && !!_line.modelData.takesBoxes
                    onEntered: (drag) => { drag.accepted = LibraryDrag.readSelection(drag) !== null }
                    onDropped: (drop) => {
                        if (LibraryDrag.readSelection(drop) === null)
                            return
                        drop.accept(Qt.CopyAction)
                        Qt.callLater(function() {
                            var editor = Helpers.windowOf("WindowBindingFlowEditor.qml")
                            if (editor && typeof editor.act === "function")
                                editor.act("flow.save", {}, "drop")
                        })
                    }
                }
            }

            LibraryItemRow {
                id: _item
                anchors.fill: parent
                anchors.leftMargin: Style.dp(12)
                visible: _line.modelData.kind === "row"
                readonly property var row: _line.modelData.row || ({})
                name: _line.modelData.text
                tag: String(row.tag || "")
                tip: String(row.first || "")
                selected: _line.modelData.key === _list.selected
                usable: row.enabled !== false
                selectActionId: "actionLibrary.select"
                dragRow: row
                onClicked: {
                    _list.forceActiveFocus()
                    _list._run("select", { row: _line.modelData.key }, "click")
                }
                onMenuRequested: (mx, my) => {
                    if (typeof _list.openMenu === "function")
                        _list.openMenu(_item.row, _item, mx, my)
                }
            }
        }
    }
}
