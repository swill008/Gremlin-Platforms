// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The readout beside the pointer during a drag (07 S151): its text.
// Code-behind for VkbRigEditor.qml (imported without .pragma library): it
// uses the editor's ids, properties and functions directly, and each
// function here has a forwarder of the same name in the editor.

// The readout's text for the drag running now (07 S151), or "".
function _pctTxt(v) { return (Math.round(v * 1000) / 10).toFixed(1) + " %" }

function _signedPct(v) {
    var t = _pctTxt(Math.abs(v))
    return (v < -0.0005 ? "−" : "+") + t
}

function _degTxt(d) { return (Math.round(d * 10) / 10).toFixed(1) + "°" }

function _gestureStartNode(id) {
    var c = _readoutCache
    if (c.key !== _gestureSnap) {
        c.key = _gestureSnap
        c.nodes = {}
        try {
            var doc = JSON.parse(_gestureSnap)
            var list = Array.isArray(doc) ? doc : (doc.nodes || [])
            for (var i = 0; i < list.length; i++)
                c.nodes[list[i].id] = list[i]
        } catch (e) {
            c.nodes = {}
        }
    }
    return c.nodes[id] || null
}

function readoutText() {
    var dk = dragKind
    if (!dk)
        return ""
    var s = spaceRect()
    if (dk === "turn")
        return _degTxt(turnAngle)
    if (dk === "groupresize") {
        var gb = selectionBounds()
        return "W " + _pctTxt(gb.w / Math.max(1, s.w)) + "  H " + _pctTxt(gb.h / Math.max(1, s.h))
    }
    var n = nodeAt(selectedId)
    if (!n)
        return ""
    if (dk === "draw-rotate")
        return _degTxt(n.rot || 0)
    var sizeHandles = ["nw", "ne", "sw", "se", "n", "s", "w", "e"]
    if (dk.indexOf("draw-") === 0 && sizeHandles.indexOf(dk.slice(5)) >= 0 && isDraw(n) && !isLine(n)) {
        var g = drawGeom(n)
        return "W " + _pctTxt(g.w / Math.max(1, s.w)) + "  H " + _pctTxt(g.h / Math.max(1, s.h))
    }
    if (dk === "draw" || dk === "chip") {
        var was = _gestureStartNode(n.id)
        if (!was)
            return ""
        var dx = isDraw(n) ? (n.fx || 0) - (was.fx || 0) : (n.chipFx || 0) - (was.chipFx || 0)
        var dy = isDraw(n) ? (n.fy || 0) - (was.fy || 0) : (n.chipFy || 0) - (was.chipFy || 0)
        return "X " + _signedPct(dx) + "  Y " + _signedPct(dy)
    }
    return ""
}
