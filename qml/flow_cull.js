// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_hit.js" as Hit
.import "flow_central.js" as Central
.import "flow_zoom.js" as Zoom
.import "flow_values.js" as Values

// Which parts of the Binding Flow Editor's chart are made (16 S103, S338).
// Pure: the chart (chart_json parsed) and the view come in as arguments.
//
// Places: chart_json gives every place in chart units, on one blank plane (the
// world, flow_world.js; D-16-WORLD-CANVAS, D-16-NO-BANDS): no mode bands, the
// origin at the top left, the chart's `bounds` holding the origin and every
// item, and an item can be moved anywhere. A mode is an entry of `modes`
// (`mode`, `parent`, `inherited`), not a strip; every binding, box and gate
// drawn once names its mode by its index there.

// chart_json's `layout` (flow_layout's constants); a chart with none draws
// nothing, so no constant is copied here.
function layoutOf(chart) {
    if (chart && chart.layout && chart.layout.box)
        return chart.layout
    return { box: { w: 0, h: 0 }, chip_below: 0, zoom: { min: 100, max: 100 } }
}

function parse(json) {
    if (!json)
        return { modes: [], bindings: [], central: [], boxes: [], leaders: [], bounds: { x: 0, y: 0, w: 0, h: 0 } }
    var c = JSON.parse(json)
    c.modes = c.modes || []
    c.bindings = c.bindings || []
    c.central = c.central || []
    c.boxes = c.boxes || []
    c.leaders = c.leaders || []
    c.bounds = c.bounds || { x: 0, y: 0, w: 0, h: 0 }
    return c
}

// The world's right edge and bottom edge, chart units: chart_json's `bounds`.
function boundsRight(chart) {
    return chart.bounds.x + chart.bounds.w
}

function boundsBottom(chart) {
    return chart.bounds.y + chart.bounds.h
}

// The name of mode `index` (an index into chart_json's `modes`), or "".
function modeName(chart, index) {
    var m = chart && chart.modes ? chart.modes[index] : null
    return m ? m.mode : ""
}

// A pending control box (a picked control with no binding, 16 S63) has no id
// of its own: it is named by its mode and its place in chart_json's `bindings`.
function pendingId(mode, n) {
    return "pending:" + mode + ":" + n
}

// Every drawn box by id: {id, kind: "start" | "pending" | "box", mode, x, y,
// dim, box?, binding?}, `mode` an index into chart_json's `modes`. A place is a
// point on the world and a move sends it as it is (D-16-WORLD-CANVAS; 13 S125,
// answer 3a), a box drawn one column right of its place while paused (16 S75)
// too: Rust takes that column off.
// A pending control box never moves, unless it is a free control box
// (`binding.free`, its id).
// `dim`: the box is faint (View › Show Only a Mode, D-16-MODE-DIM), as chart_json's
// binding or box says; every made item carries its entry's `dim` so (dimOf()).
function nodes(chart) {
    var out = {}
    for (var j = 0; j < chart.bindings.length; j++) {
        var b = chart.bindings[j]
        // A free control box (16 S63, D-16-FREE-CONTROL) is a pending one with an id of
        // its own (`free`), which is selected and moved as a box is.
        var id = b.free ? b.free : b.pending ? pendingId(b.mode, j) : b.start
        out[id] = { id: id, kind: b.pending ? "pending" : "start", mode: b.mode,
                    x: b.place.x, y: b.place.y, dim: dimOf(b), binding: b }
    }
    for (var k = 0; k < chart.boxes.length; k++) {
        var bx = chart.boxes[k]
        out[bx.id] = { id: bx.id, kind: "box", mode: bx.mode, x: bx.place.x, y: bx.place.y,
                       dim: dimOf(bx), box: bx }
    }
    return out
}

// Whether chart_json's entry (a binding, a box, a gate drawn once, a mode's inherited chip,
// a leader) is faint: Rust's `dim` (chart::build_with, D-16-MODE-DIM), never worked out
// here. A binding's own gates and the lines into its gates drawn once are its own.
function dimOf(entry) {
    return !!(entry && entry.dim)
}

// The id of each mode's first binding (a start or a pending control box): what
// a new view brings into view (2.3).
function firstBindings(chart) {
    var out = []
    var seen = {}
    for (var j = 0; j < chart.bindings.length; j++) {
        var b = chart.bindings[j]
        if (seen[b.mode])
            continue
        seen[b.mode] = true
        out.push(b.free ? b.free : b.pending ? pendingId(b.mode, j) : b.start)
    }
    return out
}

// Where a binding's last gate lets its own connections out (the out point of its Claim gate, else
// of its Mode gate: a gate node's, 2.8), or null when it draws no gate of its own (a pending
// control, no places, gates drawn once); flow_leaders.js outPointOf() starts a control's
// connections there (contract 2.5). The Pause gate is a status drawing with no leaders (42 a):
// the connections pass under it.
function lastGateOut(b, layout) {
    var g = gateNode(b, "claim", layout) || gateNode(b, "mode", layout)
    if (!g)
        return null
    var o = Hit.outPoints(g, layout)[0]
    return { name: "", label: "", numberShown: false, x: o.x, y: o.y }
}

// A path's own gate as a node (contract 2.1, 2.8): {id "<start>/<gate>", kind: "gate", gate,
// start, x, y, w, h, size, binding, dim}, at chart_json's `gate_places` and drawn at its
// `gate_sizes` (null: the box size); null when the path does not draw that gate itself. It has
// an in point (left middle) and an out point "out" (right middle, flow_hit.js outPoints()): what
// a gate leader's ends are on.
function gateNode(b, kind, layout) {
    if (!b || b.pending || !b.gates || !b.gate_places || !b.gates[kind] || !b.gate_places[kind])
        return null
    var s = (b.gate_sizes && b.gate_sizes[kind]) || null
    var pl = b.gate_places[kind]
    return { id: b.start + "/" + kind, kind: "gate", gate: kind, start: b.start, x: pl.x, y: pl.y,
             w: s && s.w > 0 ? s.w : layout.box.w, h: s && s.h > 0 ? s.h : layout.box.h, size: s,
             binding: b, mode: b.mode, dim: dimOf(b) }
}

// The node a leader end's box id names: a drawn box or control box of `all` (nodes()), else a
// control box's own Mode or Claim gate ("<start>/mode", "<start>/claim"); null for neither (a
// gate drawn once has no node: its row lines draw that part, flow_central.js).
function endNode(all, id, layout) {
    if (all[id])
        return all[id]
    var m = /^(.*)\/(mode|claim)$/.exec(String(id))
    if (!m || !all[m[1]] || all[m[1]].kind !== "start")
        return null
    return gateNode(all[m[1]].binding, m[2], layout)
}

// The rectangle round a line's points, at least one unit each way.
function lineBounds(pts) {
    return _bounds(pts)
}

// Whether a drawn part meets the window it is shown in (the view; null:
// nothing of it is in view). A Shape wholly outside its clip
// is not made visible: the software scene graph paints such a Shape with no
// clip at all, over the menu and status bars (01 S223, picture compare N2).
function meets(window, rect) {
    return Hit.intersects(window, rect)
}

function _bounds(pts) {
    var x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity
    for (var i = 0; i < pts.length; i++) {
        x0 = Math.min(x0, pts[i].x); y0 = Math.min(y0, pts[i].y)
        x1 = Math.max(x1, pts[i].x); y1 = Math.max(y1, pts[i].y)
    }
    return { x: x0, y: y0, w: Math.max(1, x1 - x0), h: Math.max(1, y1 - y0) }
}

// The gates of one binding as drawn: [{id, ids, origin, start, gate: "mode" | "claim" | "pause"
// | "folded", mode, text, state, names?, x, y, w, h, chip, node, joinable, dim}] (16 S70-S72,
// S75, S102). Only the gates chart_json gives a place in `gate_places` (the ones the path does
// not pass once with other paths, 3.3): Mode, Claim, and Pause while paused, each at its drawn
// size (`gate_sizes`). `mode` is the binding's mode's name (chart_json's `modes`): the Mode gate
// is titled by it. No gate draws a leg: the gate leaders join them (flow_leaders.js, 2.8).
// Below the chip zoom (`chips`) they fold into one chip over the gates' columns, `names`
// listing them in order, only while chart_json's `gates_fold` says so (39 a: both gates at home,
// unsized, not joined, both gate leaders whole); else each gate is its own chip (`chip`).
// `node`: gateNode(), what a gate's points are on. `joinable`: Make a Central Box can join it
// (chart_json's binding `joinable`, 16 S70).
function gatesOf(b, mode, layout, chips) {
    if (b.pending || !b.gates || !b.gate_places)
        return []
    var kinds = []
    var order = ["mode", "claim", "pause"]
    for (var i = 0; i < order.length; i++) {
        if (b.gate_places[order[i]] && b.gates[order[i]])
            kinds.push(order[i])
    }
    if (!kinds.length)
        return []
    // A gate is an item (D-16-MOVE-ANY): `id` "<start>/<gate>" selects and moves it, and its
    // saved place counts from its control's box (`origin`, the start's drawn place). The
    // Pause gate (16 S75) is drawn but is not an item: it has no id.
    var origin = b.place || { x: 0, y: 0 }
    var nodes = kinds.map(function(kind) { return gateNode(b, kind, layout) })
    if (chips && b.gates_fold) {
        var first = nodes[0]
        var last = nodes[nodes.length - 1]
        // The folded chip is drawn selected when either gate is; it moves as its first gate.
        var ids = kinds.filter(function(kind) { return kind !== "pause" })
                       .map(function(kind) { return b.start + "/" + kind })
        return [{ id: ids.length ? ids[0] : "", ids: ids, origin: origin, start: b.start, gate: "folded",
                  mode: mode, text: "", state: b.gates[kinds[0]].state, names: kinds,
                  x: first.x, y: first.y, w: last.x + last.w - first.x, h: layout.box.h, chip: true,
                  node: null, dim: dimOf(b) }]
    }
    var out = []
    for (var k = 0; k < kinds.length; k++) {
        var g = b.gates[kinds[k]]
        var n = nodes[k]
        var own = kinds[k] === "pause" ? "" : n.id
        out.push({ id: own, ids: own ? [own] : [], origin: origin, start: b.start, gate: kinds[k], mode: mode,
                   text: g.text, state: g.state, x: n.x, y: n.y, w: n.w, h: n.h, chip: !!chips,
                   rows: (b.gate_rows && b.gate_rows[kinds[k]]) || 0, node: own ? n : null,
                   joinable: (b.joinable || []).indexOf(kinds[k]) >= 0, dim: dimOf(b) })
    }
    return out
}

// A mode's inherited chip as an item (16 S74; D-16-MOVE-ANY): {id, x, y, w, h,
// inherited, dim} at its world place, `inherited` chart_json's mode `inherited`
// ({text, sub, id, place, tag, dim?}), or null when the mode has none. Three boxes
// wide.
function chipOf(mode, layout) {
    var c = mode ? mode.inherited : null
    if (!c || !c.place || !c.id)
        return null
    return { id: c.id, x: c.place.x, y: c.place.y, w: layout.box.w * 3, h: layout.box.h, inherited: c,
             dim: dimOf(c) }
}

// Nothing made: what visible() answers before the view is known.
function nothingMade() {
    return { nodes: [], gates: [], leaders: [], chips: [], central: [], pieces: [], key: "" }
}

// What is made now (16 S103): the nodes, gates and leaders whose place
// meets `rect` (the grown view, chart units), one layer for every mode:
// {nodes, gates, leaders, chips, central, pieces}. `central` is the gates drawn
// once and `pieces` the lines into and between them (flow_central.js). A leader
// is chart_json's entry as it is (contract 2.4): made when a box it is on is
// made or the room of its ends and spines meets `rect`; flow_leaders.js lines()
// draws it, with its boxes where a drag has them.
// `key` names what is made, so two answers for one chart make the same items when their keys
// match (FlowCanvas.qml keeps its lists then: a new list makes every item of it again, L20).
function visible(chart, all, rect, layout, chips) {
    var made = nothingMade()
    var bh = layout.box.h
    var seen = {}
    var keys = []
    for (var id in all) {
        var n = all[id]
        // A control box's mode tag counts (roomOf()): a box whose only part in the
        // grown view is its tag is made, so the tag is drawn.
        if (Hit.intersects(rect, roomOf(n, layout))) {
            made.nodes.push(n)
            keys.push("n" + id)
            seen[id] = true
        }
    }
    var central = Central.gatesOf(chart.central, layout, chips)
    for (var cg = 0; cg < central.length; cg++) {
        if (Hit.intersects(rect, Central.rectOf(central[cg]))) {
            made.central.push(central[cg])
            keys.push("c" + cg)
        }
    }
    var list = chart.bindings
    for (var j = 0; j < list.length; j++) {
        var ps = Central.rowPieces(list[j], all[list[j].start], layout, chart.central)
        var round = ps.length ? notPassed(central, list[j]) : []
        for (var pi = 0; pi < ps.length; pi++) {
            ps[pi].pts = Central.routeRound(ps[pi].pts, round)
            ps[pi].dim = dimOf(list[j])
            if (Hit.intersects(rect, _bounds(ps[pi].pts))) {
                made.pieces.push(ps[pi])
                keys.push("p" + j + "." + pi)
            }
        }
        var gs = gatesOf(list[j], modeName(chart, list[j].mode), layout, chips)
        for (var g = 0; g < gs.length; g++) {
            if (Hit.intersects(rect, { x: gs[g].x, y: gs[g].y, w: gs[g].w, h: gs[g].h || bh })) {
                made.gates.push(gs[g])
                keys.push("g" + j + "." + g)
            }
        }
    }
    for (var m = 0; m < chart.modes.length; m++) {
        var chip = chipOf(chart.modes[m], layout)
        if (chip)
            made.chips.push(chip)
    }
    for (var k = 0; k < chart.leaders.length; k++) {
        var l = chart.leaders[k]
        var fb = _endBox(l.from)
        var tb = _endBox(l.to)
        // A gate leader's ends are on the path's own gates (endNode()).
        if ((fb && !endNode(all, fb, layout)) || (tb && !endNode(all, tb, layout)))
            continue
        if ((fb && seen[fb]) || (tb && seen[tb]) || Hit.intersects(rect, _leaderRoom(l, all, layout))) {
            made.leaders.push(l)
            keys.push("l" + k)
        }
    }
    made.key = keys.join(" ")
    return made
}

// The box a leader's end is on (chart_json's {box, point?}), or "" for a free end {x, y}.
function _endBox(end) {
    return end && end.box !== undefined && end.box !== null ? String(end.box) : ""
}

// The room a leader takes: its end boxes (or free ends) and its spines, chart units.
function _leaderRoom(l, all, layout) {
    var rects = []
    var ends = [l.from, l.to]
    for (var i = 0; i < ends.length; i++) {
        var id = _endBox(ends[i])
        var n = id ? endNode(all, id, layout) : null
        if (n)
            rects.push({ x: n.x, y: n.y, w: Values.widthOf(n, layout), h: layout.box.h })
        else if (ends[i])
            rects.push({ x: ends[i].x, y: ends[i].y, w: 1, h: 1 })
    }
    var spines = l.spines || []
    for (var k = 0; k < spines.length; k++)
        rects.push({ x: spines[k].x, y: spines[k].y, w: 1, h: 1 })
    return Zoom.bounds(rects)
}

// The gates drawn once that the path of `binding` does not pass: its line goes
// round them (flow_central.js routeRound()). A path's `through` names a gate by
// its index in chart_json's `central`.
function notPassed(gates, binding) {
    var through = Central.throughOf(binding)
    var out = []
    for (var i = 0; i < gates.length; i++) {
        var passed = false
        for (var j = 0; j < through.length; j++)
            passed = passed || (through[j].kind === gates[i].kind && through[j].gate === gates[i].index)
        if (!passed)
            out.push(gates[i])
    }
    return out
}

// The view grown by half its size on every side: what is made stays made while
// the view moves inside it, so a scroll does not remake every box.
function margin(view) {
    return { x: view.x - view.w / 2, y: view.y - view.h / 2, w: view.w * 2, h: view.h * 2 }
}

// The view grown by twice its size on every side, for a zoom out (L20): what a zoom step
// out makes again then holds the next steps out too (each x0.8), so the lists are made
// again about once in six steps instead of every step.
function zoomMargin(view) {
    return { x: view.x - view.w * 2, y: view.y - view.h * 2, w: view.w * 5, h: view.h * 5 }
}

// Whether `view` is still inside the grown view `made` was culled for.
function inside(view, made) {
    return !!made && view.x >= made.x && view.y >= made.y
        && view.x + view.w <= made.x + made.w && view.y + view.h <= made.y + made.h
}

// What is under the point (wx, wy) of the world (chart units): an out point, a
// box ("start", "pending" or "box"), a gate or empty chart, each
// with the place under the pointer as x, y. `made` is visible()'s answer; the
// point and line reach are view pixels at `zoom`. An item is hit wherever it
// was moved to; any other point is empty chart (16 S337). A faint item (View ›
// Show Only a Mode, D-16-MODE-DIM: chart_json's `dim`) takes no hit at all, so
// it can't be clicked, Ctrl+clicked, dragged, connected or dropped on: the
// point over it is what lies under it, or empty chart. The leaders' handles and
// lines are flow_leaders.js hitOver()'s, over this answer.
function hitAt(made, layout, zoom, wx, wy, chips) {
    return _hitAt(_normal(made), layout, zoom, wx, wy, !!chips)
}

// What of `made` takes hits: every list less its faint items.
function _normal(made) {
    function keep(list) {
        return (list || []).filter(function(e) { return !dimOf(e) })
    }
    return { nodes: keep(made.nodes), gates: keep(made.gates), leaders: keep(made.leaders),
             chips: keep(made.chips), central: keep(made.central), pieces: keep(made.pieces) }
}

function _hitAt(made, layout, zoom, wx, wy, chips) {
    var tol = 5 / zoom
    // Below the chip zoom no connection point is drawn or taken: a press on a chip is the chip's
    // (67 a, 68 a).
    var p = chips ? null : Hit.pointAt(made.nodes, wx, wy, layout, 8 / zoom)
    if (p)
        return { kind: "point", node: p.node, point: p.point.name, x: wx, y: wy }
    var into = chips ? null : Hit.inPointAt(made.nodes, wx, wy, layout, 8 / zoom)
    if (into)
        return { kind: "inpoint", node: into, x: wx, y: wy }
    // A path's own Mode and Claim gates have an in point and an out point (2.8); a chip none.
    var gp = chips ? null : Hit.gatePointAt(gateNodes(made.gates), wx, wy, layout, 8 / zoom)
    if (gp)
        return gp.into ? { kind: "inpoint", node: gp.node, x: wx, y: wy }
                       : { kind: "point", node: gp.node, point: gp.point, x: wx, y: wy }
    var n = Hit.nodeAt(made.nodes, wx, wy, layout)
    if (n)
        return { kind: n.kind, node: n, x: wx, y: wy }
    // A gate drawn once, its points, and the lines into it: after the boxes,
    // before a path's own gates (a gate takes no selection, 16 S72).
    var cen = Central.hitAt(made.central, wx, wy, 8 / zoom, chips)
    if (cen) {
        cen.x = wx
        cen.y = wy
        return cen
    }
    var row = Central.pieceAt(made.pieces, wx, wy, tol)
    if (row)
        return { kind: "row", start: row.start, x: wx, y: wy }
    var g = Hit.gateAt(made.gates, wx, wy, layout)
    if (g)
        return { kind: "gate", gate: g, x: wx, y: wy }
    var chip = Hit.chipAt(made.chips, wx, wy)
    if (chip)
        return { kind: "chip", chip: chip, x: wx, y: wy }
    return { kind: "chart", x: wx, y: wy }
}

// The gate nodes of made gates (gatesOf() `node`) that take points: a path's own Mode and Claim
// gates drawn whole, not as chips.
function gateNodes(gates) {
    var out = []
    for (var i = 0; i < (gates || []).length; i++) {
        if (gates[i].node && !gates[i].chip)
            out.push(gates[i].node)
    }
    return out
}

// The order number drawn on leader `l` (chart_json's): only when its point has
// two or more connections (16 S81; chart_json's `number_shown`), else "". A
// control's box has no point list: its number shows whenever chart_json sends
// one. A free output end has none.
function numberOf(all, l) {
    if (l.number === undefined || l.number === null)
        return ""
    var from = all[_endBox(l.from)]
    if (!from || from.kind !== "box")
        return _endBox(l.from) ? String(l.number) : ""
    var pts = from.box.points || []
    for (var i = 0; i < pts.length; i++) {
        if (pts[i].name === l.from.point)
            return pts[i].number_shown ? String(l.number) : ""
    }
    return ""
}

// The label drawn beside the point leader `l` leaves ("short", "long"), or
// "" when that point is not named (a box with one point, a control's box): the
// order number (16 S81) sits past it, never over it (16 S68).
function pointLabelOf(all, l) {
    var from = all[_endBox(l.from)]
    if (!from || from.kind !== "box")
        return ""
    var pts = from.box.points || []
    if (pts.length < 2)
        return ""
    for (var i = 0; i < pts.length; i++) {
        if (pts[i].name === l.from.point)
            return pts[i].label || ""
    }
    return ""
}

// The drawn rectangle round the boxes `ids` (16 S105), or null when none is drawn.
function bringIntoView(all, ids, layout) {
    var rects = []
    for (var i = 0; i < ids.length; i++) {
        var n = all[ids[i]]
        if (n)
            rects.push({ x: n.x, y: n.y, w: layout.box.w, h: layout.box.h })
    }
    return Zoom.bounds(rects)
}

// The band under a row of boxes (16 S79, S105, S108, S109), in chart units
// from the boxes' bottom edge: the one owner of where what is drawn there sits
// and how far it reaches, down and across. From the top: the live words of a
// box or a gate (FlowBox.qml, FlowGate.qml: a count, values, "stopped here:
// ...", a gate's Pause gate and "not run: ..."), a found frame's bottom edge
// (pathRect()), a Wait box's loop line and its caption, the mark and "loops
// through the Wait box" (flow_leaders.js loopRoute(), FlowConnection.qml), then the next row's
// found frame top, and over the next row's control column its mode tag
// (TAG_ROOM below). The heights are fixed: the words shrink to fit them
// (Text.VerticalFit), the band never grows with the font. Across, live words
// are one line as long as they are (never cut, 16 S109): a found frame and a
// loop's uprights keep clear of them by their drawn widths (wordRects()), a
// binding's gate words follow its Pause gate (gatesOf()), and the chart
// reaches past all of them (chartRight()).
// UNDER_ROW is the gap flow_layout's ROW leaves between two rows (ROW less the
// box height; test/unit/test_flow_under_row.py holds the two together).
var UNDER_ROW = 52
// Live words: their frame's top and its fixed height.
var NOTE_TOP = 2
var NOTE_H = 15
// How far live words reach below their row.
var NOTE_BAND = NOTE_TOP + NOTE_H
// A found frame's border: 2 px on screen, at most EDGE_MAX chart units (2 px
// down to 33%).
var EDGE_MAX = 6
// The room a found frame's edge has between the words and a loop's line, and
// between a loop's caption and the next row's boxes; the edge sits in its
// middle (edgeGap()).
var EDGE_ROOM = 9
// The line a selected or lit leader of the default weight draws (FlowConnection.qml).
var LINE_W = 2
// A loop's line, under the words and that room; its mark and note hang just
// under it (CAPTION_DY below the line's middle), CAPTION_H high, down to
// LOOP_BAND.
var LOOP_Y = NOTE_BAND + EDGE_ROOM + LINE_W / 2
var CAPTION_DY = LINE_W / 2 + 1
var CAPTION_H = 14
var LOOP_BAND = LOOP_Y + CAPTION_DY + CAPTION_H

// A control box's mode tag (16 S69, D-16-NO-BANDS; FlowModeTag.qml): a pill
// TAG_H high whose bottom sits TAG_GAP above the box, in the room TAG_ROOM
// above it (flow_layout's TOP leaves the first row that room). Between two
// rows it takes the foot of the band (UNDER_ROW less TAG_ROOM is below the row
// above's words and its found frame's bottom edge), where only its own row's
// found frame top runs: the frame leaves the tag out (pathRect()) and runs
// under it (FlowItems.qml draws the frames under the boxes). A loop's caption
// there hangs under its Wait box's run, right of the control and gate columns.
var TAG_H = 16
var TAG_GAP = 2
var TAG_ROOM = TAG_H + TAG_GAP

// The room a drawn box (nodes()) takes on the world, chart units: its body, and
// for a control box (a start or a pending one) with a mode tag (chart_json's
// binding `tag` not "") TAG_ROOM above it too, so what reads it keeps the tag
// with its box: visible() makes the box when only its tag meets the view, and a
// found path is brought into view with its tag (foundRoom()).
function roomOf(n, layout) {
    var up = n.kind !== "box" && n.binding && n.binding.tag ? TAG_ROOM : 0
    return { x: n.x, y: n.y - up, w: layout.box.w, h: layout.box.h + up }
}

// What a found control's paths take in the view (16 S105): their frames
// (`paths`, pathRect()s, each with its `start`) and each control box's mode tag
// above its frame (roomOf(); pathRect() leaves the tag out), so a path brought
// into view, or zoomed out to, keeps its tag in view. null when none is drawn.
function foundRoom(paths, all, layout) {
    var rects = []
    for (var i = 0; i < paths.length; i++) {
        rects.push(paths[i])
        var n = all[paths[i].start]
        if (n)
            rects.push(roomOf(n, layout))
    }
    return Zoom.bounds(rects)
}

// A found frame's border width in chart units at `zoom`.
function foundEdge(zoom) {
    return Math.min(EDGE_MAX, 2 / Math.max(0.01, zoom))
}

// The gap each side of a found frame's edge at `zoom`: what the border leaves
// of its room (EDGE_ROOM), halved, so it widens on screen as the zoom grows:
// 1 px or more down to 45% (3.5 at 100%, 0.6 px at 35%).
function edgeGap(zoom) {
    return (EDGE_ROOM - foundEdge(zoom)) / 2
}

// How far a found frame's outside reaches above its boxes at `zoom`.
function foundTop(zoom) {
    return edgeGap(zoom) + foundEdge(zoom)
}

// How far a loop's uprights run beside its boxes (flow_leaders.js loopRoute()).
function loopSide(layout) {
    return layout.box.h / 4
}

// The room the chart keeps right of the furthest part drawn (chartRight()):
// a box's out point reaches 4 units past its edge.
var RIGHT_ROOM = 8

// How far right the chart reaches, in chart units (16 S105, S109): its boxes
// (chart_json's bounds), the live words drawn (`words`, wordRects()), the found
// frames (`found`, pathRect()s), and the leaders drawn (`lines`, flow_leaders.js
// lines(); a loop's uprights where loopClearOf() moves them), with RIGHT_ROOM past them. The view
// pans to this far (FlowCanvas.qml chartWidth, _clampPan), so nothing drawn is cut at
// its right edge: live words are never cut (16 S109).
function chartRight(chart, made, words, found, layout, lines) {
    var right = boundsRight(chart)
    for (var i = 0; i < words.length; i++)
        right = Math.max(right, words[i].x + words[i].w)
    for (var f = 0; f < found.length; f++)
        right = Math.max(right, found[f].x + found[f].w)
    var cs = lines || []
    for (var k = 0; k < cs.length; k++) {
        var pts = cs[k].loopBack ? loopClearOf(cs[k].pts, words, made, layout) : cs[k].pts
        for (var p = 0; p < pts.length; p++)
            right = Math.max(right, pts[p].x + LINE_W / 2)
    }
    return right + RIGHT_ROOM
}

// Where the live words are drawn under the boxes and gates that are made
// (`made`, visible()'s answer), from their drawn widths `widths` (chart units,
// by box id or "<start>/<gate>"; FlowCanvas.qml's liveWords): [{start, x, y,
// w, h}] in chart places, each its words' line in the band.
function wordRects(made, widths, layout) {
    var out = []
    var bh = layout.box.h
    for (var j = 0; j < made.nodes.length; j++) {
        var n = made.nodes[j]
        var w = widths[n.id] || 0
        if (w > 0)
            out.push({ start: n.kind === "box" ? n.box.binding : n.id,
                       x: n.x, y: n.y + bh + NOTE_TOP, w: w, h: NOTE_H })
    }
    for (var k = 0; k < made.gates.length; k++) {
        var g = made.gates[k]
        var gw = widths[g.start + "/" + g.gate] || 0
        if (gw > 0)
            out.push({ start: g.start, x: g.x, y: g.y + bh + NOTE_TOP, w: gw, h: NOTE_H })
    }
    return out
}

// The rectangle round one binding's path (16 S105): its control's box, its
// gates and the boxes laid out with it, and their live words (`words`,
// wordRects()), in chart places. Inside its border (`foundEdge(zoom)` wide,
// counted here): at the sides a loop's uprights (flow_leaders.js loopRoute()) and edgeGap() past
// the boxes or their words, whichever reaches further; foundTop() above and
// the band of live words below, so those words sit inside the frame, and the
// row above's band and a loop's run under the row stay outside it. The
// control's mode tag is left out: its top edge runs under the tag (TAG_ROOM).
// {x, y, w, h}, or null when the start is not drawn.
function pathRect(chart, all, start, layout, zoom, words) {
    var n = all[start]
    if (!n)
        return null
    var bw = layout.box.w
    var bh = layout.box.h
    var rects = [{ x: n.x, y: n.y, w: bw, h: bh }]
    var places = n.binding && n.binding.gate_places ? n.binding.gate_places : {}
    for (var g in places)
        rects.push({ x: places[g].x, y: places[g].y, w: bw, h: bh })
    // The points of the gates it passes once, not the whole gates (L14).
    var through = Central.throughOf(n.binding)
    for (var t = 0; t < through.length; t++) {
        rects.push({ x: through[t].left.x, y: through[t].left.y, w: 1, h: 1 })
        rects.push({ x: through[t].right.x, y: through[t].right.y, w: 1, h: 1 })
    }
    for (var k = 0; n.kind === "start" && k < chart.boxes.length; k++) {
        var b = all[chart.boxes[k].id]
        if (b && b.box.binding === start)
            rects.push({ x: b.x, y: b.y, w: bw, h: bh })
    }
    var r = Zoom.bounds(rects)
    var right = r.x + r.w
    for (var i = 0; words && i < words.length; i++) {
        if (words[i].start === start)
            right = Math.max(right, words[i].x + words[i].w)
    }
    var side = loopSide(layout) + LINE_W / 2 + edgeGap(zoom) + foundEdge(zoom)
    var top = foundTop(zoom)
    var below = NOTE_BAND + foundTop(zoom)
    return { x: r.x - side, y: r.y - top, w: right - r.x + 2 * side, h: r.h + top + below }
}

// A Wait box's loop (flow_leaders.js loopRoute()'s six points) with its two uprights moved out
// past any live words (`words`, wordRects()) they would cross:
// the right one right of them, the left one left of them (16 S79, S109). An
// upright moves only where its way and its run in stay clear of the boxes and
// gates made there (`made`, visible()'s answer).
function loopClearOf(pts, words, made, layout) {
    if (pts.length !== 6 || !words || !words.length)
        return pts
    var right = _uprightOut(pts[1].x, pts[0], pts[2].y, 1, words, made, layout)
    var left = _uprightOut(pts[4].x, pts[5], pts[3].y, -1, words, made, layout)
    if (right === pts[1].x && left === pts[4].x)
        return pts
    return [pts[0], { x: right, y: pts[1].y }, { x: right, y: pts[2].y },
            { x: left, y: pts[3].y }, { x: left, y: pts[4].y }, pts[5]]
}

// Where an upright at `x`, from its run in at `end` (a box's out or in point)
// down to `low`, keeps clear of the words; `x` when the way out is not clear.
function _uprightOut(x, end, low, dir, words, made, layout) {
    var top = Math.min(end.y, low)
    var bottom = Math.max(end.y, low)
    var at = x
    for (var tries = 0; tries <= words.length; tries++) {
        var moved = false
        for (var i = 0; i < words.length; i++) {
            var w = words[i]
            if (w.y >= bottom || w.y + w.h <= top)
                continue
            if (at + LINE_W <= w.x || at - LINE_W >= w.x + w.w)
                continue
            at = dir > 0 ? w.x + w.w + loopSide(layout) : w.x - loopSide(layout)
            moved = true
        }
        if (!moved)
            return _wayBlocked(at, end, top, bottom, made, layout) ? x : at
    }
    return x
}

// Whether an upright at `x` (from `top` to `bottom`), or its run in from
// `end`, meets a made box or gate: a box as drawn (its size; its chip below the chip zoom with
// the lines' layout, LG6).
function _wayBlocked(x, end, top, bottom, made, layout) {
    var bh = layout.box.h
    var up = { x: x - LINE_W / 2, y: top, w: LINE_W, h: bottom - top }
    var run = { x: Math.min(x, end.x) + 1, y: end.y - LINE_W / 2, w: Math.abs(x - end.x) - 2, h: LINE_W }
    var parts = []
    for (var i = 0; made && i < made.nodes.length; i++)
        parts.push({ x: Values.leftOf(made.nodes[i], layout), y: made.nodes[i].y, w: Values.widthOf(made.nodes[i], layout), h: bh })
    for (var k = 0; made && k < made.gates.length; k++)
        parts.push({ x: made.gates[k].x, y: made.gates[k].y, w: made.gates[k].w, h: bh })
    for (var j = 0; j < parts.length; j++) {
        if (Hit.intersects(parts[j], up) || (run.w > 0 && Hit.intersects(parts[j], run)))
            return true
    }
    return false
}
