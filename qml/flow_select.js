// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The Binding Flow Editor's selection as the canvas reads it (16 S78, S82, S96; L15).
// The selection is Rust's (`selection_json` = {boxes: [id], leaders: [id], spine: {leader,
// index} | null, frames}, contract 2.4); a click or a drag on the canvas runs `select.*` (R2)
// and this file only reads the answer. Copied from rig_selection.js (isSelected) and written
// again for ids; rig_*.js is never imported.

function parse(json) {
    var s = json ? JSON.parse(json) : {}
    var out = { boxes: {}, leaders: {}, boxIds: s.boxes || [], leaderIds: s.leaders || [],
                spine: s.spine || null }
    for (var i = 0; i < out.boxIds.length; i++)
        out.boxes[out.boxIds[i]] = true
    for (var j = 0; j < out.leaderIds.length; j++)
        out.leaders[out.leaderIds[j]] = true
    return out
}

function hasBox(sel, id) {
    return !!(sel && sel.boxes[id])
}

function hasLeader(sel, id) {
    return !!(sel && sel.leaders[id])
}

// The selected spine's index on leader `id`, or -1 (Delete deletes it, 16 S82).
function spineOf(sel, id) {
    return sel && sel.spine && sel.spine.leader === id ? sel.spine.index : -1
}

// The boxes a drag on box `id` moves: the selection when the box is in it,
// else the box alone (it is selected on the press).
function moving(sel, id) {
    return hasBox(sel, id) ? sel.boxIds.slice() : [id]
}
