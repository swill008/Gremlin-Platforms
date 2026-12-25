// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_values.js" as Values

// What is under a point of the Binding Flow Editor's chart, and where a box's
// connection points are (16 S68, S78). Pure: everything comes in as arguments,
// every place is in chart units (the editor's drawn places, R4), and the box
// size is chart_json's `layout.box` (no copy of it here). A "node" is one drawn
// box of flow_cull.js `nodes()`: {id, kind: "start" | "pending" | "box", mode,
// x, y, box?, binding?}. Copied from the Device Mapping Editor's rig_hit.js
// (rectHitsBand) and written again for boxes; rig_*.js is never imported.

function inRect(px, py, x, y, w, h) {
    return px >= x && px <= x + w && py >= y && py <= y + h
}

// Two rectangles {x, y, w, h} overlap (rig_hit.js rectHitsBand).
function intersects(a, b) {
    if (!a || !b)
        return false
    return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

// The box's out points, each {name, label, numberShown, x, y} in chart units:
// down the right edge at its drawn width, evenly spaced (a sized item along its drawn height,
// one point in the middle; one never sized keeps today's spots, 2.8). A start (the control's
// box) and a pending control box have one out point, named "" (the start's out, 13 S172); a gate
// (flow_cull.js gateNode()) one named "out" (contract 2.1).
function outPoints(node, layout) {
    if (!node || !layout)
        return []
    var left = Values.leftOf(node, layout)
    var w = Values.widthOf(node, layout)
    var h = Values.pointsHeight(node, layout)
    var list = node.kind === "box" ? (node.box.points || [])
             : node.kind === "gate" ? [{ name: "out", label: "", number_shown: false }]
             : [{ name: "", label: "", number_shown: false }]
    var out = []
    for (var i = 0; i < list.length; i++) {
        out.push({
            name: list[i].name || "",
            label: list[i].label || "",
            numberShown: !!list[i].number_shown,
            x: left + w,
            y: node.y + h * (i + 1) / (list.length + 1)
        })
    }
    return out
}

// Where connections come in: the middle of the left edge (boxes and gates; a start
// takes none; a chip's left edge below the chip zoom, LG6), of its drawn height when the person
// sized it.
function inPoint(node, layout) {
    return { x: Values.leftOf(node, layout), y: node.y + Values.pointsHeight(node, layout) / 2 }
}

// The gate points under (px, py) among flow_cull.js gate nodes (a path's own Mode and Claim
// gates, 2.8): {node, point: "out"} for the right middle, {node, point: ""} with `into` for the
// left middle; null for none. A gate chip has none.
function gatePointAt(gateNodes, px, py, layout, radius) {
    for (var i = gateNodes.length - 1; i >= 0; i--) {
        var g = gateNodes[i]
        var o = outPoints(g, layout)[0]
        var q = inPoint(g, layout)
        if ((px - o.x) * (px - o.x) + (py - o.y) * (py - o.y) <= radius * radius)
            return { node: g, point: "out", into: false }
        if ((px - q.x) * (px - q.x) + (py - q.y) * (py - q.y) <= radius * radius)
            return { node: g, point: "", into: true }
    }
    return null
}

// The resize handle of `rect` ({x, y, w, h}, the selected item as drawn) within `reach` of
// (px, py), 16 S-resize (G2): "n", "s", "e", "w", "ne", "nw", "se", "sw", or "" for none. The
// corners are taken before the edges' middles.
var HANDLES = ["nw", "ne", "se", "sw", "n", "e", "s", "w"]
function handleSpot(rect, name) {
    var x = name.indexOf("w") >= 0 ? rect.x : name.indexOf("e") >= 0 ? rect.x + rect.w : rect.x + rect.w / 2
    var y = name.indexOf("n") >= 0 ? rect.y : name.indexOf("s") >= 0 ? rect.y + rect.h : rect.y + rect.h / 2
    return { x: x, y: y }
}
function handleAt(rect, px, py, reach) {
    if (!rect)
        return ""
    for (var i = 0; i < HANDLES.length; i++) {
        var p = handleSpot(rect, HANDLES[i])
        if (Math.abs(px - p.x) <= reach && Math.abs(py - p.y) <= reach)
            return HANDLES[i]
    }
    return ""
}

// A point is named beside it only on a box with two or more points (16 S68):
// one point of Merge Axis, Smart Toggle or Wait carries no name.
function pointLabelShown(points, index) {
    return points.length >= 2 && !!points[index].label
}

// Whether a point's name sits below its level first stretch (16 S20, S68; G6). A right-angle
// leader leaves level, runs to the middle, and turns there; the name is above the stretch unless
// a leader leaving this point turns upward (it would run through the name), and then it is below,
// unless one also turns downward. `leaders` are the drawn leaders (flow_leaders.js lines():
// {l, segs, loopBack}); only a first segment drawn right-angle turns so.
function nameBelow(leaders, nodeId, pointName) {
    var up = false
    var down = false
    for (var i = 0; i < leaders.length; i++) {
        var m = leaders[i]
        var from = m.l && m.l.from ? m.l.from : {}
        var first = m.segs && m.segs.length ? m.segs[0] : null
        if (from.box !== nodeId || (from.point || "") !== pointName || m.loopBack || !first
                || first.shape !== "right-angle" || first.pts.length < 4)
            continue
        var dy = first.pts[2].y - first.pts[1].y
        up = up || dy < 0
        down = down || dy > 0
    }
    return up && !down
}

// The topmost node under (px, py): the last one drawn wins.
function nodeAt(nodes, px, py, layout) {
    for (var i = nodes.length - 1; i >= 0; i--) {
        var n = nodes[i]
        // A box's drawn height (flow_values.js drawnHeight): the connection points stay on
        // `layout.box.h`, so a box that grows lines never moves its points or saved places.
        var h = Values.drawnHeight(n, layout)
        // A chip is one rectangle: its left edge and width as drawn, at most a row high (67 a, 68 a).
        if (layout.chip && layout.chip(n))
            h = Math.min(h, layout.box.h)
        if (inRect(px, py, Values.leftOf(n, layout), n.y, Values.widthOf(n, layout), h))
            return n
    }
    return null
}

// The value part under (px, py): {box, key, rect} or null (the click that edits a value, 16 S83).
// `measure(text)` is the drawing's text width (flow_values.js); a click away from every value
// gives null, so a double-click there opens the settings window.
function valueAt(nodes, px, py, layout, measure) {
    var n = nodeAt(nodes, px, py, layout)
    return n ? Values.valueAt(n, px, py, layout, measure) : null
}

// The action box whose way in is within `radius` of (px, py), or null (a
// connection drawn the other way starts there, 16 S78).
function inPointAt(nodes, px, py, layout, radius) {
    for (var i = nodes.length - 1; i >= 0; i--) {
        if (nodes[i].kind !== "box")
            continue
        var q = inPoint(nodes[i], layout)
        if ((px - q.x) * (px - q.x) + (py - q.y) * (py - q.y) <= radius * radius)
            return nodes[i]
    }
    return null
}

// The out point nearest (px, py) of a node, or null when it has none.
function nearestOut(node, px, py, layout) {
    var pts = outPoints(node, layout)
    var best = null
    var dist = Infinity
    for (var i = 0; i < pts.length; i++) {
        var d = (px - pts[i].x) * (px - pts[i].x) + (py - pts[i].y) * (py - pts[i].y)
        if (d < dist) {
            dist = d
            best = pts[i]
        }
    }
    return best
}

// The out point within `radius` of (px, py): {node, point}, or null.
function pointAt(nodes, px, py, layout, radius) {
    for (var i = nodes.length - 1; i >= 0; i--) {
        var pts = outPoints(nodes[i], layout)
        for (var j = 0; j < pts.length; j++) {
            var dx = px - pts[j].x
            var dy = py - pts[j].y
            if (dx * dx + dy * dy <= radius * radius)
                return { node: nodes[i], point: pts[j] }
        }
    }
    return null
}

function distToSegment(px, py, ax, ay, bx, by) {
    var dx = bx - ax
    var dy = by - ay
    var len = dx * dx + dy * dy
    var t = len > 0 ? ((px - ax) * dx + (py - ay) * dy) / len : 0
    t = Math.max(0, Math.min(1, t))
    var cx = ax + t * dx - px
    var cy = ay + t * dy - py
    return Math.sqrt(cx * cx + cy * cy)
}

// Whether (px, py) is within `tol` of the line through `pts` ([{x, y}]).
function onPath(pts, px, py, tol) {
    for (var i = 1; i < pts.length; i++) {
        if (distToSegment(px, py, pts[i - 1].x, pts[i - 1].y, pts[i].x, pts[i].y) <= tol)
            return true
    }
    return false
}

// The inherited chip under (px, py) among flow_cull.js chips [{id, x, y, w, h}].
function chipAt(chips, px, py) {
    for (var i = chips.length - 1; i >= 0; i--) {
        var c = chips[i]
        if (inRect(px, py, c.x, c.y, c.w, c.h))
            return c
    }
    return null
}

// The gate under (px, py) among flow_cull.js gates [{start, gate, x, y, w, h?}].
function gateAt(gates, px, py, layout) {
    for (var i = gates.length - 1; i >= 0; i--) {
        var g = gates[i]
        // A gate chip is one rectangle: its words' width (layout.gateChipW) and the middle 60% of
        // its row, as FlowGate draws it (67 a, 68 a).
        if (g.chip && layout.gateChipW) {
            if (inRect(px, py, g.x, g.y + layout.box.h * 0.2, layout.gateChipW(g), layout.box.h * 0.6))
                return g
            continue
        }
        if (inRect(px, py, g.x, g.y, g.w, g.h || layout.box.h))
            return g
    }
    return null
}
