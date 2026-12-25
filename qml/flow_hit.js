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
// down the right edge, evenly spaced. A start (the control's box) and a pending
// control box have one out point, named "" (the start's out, 13 S172).
function outPoints(node, layout) {
    if (!node || !layout)
        return []
    var w = layout.box.w
    var h = layout.box.h
    var list = node.kind === "box" ? (node.box.points || []) : [{ name: "", label: "", number_shown: false }]
    var out = []
    for (var i = 0; i < list.length; i++) {
        out.push({
            name: list[i].name || "",
            label: list[i].label || "",
            numberShown: !!list[i].number_shown,
            x: node.x + w,
            y: node.y + h * (i + 1) / (list.length + 1)
        })
    }
    return out
}

// Where connections come in: the middle of the left edge (boxes only; a start
// takes none).
function inPoint(node, layout) {
    return { x: node.x, y: node.y + layout.box.h / 2 }
}

// A point is named beside it only on a box with two or more points (16 S68):
// one point of Merge Axis, Smart Toggle or Wait carries no name.
function pointLabelShown(points, index) {
    return points.length >= 2 && !!points[index].label
}

// Whether a point's name sits below its level first stretch (16 S20, S68; G6). The connection
// leaves level, runs to the middle between the boxes, and turns there; the name is above the
// stretch unless a line leaving this point turns upward (it would run through the name), and then
// it is below, unless one also turns downward. `connections` is flow_cull.js's made connections
// {c, pts}.
function nameBelow(connections, nodeId, pointName) {
    var up = false
    var down = false
    for (var i = 0; i < connections.length; i++) {
        var m = connections[i]
        if (m.c.from !== nodeId || (m.c.point || "") !== pointName || m.c.loop_back || m.pts.length < 4)
            continue
        var dy = m.pts[2].y - m.pts[1].y
        up = up || dy < 0
        down = down || dy > 0
    }
    return up && !down
}

// The topmost node under (px, py): the last one drawn wins.
function nodeAt(nodes, px, py, layout) {
    for (var i = nodes.length - 1; i >= 0; i--) {
        var n = nodes[i]
        if (inRect(px, py, n.x, n.y, layout.box.w, nodeHeight(n, layout)))
            return n
    }
    return null
}

// A box's own height: chart_json's `h` (a box with value lines is taller, 16 S67), else the
// layout's, and never less than its rows need (flow_values.js rowsHeight, G6: the text is inside
// the box). Only the hit rectangle and the drawing use it: the connection points above stay on
// `layout.box.h`, so a box that grows lines never moves its points, the gates or saved places.
function nodeHeight(node, layout) {
    var given = layout.box.h
    if (node && node.h)
        given = node.h
    else if (node && node.kind === "box" && node.box && node.box.h)
        given = node.box.h
    else if (node && node.binding && node.binding.control && node.binding.control.h)
        given = node.binding.control.h
    return Math.max(given, node ? Values.rowsHeight(node, layout) : 0)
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

// The topmost connection near (px, py) among [{id, pts}], or null.
function connectionAt(lines, px, py, tol) {
    for (var i = lines.length - 1; i >= 0; i--) {
        if (onPath(lines[i].pts, px, py, tol))
            return lines[i]
    }
    return null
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

// The gate under (px, py) among flow_cull.js gates [{start, gate, x, y, w}].
function gateAt(gates, px, py, layout) {
    for (var i = gates.length - 1; i >= 0; i--) {
        var g = gates[i]
        if (inRect(px, py, g.x, g.y, g.w, layout.box.h))
            return g
    }
    return null
}
