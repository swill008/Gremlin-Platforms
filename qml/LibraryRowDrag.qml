// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// An Action Library row's drag source (16 S202, D-Q3 a): one system drag (Drag.Automatic)
// for every library row, in the docked panel and in the Action Library window, carrying the
// row under the program's own data type (library_drag.js). Its picture is the row, grabbed when
// the press starts. A drop runs the declared id of the place it lands on (13 S180); the drop
// targets read the payload only, never this item (a system drag reaches other windows).
//
//   LibraryRowDrag { id: _rowDrag; row: modelData; picture: _row; active: _rowArea.drag.active
//                    enabled: modelData.enabled }
//   MouseArea { id: _rowArea; drag.target: _rowDrag.enabled ? _rowDrag : null
//               onPressed: _rowDrag.grab() }

import QtQuick

import Gremlin.Style
import "library_drag.js" as LibraryDrag

Item {
    id: _drag

    objectName: "libraryRowDrag"

    // The row's JSON (B's rows: key, name, kind, fits; a stage 1 Plain row: name, tag).
    property var row: null
    // What the drag shows: the row as drawn.
    property Item picture: null
    // The handle's drag is under way (its MouseArea's drag.active).
    property bool active: false

    readonly property var payload: LibraryDrag.payload(row)

    width: picture ? picture.width : 0
    height: picture ? picture.height : 0

    // While the profile is running the rows are greyed and can't be dragged (16 S199).
    Drag.active: active && enabled
    Drag.dragType: Drag.Automatic
    Drag.supportedActions: Qt.CopyAction
    Drag.proposedAction: Qt.CopyAction
    Drag.keys: [LibraryDrag.MIME]
    Drag.mimeData: LibraryDrag.mime(row)
    Drag.hotSpot.x: Style.dp(12)
    Drag.hotSpot.y: height / 2
    // A system drag leaves the item where the handle moved it: back to the row.
    Drag.onDragFinished: {
        x = 0
        y = 0
    }

    // The picture, before the drag starts (a press on the handle).
    function grab() {
        if (!picture)
            return
        picture.grabToImage(function(result) { _drag.Drag.imageSource = result.url })
    }
}
