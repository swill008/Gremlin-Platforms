// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The Action Library row's drag (16 S202, D-Q3 a): one system drag for every library row,
// inside a window and between windows, carrying the row as a data type only this program
// reads. The payload is the row's key in its one text form (`plain:<tag>`, `builtIn:<n>`,
// `file:<file name>`), its shown name, its kind and what it fits (contract D 3.8). A drop
// runs the declared id of the place it lands on with the key as `item` (13 S180).
//
//   Drag.mimeData: LibraryDrag.mime(row)        (LibraryRowDrag.qml)
//   var p = LibraryDrag.read(drag)              (a DropArea's entered / dropped event)

var MIME = "application/x-gremlin-library-item"

// The payload of a library row: B's rows carry `key`, `kind` and `fits`; a stage 1 Plain row
// carries its `tag` only.
function payload(row) {
    var r = row || {}
    var key = r.key ? String(r.key) : (r.tag ? "plain:" + r.tag : String(r.name || ""))
    return {
        key: key,
        name: String(r.name || ""),
        kind: r.kind ? String(r.kind) : "plain",
        fits: (r.fits || []).slice()
    }
}

// The drag's mime data: the payload as JSON under the program's own type.
function mime(row) {
    var m = {}
    m[MIME] = JSON.stringify(payload(row))
    return m
}

// The payload a drag or drop event carries; null when it carries none of ours.
function read(event) {
    if (!event)
        return null
    var text = ""
    try {
        if (event.hasFormat && !event.hasFormat(MIME))
            return null
        text = event.getDataAsString ? String(event.getDataAsString(MIME) || "") : ""
    } catch (e) {
        return null
    }
    if (!text.length)
        return null
    try {
        var p = JSON.parse(text)
        return p && typeof p.key === "string" ? p : null
    } catch (e) {
        return null
    }
}

// What a drop names for flow.insert's `item`: the key (one row, even when names are shared).
function item(event) {
    var p = read(event)
    return p ? p.key : ""
}

// Whether the payload fits a control that passes `input` ("button", "axis", "hat"; 16 S146).
function fitsInput(p, input) {
    return !!p && (p.fits || []).indexOf(input) >= 0
}

// The selected boxes' drag off the chart (16 S205, FlowSelectionDrag.qml): its own data type, with
// the editor's selection as JSON `{boxes: [ids]}`. The drop (B's Mine heading, C's saveAsFlow)
// reads nothing from it: the editor's own selection is what Save as Flow saves.
var SELECTION_MIME = "application/x-gremlin-flow-selection"

function selectionMime(ids) {
    var m = {}
    m[SELECTION_MIME] = JSON.stringify({ boxes: (ids || []).slice() })
    return m
}

// The ids a drag or drop event carries under SELECTION_MIME; null when it carries none.
function readSelection(event) {
    if (!event)
        return null
    try {
        if (event.hasFormat && !event.hasFormat(SELECTION_MIME))
            return null
        var text = event.getDataAsString ? String(event.getDataAsString(SELECTION_MIME) || "") : ""
        var p = text.length ? JSON.parse(text) : null
        return p && Array.isArray(p.boxes) ? p.boxes : null
    } catch (e) {
        return null
    }
}
