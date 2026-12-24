// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The Binding Flow Editor's selection as the canvas reads it (16 S78, S82, S96).
// The selection is Rust's (`selection_json` = {boxes: [id], connections: [id]});
// a click or a drag on the canvas runs `select.*` (R2) and this file only reads
// the answer. Copied from rig_selection.js (isSelected) and written again for
// ids; rig_*.js is never imported.

function parse(json) {
    var s = json ? JSON.parse(json) : {}
    var out = { boxes: {}, connections: {}, boxIds: s.boxes || [], connectionIds: s.connections || [] }
    for (var i = 0; i < out.boxIds.length; i++)
        out.boxes[out.boxIds[i]] = true
    for (var j = 0; j < out.connectionIds.length; j++)
        out.connections[out.connectionIds[j]] = true
    return out
}

function hasBox(sel, id) {
    return !!(sel && sel.boxes[id])
}

function hasConnection(sel, id) {
    return !!(sel && sel.connections[id])
}

// The boxes a drag on box `id` moves: the selection when the box is in it,
// else the box alone (it is selected on the press).
function moving(sel, id) {
    return hasBox(sel, id) ? sel.boxIds.slice() : [id]
}
