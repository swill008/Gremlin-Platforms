// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// A binding page row's drop for Action Library items (16 S145, S146, S147, S207; contract D 3.8):
// an item dragged from the panel or the Action Library window (LibraryRowDrag.qml, the data type
// of library_drag.js) onto an input row. The row takes it only when the item fits the row's
// input (`fits` holds layout.rowInput(index): "button", "axis" or "hat") and the profile is not
// running; otherwise it refuses and the OS draws the no-drop cursor. A drop asks the page to run
// its declared <page>.row.insertItem {row, item} (libraryItemDropped), which opens the Binding
// Flow Editor at that control and inserts the item (flow_insert_open.js). The row's own reorder
// drag (ControlTree's DropArea, its own key) is not touched.
//
//   RowLibraryDrop { row: _row; tree: _tree }       (inside the row delegate)

import QtQuick

import Gremlin.Style
import "library_drag.js" as LibraryDrag

DropArea {
    id: _drop

    objectName: "rowLibraryDrop"

    // The row delegate (key, rowKind, index) and the ControlTree it is in.
    property Item row: null
    property Item tree: null

    // An input row of a page that can be edited now: not a group or feedback row, not read-only,
    // and the profile not running (`locked`, S147).
    readonly property bool takes: !!row && !!tree && row.rowKind === "parent" && !tree.locked && !tree.readOnly

    // Whether the payload of `event` fits this row (S146); no payload of ours, no fit.
    function fits(event) {
        if (!takes)
            return false
        var p = LibraryDrag.read(event)
        if (!p || !tree.layout || typeof tree.layout.rowInput !== "function")
            return false
        return LibraryDrag.fitsInput(p, String(tree.layout.rowInput(row.index)))
    }

    anchors.fill: parent
    anchors.bottomMargin: row ? row.rowGap : 0
    keys: [LibraryDrag.MIME]
    z: 5

    // What the last drag over the row said (a DropArea's `drag` has no data to ask again).
    property bool _fitting: false

    // A drag over the row: it is taken only where the item fits (the OS draws the no-drop cursor
    // otherwise, S146).
    function over(drag) {
        _fitting = _drop.fits(drag)
        drag.accepted = _fitting
    }

    // A drop on the row: the tree is told the row and the item's key, once the drop is over (the
    // insert rebuilds the list). Answers whether it was taken.
    function take(drop) {
        var ok = _drop.fits(drop)
        _fitting = false
        if (!ok)
            return false
        drop.accept(Qt.CopyAction)
        var key = row.key
        var item = LibraryDrag.item(drop)
        Qt.callLater(function() { tree.libraryItemDropped(key, item) })
        return true
    }

    onEntered: (drag) => _drop.over(drag)
    onPositionChanged: (drag) => _drop.over(drag)
    onExited: _fitting = false
    onDropped: (drop) => _drop.take(drop)

    // The row a drop would land on.
    Rectangle {
        objectName: "rowLibraryDropLine"
        anchors.fill: parent
        visible: _drop.containsDrag && _drop._fitting
        color: "transparent"
        border.color: Style.accent
        border.width: Style.dp(2)
        radius: Style.dp(3)
    }
}
