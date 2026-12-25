// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The drag source of the selected boxes (16 S205, contract D 3.8): the selected boxes, taken off
// the chart, as one system drag like the library row's (LibraryRowDrag.qml; D-Q3 a), carrying
// the ids under the program's own data type (library_drag.js SELECTION_MIME). The drop targets
// are the Mine headings of the panel and of the Action Library window; what a drop runs is
// C's saveAsFlow(true) (Save as Flow opens with Name filled), which reads the editor's selection,
// never this payload. FlowCanvas.qml places it and starts it (start(ids)) when a box move leaves
// the chart; the canvas leaves its own drag state before, so no box moves.
//
//   FlowSelectionDrag { id: _selectionDrag }        _selectionDrag.start(selection.boxIds)

import QtQuick

import "library_drag.js" as LibraryDrag

Item {
    id: _drag

    objectName: "flowSelectionDrag"

    // The boxes the drag carries (their ids), as the editor's selection named them when it started.
    property var ids: []
    // The drag is under way.
    property bool active: false
    // True: the OS's own drag, which other windows see (a program's drop target in the Library
    // window). False: Qt's drag inside this window only (the pin tests; a system drag can't be
    // driven offscreen).
    property bool system: true

    readonly property var payload: ({ boxes: ids.slice() })

    width: 1
    height: 1
    visible: false

    Drag.active: active && ids.length > 0
    Drag.dragType: system ? Drag.Automatic : Drag.Internal
    Drag.supportedActions: Qt.CopyAction
    Drag.proposedAction: Qt.CopyAction
    Drag.keys: [LibraryDrag.SELECTION_MIME]
    Drag.mimeData: LibraryDrag.selectionMime(ids)
    Drag.onDragFinished: _drag.active = false

    // Starts the drag for these boxes; nothing selected starts none.
    function start(boxIds) {
        if (!boxIds || boxIds.length === 0)
            return false
        ids = boxIds.slice()
        active = true
        return true
    }

    // Ends it (Esc, or the canvas lost it).
    function stop() {
        active = false
    }
}
