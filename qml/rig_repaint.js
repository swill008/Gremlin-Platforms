// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Drawing again only what a drag moves.
// Code-behind for VkbRigEditor.qml (imported without .pragma library): it
// uses the editor's ids, properties and functions directly, and each
// function here has a forwarder of the same name in the editor.

// A drag step: only the dragged items (the selection, and drawings drawn
// around them) are drawn again. Tables and their packs move other items
// too: those still redraw everything. Letting go makes an undo step,
// which redraws everything anyway.
function repaintForDrag() {
    if (dragKind === "tablecell")
        return repaint()
    var ids = (selectedIds || []).slice()
    if (selectedId && ids.indexOf(selectedId) < 0)
        ids.push(selectedId)
    var set = {}
    for (var i = 0; i < ids.length; i++) {
        var n = nodeAt(ids[i])
        if (!n || isTable(n) || tablePackOf(n))
            return repaint()
        set[n.id] = true
        // Chips on a picture's snap points follow it (P6a).
        var socks = socketChipIds(n)
        for (var si = 0; si < socks.length; si++)
            set[socks[si]] = true
    }
    var list = nodes || []
    for (var j = 0; j < list.length; j++) {
        var around = list[j].around || []
        for (var k = 0; k < around.length; k++) {
            if (set[around[k]]) {
                set[list[j].id] = true
                break
            }
        }
    }
    var same = Object.keys(set).length === Object.keys(liveIds || {}).length
    for (var key in set) {
        if (!(liveIds || {})[key])
            same = false
    }
    liveTick++
    if (!same) {
        liveIds = set
        liveLeaderIds = _leadersOn(set)
        paintLeaders()  // once: the still canvas leaves them out now
    } else if (_liveLines) {
        _liveLines.requestPaint()
    }
}

// The dragged items and those with a leader ending on one of them.
function _leadersOn(set) {
    var out = {}
    for (var key in set)
        out[key] = true
    var list = nodes || []
    for (var i = 0; i < list.length; i++) {
        var n = list[i]
        if (out[n.id] || isDraw(n))
            continue
        var ls = leaderList(n)
        for (var j = 0; j < ls.length; j++) {
            var ends = [ls[j].from, ls[j].to]
            for (var e = 0; e < ends.length; e++) {
                if (ends[e] && ends[e].id && set[ends[e].id])
                    out[n.id] = true
            }
        }
    }
    return out
}
