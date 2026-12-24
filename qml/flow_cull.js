// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_hit.js" as Hit
.import "flow_central.js" as Central
.import "flow_zoom.js" as Zoom

// Which parts of the Binding Flow Editor's chart are made, and where each band
// is (16 S103, S338). Pure: the chart (chart_json parsed) and the view come in
// as arguments.
//
// Places: chart_json gives every place in chart units, on one plane (the world,
// flow_world.js; D-16-WORLD-CANVAS): a band is a titled starting area behind its
// items (its `rect`), the chart's `bounds` hold the origin, every band and every
// item, and an item can be moved anywhere. A lane has no scroll of its own (16
// S104 is gone).

// chart_json's `layout` (flow_layout's constants); a chart with none draws
// nothing, so no constant is copied here.
function layoutOf(chart) {
    if (chart && chart.layout && chart.layout.box)
        return chart.layout
    return { box: { w: 0, h: 0 }, chip_below: 0, zoom: { min: 100, max: 100 } }
}

function parse(json) {
    if (!json)
        return { lanes: [], boxes: [], connections: [], bounds: { x: 0, y: 0, w: 0, h: 0 } }
    var c = JSON.parse(json)
    c.lanes = c.lanes || []
    c.boxes = c.boxes || []
    c.connections = c.connections || []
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

// A pending control box (a picked control with no binding, 16 S63) has no id
// of its own: it is named by its lane and place in that lane.
function pendingId(lane, n) {
    return "pending:" + lane + ":" + n
}

// Every drawn box by id: {id, kind: "start" | "pending" | "box", lane, x, y,
// box?, binding?}. A place is a point on the world and a move sends it as it
// is (D-16-WORLD-CANVAS; 13 S125, answer 3a), a box drawn one column right of
// its place while paused (16 S75) too: Rust takes that column off.
// A pending control box never moves, unless it is a free control box
// (`binding.free`, its id).
function nodes(chart) {
    var out = {}
    for (var i = 0; i < chart.lanes.length; i++) {
        var list = chart.lanes[i].bindings || []
        for (var j = 0; j < list.length; j++) {
            var b = list[j]
            // A free control box (16 S63, D-16-FREE-CONTROL) is a pending one with an id of
            // its own (`free`), which is selected and moved as a box is.
            var id = b.free ? b.free : b.pending ? pendingId(i, j) : b.start
            out[id] = { id: id, kind: b.pending ? "pending" : "start", lane: i,
                        x: b.place.x, y: b.place.y, binding: b }
        }
    }
    for (var k = 0; k < chart.boxes.length; k++) {
        var bx = chart.boxes[k]
        out[bx.id] = { id: bx.id, kind: "box", lane: bx.lane, x: bx.place.x, y: bx.place.y,
                       box: bx }
    }
    return out
}

// The id of each lane's first binding (a start or a pending control box):
// what a new view brings into view (2.3).
function firstBindings(chart) {
    var out = []
    for (var i = 0; i < chart.lanes.length; i++) {
        var b = (chart.lanes[i].bindings || [])[0]
        if (b)
            out.push(b.pending ? pendingId(i, 0) : b.start)
    }
    return out
}

// Each lane's band: {index, mode, top, height}, chart units, from its world
// rectangle (chart_json's `rect`).
function laneFrames(chart) {
    var out = []
    for (var i = 0; i < chart.lanes.length; i++) {
        var l = chart.lanes[i]
        var r = l.rect || { x: 0, y: 0, w: 0, h: 0 }
        out.push({ index: i, mode: l.mode, top: r.y, height: r.h })
    }
    return out
}

// The band whose rectangle holds chart y `y`, or -1.
function laneAt(frames, y) {
    for (var i = 0; i < frames.length; i++) {
        var f = frames[i]
        if (y >= f.top && y < f.top + f.height)
            return i
    }
    return -1
}

// A place and the band under it (a place outside every band has none): {x, y, lane}.
function toDrawn(frames, x, y) {
    return { x: x, y: y, lane: laneAt(frames, y) }
}

// Where a binding's last gate lets its connections out (the middle of its right
// edge), or null when it has no gates drawn (a pending control, no places).
function lastGateOut(b, layout) {
    if (!b || b.pending || !b.gates || !b.gate_places)
        return null
    // The last of Mode, Claim and Pause the path draws itself (a place and a gate, as gatesOf).
    var last = null
    var order = ["mode", "claim", "pause"]
    for (var i = 0; i < order.length; i++) {
        if (b.gate_places[order[i]] && b.gates[order[i]])
            last = b.gate_places[order[i]]
    }
    if (!last)
        return null
    return { name: "", label: "", numberShown: false, x: last.x + layout.box.w, y: last.y + layout.box.h / 2 }
}

// The line of one connection from its out point to its target's in point; a
// Wait box's loop back runs under both boxes, LOOP_Y below the lower one, clear
// of their live words (16 S79).
function pathOf(c, from, to, layout) {
    var pts = Hit.outPoints(from, layout)
    var p = pts[0]
    for (var i = 0; i < pts.length; i++) {
        if (pts[i].name === c.point)
            p = pts[i]
    }
    // A binding's gates sit between its control's box and its first box: its
    // connections leave the last gate (each gate draws its own line in, `legX`).
    var gate = from && from.kind !== "box" ? lastGateOut(from.binding, layout) : null
    if (gate && p)
        p = gate
    var q = Hit.inPoint(to, layout)
    if (!p)
        return []
    // A path that passes gates drawn once starts here at the last one's right
    // point: the stretch after it is the connection (2.4).
    var o = from.kind === "start" ? Central.outOf(from.binding) : null
    if (o)
        p = { name: p.name, label: p.label, numberShown: p.numberShown, x: o.x, y: o.y }
    if (c.loop_back) {
        var low = Math.max(from.y, to.y) + layout.box.h + LOOP_Y
        var g = loopSide(layout)
        return [{ x: p.x, y: p.y }, { x: p.x + g, y: p.y }, { x: p.x + g, y: low },
                { x: q.x - g, y: low }, { x: q.x - g, y: q.y }, { x: q.x, y: q.y }]
    }
    if (Math.abs(p.y - q.y) < 1 || q.x <= p.x)
        return [{ x: p.x, y: p.y }, { x: q.x, y: q.y }]
    var mid = (p.x + q.x) / 2
    return [{ x: p.x, y: p.y }, { x: mid, y: p.y }, { x: mid, y: q.y }, { x: q.x, y: q.y }]
}

// The rectangle round a line's points, at least one unit each way.
function lineBounds(pts) {
    return _bounds(pts)
}

// Whether a drawn part meets the window it is clipped to (a lane's window, or
// the view; null: nothing of it is in view). A Shape wholly outside its clip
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

// The gates of one binding as drawn: [{start, gate: "mode" | "claim" |
// "pause" | "folded", mode, text, state, names?, x, y, w, legX, joinable}] (16 S70-S72,
// S75, S102). Only the gates chart_json gives a place in `gate_places` (the
// ones the path does not pass once with other paths, 3.3): Mode, Claim, and
// Pause while paused. `mode` is the lane's: a binding is drawn in its own
// mode's lane (16 S69), and the Mode gate is titled by it. Folded, they are one
// chip over the gates' columns, `names` listing them in order. `legX`: where
// the short line into the gate starts, the right edge of the control's box or
// of the gate before it, so every gate sits on a line whatever the first box's
// place is. `joinable`: Make a Central Box can join it (chart_json's binding
// `joinable`, 16 S70).
function gatesOf(b, mode, layout, chips) {
    if (b.pending || !b.gates || !b.gate_places)
        return []
    var w = layout.box.w
    var pl = b.gate_places
    var kinds = []
    var order = ["mode", "claim", "pause"]
    for (var i = 0; i < order.length; i++) {
        if (pl[order[i]] && b.gates[order[i]])
            kinds.push(order[i])
    }
    if (!kinds.length)
        return []
    var boxRight = b.place ? b.place.x + w : pl[kinds[0]].x
    // A gate is an item (D-16-MOVE-ANY): `id` "<start>/<gate>" selects and moves it, and its
    // saved place counts from its control's box (`origin`, the start's drawn place). The
    // Pause gate (16 S75) is drawn but is not an item: it has no id.
    var origin = b.place || { x: 0, y: 0 }
    var items = kinds.filter(function(kind) { return kind !== "pause" })
    if (chips) {
        var first = pl[kinds[0]]
        var last = pl[kinds[kinds.length - 1]]
        // The folded chip is drawn selected when either gate is; it moves as its first gate.
        var ids = items.map(function(kind) { return b.start + "/" + kind })
        return [{ id: ids.length ? ids[0] : "", ids: ids, origin: origin, start: b.start, gate: "folded",
                  mode: mode, text: "", state: b.gates[kinds[0]].state, names: kinds,
                  x: first.x, y: first.y, w: last.x + w - first.x, legX: boxRight }]
    }
    var out = []
    var legX = boxRight
    for (var k = 0; k < kinds.length; k++) {
        var g = b.gates[kinds[k]]
        var own = kinds[k] === "pause" ? "" : b.start + "/" + kinds[k]
        // `joinable`: Make a Central Box can join it (chart_json's binding `joinable`, 16 S70).
        out.push({ id: own, ids: own ? [own] : [], origin: origin, start: b.start, gate: kinds[k], mode: mode,
                   text: g.text, state: g.state, x: pl[kinds[k]].x, y: pl[kinds[k]].y, w: w, legX: legX,
                   joinable: (b.joinable || []).indexOf(kinds[k]) >= 0 })
        legX = pl[kinds[k]].x + w
    }
    return out
}

// A lane's inherited chip as an item (16 S74; D-16-MOVE-ANY): {id, x, y, w, h} at its
// world place, or null when the lane has none. Three boxes wide.
function chipOf(lane, layout) {
    var c = lane ? lane.inherited : null
    if (!c || !c.place || !c.id)
        return null
    return { id: c.id, x: c.place.x, y: c.place.y, w: layout.box.w * 3, h: layout.box.h }
}

// What is made now (16 S103): per lane the nodes, gates and connections whose
// place meets `rect` (the grown view, chart units), wherever they were moved
// to: [{nodes, gates, connections, chips, central, pieces}]. `central` is the lane's gates
// drawn once and `pieces` the lines into and between them (flow_central.js).
function visible(chart, all, rect, layout, chips) {
    var lanes = []
    for (var i = 0; i < chart.lanes.length; i++)
        lanes.push({ nodes: [], gates: [], connections: [], chips: [], central: [], pieces: [] })
    var bw = layout.box.w
    var bh = layout.box.h
    var seen = {}
    for (var id in all) {
        var n = all[id]
        if (lanes[n.lane] && Hit.intersects(rect, { x: n.x, y: n.y, w: bw, h: bh })) {
            lanes[n.lane].nodes.push(n)
            seen[id] = true
        }
    }
    var central = []
    for (var li = 0; li < chart.lanes.length; li++) {
        var all_gates = Central.gatesOf(chart.lanes[li], layout, chips)
        central.push(all_gates)
        for (var cg = 0; cg < all_gates.length; cg++) {
            if (Hit.intersects(rect, Central.rectOf(all_gates[cg])))
                lanes[li].central.push(all_gates[cg])
        }
        var list = chart.lanes[li].bindings || []
        for (var j = 0; j < list.length; j++) {
            var ps = Central.rowPieces(list[j], all[list[j].start], layout)
            var round = ps.length ? _notPassed(all_gates, list[j]) : []
            for (var pi = 0; pi < ps.length; pi++) {
                ps[pi].pts = Central.routeRound(ps[pi].pts, round)
                if (Hit.intersects(rect, _bounds(ps[pi].pts)))
                    lanes[li].pieces.push(ps[pi])
            }
            var gs = gatesOf(list[j], chart.lanes[li].mode, layout, chips)
            for (var g = 0; g < gs.length; g++) {
                if (Hit.intersects(rect, { x: gs[g].x, y: gs[g].y, w: gs[g].w, h: bh }))
                    lanes[li].gates.push(gs[g])
            }
        }
        var chip = chipOf(chart.lanes[li], layout)
        if (chip)
            lanes[li].chips.push(chip)
    }
    for (var k = 0; k < chart.connections.length; k++) {
        var c = chart.connections[k]
        var from = all[c.from]
        var to = all[c.to]
        if (!from || !to || from.lane !== to.lane)
            continue
        var pts = pathOf(c, from, to, layout)
        if (from.kind === "start" && !c.loop_back)
            pts = Central.routeRound(pts, _notPassed(central[from.lane], from.binding))
        if (seen[c.from] || seen[c.to] || Hit.intersects(rect, _bounds(pts)))
            lanes[from.lane].connections.push({ id: c.id, c: c, pts: pts })
    }
    return lanes
}

// The gates of a lane that the path of `binding` does not pass once: its line
// goes round them (flow_central.js routeRound()).
function _notPassed(gates, binding) {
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

// The connections that cross from one lane into another (a shared box, 16
// S69), in chart places: there are few.
function crossings(chart, all, view, layout) {
    var cross = []
    for (var k = 0; view && k < chart.connections.length; k++) {
        var c = chart.connections[k]
        var from = all[c.from]
        var to = all[c.to]
        if (!from || !to || from.lane === to.lane)
            continue
        var pts = pathOf(c, from, to, layout)
        var sa = pts[0]
        var sb = pts[pts.length - 1]
        var line = [sa, { x: (sa.x + sb.x) / 2, y: sa.y }, { x: (sa.x + sb.x) / 2, y: sb.y }, sb]
        if (Hit.intersects(view, _bounds(line)))
            cross.push({ id: c.id, c: c, pts: line })
    }
    return cross
}

// The view grown by half its size on every side: what is made stays made while
// the view moves inside it, so a scroll does not remake every box.
function margin(view) {
    return { x: view.x - view.w / 2, y: view.y - view.h / 2, w: view.w * 2, h: view.h * 2 }
}

// Whether `view` is still inside the grown view `made` was culled for.
function inside(view, made) {
    return !!made && view.x >= made.x && view.y >= made.y
        && view.x + view.w <= made.x + made.w && view.y + view.h <= made.y + made.h
}

// What is under the point (wx, wy) of the world (chart units): an out point, a
// box ("start", "pending" or "box"), a gate, a connection or empty chart, each
// with the place under the pointer as x, y and the band under it as `lane` (-1:
// none). `made` is visible()'s answer and `crossed` crossings()'s; the point
// and line reach are view pixels at `zoom`. An item is hit wherever it was
// moved to, in a band or not.
function hitAt(made, crossed, frames, layout, zoom, wx, wy) {
    var tol = 5 / zoom
    var li = laneAt(frames, wy)
    var cross = Hit.connectionAt(crossed, wx, wy, tol)
    var L = { nodes: [], gates: [], connections: [], chips: [], central: [], pieces: [] }
    for (var i = 0; i < made.length; i++) {
        L.nodes = L.nodes.concat(made[i].nodes)
        L.gates = L.gates.concat(made[i].gates)
        L.connections = L.connections.concat(made[i].connections)
        L.chips = L.chips.concat(made[i].chips || [])
        L.central = L.central.concat(made[i].central || [])
        L.pieces = L.pieces.concat(made[i].pieces || [])
    }
    var p = Hit.pointAt(L.nodes, wx, wy, layout, 8 / zoom)
    if (p)
        return { kind: "point", node: p.node, point: p.point.name, lane: li, x: wx, y: wy }
    var into = Hit.inPointAt(L.nodes, wx, wy, layout, 8 / zoom)
    if (into)
        return { kind: "inpoint", node: into, lane: li, x: wx, y: wy }
    var n = Hit.nodeAt(L.nodes, wx, wy, layout)
    if (n)
        return { kind: n.kind, node: n, lane: li, x: wx, y: wy }
    // A gate drawn once, its points, and the lines into it: after the boxes,
    // before a path's own gates (a gate takes no selection, 16 S72).
    var cen = Central.hitAt(L.central, wx, wy, 8 / zoom)
    if (cen) {
        cen.lane = li
        cen.x = wx
        cen.y = wy
        return cen
    }
    var row = Central.pieceAt(L.pieces, wx, wy, tol)
    if (row)
        return { kind: "row", start: row.start, lane: li, x: wx, y: wy }
    var g = Hit.gateAt(L.gates, wx, wy, layout)
    if (g)
        return { kind: "gate", gate: g, lane: li, x: wx, y: wy }
    var chip = Hit.chipAt(L.chips, wx, wy)
    if (chip)
        return { kind: "chip", chip: chip, lane: li, x: wx, y: wy }
    var c = Hit.connectionAt(L.connections, wx, wy, tol) || cross
    if (c)
        return { kind: "connection", connection: c.id, lane: li, x: wx, y: wy }
    return { kind: "chart", lane: li, x: wx, y: wy }
}

// The order number drawn on connection `c`: only when its point has two or
// more connections (16 S81; chart_json's `number_shown`), else "". A control's
// box has no point list: its number shows whenever chart_json sends one.
function numberOf(all, c) {
    if (c.number === undefined || c.number === null)
        return ""
    var from = all[c.from]
    if (!from || from.kind !== "box")
        return String(c.number)
    var pts = from.box.points || []
    for (var i = 0; i < pts.length; i++) {
        if (pts[i].name === c.point)
            return pts[i].number_shown ? String(c.number) : ""
    }
    return ""
}

// The label drawn beside the point connection `c` leaves ("short", "long"), or
// "" when that point is not named (a box with one point, a control's box): the
// order number (16 S81) sits past it, never over it (16 S68).
function pointLabelOf(all, c) {
    var from = all[c.from]
    if (!from || from.kind !== "box")
        return ""
    var pts = from.box.points || []
    if (pts.length < 2)
        return ""
    for (var i = 0; i < pts.length; i++) {
        if (pts[i].name === c.point)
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
// through the Wait box" (pathOf(), FlowConnection.qml), then the next row's
// found frame top. The heights are fixed: the words shrink to fit them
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
// The widest line a connection draws (FlowConnection.qml).
var LINE_W = 2
// A loop's line, under the words and that room; its mark and note hang just
// under it (CAPTION_DY below the line's middle), CAPTION_H high, down to
// LOOP_BAND.
var LOOP_Y = NOTE_BAND + EDGE_ROOM + LINE_W / 2
var CAPTION_DY = LINE_W / 2 + 1
var CAPTION_H = 14
var LOOP_BAND = LOOP_Y + CAPTION_DY + CAPTION_H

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

// How far a loop's uprights run beside its boxes (pathOf()).
function loopSide(layout) {
    return layout.box.h / 4
}

// The room the chart keeps right of the furthest part drawn (chartRight()):
// a box's out point reaches 4 units past its edge; clear of the lane's border.
var RIGHT_ROOM = 8

// How far right the chart reaches, in chart units (16 S105, S109): its boxes
// (chart_json's bounds), the live words drawn (`words`, wordRects()), the found
// frames (`found`, pathRect()s), and the lines made (`made`, visible(); a
// loop's uprights where loopClearOf() moves them), with RIGHT_ROOM past them. The chart
// scrolls this far (FlowCanvas.qml chartWidth), so nothing drawn is cut at its
// right edge: live words are never cut (16 S109).
function chartRight(chart, made, words, found, layout) {
    var right = boundsRight(chart)
    for (var i = 0; i < words.length; i++)
        right = Math.max(right, words[i].x + words[i].w)
    for (var f = 0; f < found.length; f++)
        right = Math.max(right, found[f].x + found[f].w)
    for (var l = 0; l < made.length; l++) {
        var cs = made[l].connections
        for (var k = 0; k < cs.length; k++) {
            var pts = cs[k].c.loop_back ? loopClearOf(cs[k].pts, words, made[l], l, layout) : cs[k].pts
            for (var p = 0; p < pts.length; p++)
                right = Math.max(right, pts[p].x + LINE_W / 2)
        }
    }
    return right + RIGHT_ROOM
}

// Where the live words are drawn under the boxes and gates that are made
// (`made`, visible()'s answer), from their drawn widths `widths` (chart units,
// by box id or "<start>/<gate>"; FlowCanvas.qml's liveWords): [{lane, start,
// x, y, w, h}] in chart places, each its words' line in the band.
function wordRects(made, widths, layout) {
    var out = []
    var bh = layout.box.h
    for (var i = 0; i < made.length; i++) {
        var L = made[i]
        for (var j = 0; j < L.nodes.length; j++) {
            var n = L.nodes[j]
            var w = widths[n.id] || 0
            if (w > 0)
                out.push({ lane: i, start: n.kind === "box" ? n.box.binding : n.id,
                           x: n.x, y: n.y + bh + NOTE_TOP, w: w, h: NOTE_H })
        }
        for (var k = 0; k < L.gates.length; k++) {
            var g = L.gates[k]
            var gw = widths[g.start + "/" + g.gate] || 0
            if (gw > 0)
                out.push({ lane: i, start: g.start, x: g.x, y: g.y + bh + NOTE_TOP, w: gw, h: NOTE_H })
        }
    }
    return out
}

// The rectangle round one binding's path in its lane (16 S105): its control's
// box, its gates and the boxes of its band, and their live words (`words`,
// wordRects()), in chart places. Inside its border (`foundEdge(zoom)` wide,
// counted here): at the sides a loop's uprights (pathOf()) and edgeGap() past
// the boxes or their words, whichever reaches further; foundTop() above and
// the band of live words below, so those words sit inside the frame, and the
// row above's band and a loop's run under the row stay outside it. {lane, x,
// y, w, h}, or null when the start is not drawn.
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
        if (b && b.box.binding === start && b.lane === n.lane)
            rects.push({ x: b.x, y: b.y, w: bw, h: bh })
    }
    var r = Zoom.bounds(rects)
    var right = r.x + r.w
    for (var i = 0; words && i < words.length; i++) {
        if (words[i].start === start && words[i].lane === n.lane)
            right = Math.max(right, words[i].x + words[i].w)
    }
    var side = loopSide(layout) + LINE_W / 2 + edgeGap(zoom) + foundEdge(zoom)
    var top = foundTop(zoom)
    var below = NOTE_BAND + foundTop(zoom)
    return { lane: n.lane, x: r.x - side, y: r.y - top, w: right - r.x + 2 * side, h: r.h + top + below }
}

// A Wait box's loop (pathOf()'s six points) with its two uprights moved out
// past any live words (`words`, wordRects()) they would cross in lane `lane`:
// the right one right of them, the left one left of them (16 S79, S109). An
// upright moves only where its way and its run in stay clear of the boxes and
// gates made there (`made`, visible()'s part for the lane).
function loopClearOf(pts, words, made, lane, layout) {
    if (pts.length !== 6 || !words || !words.length)
        return pts
    var right = _uprightOut(pts[1].x, pts[0], pts[2].y, 1, words, made, lane, layout)
    var left = _uprightOut(pts[4].x, pts[5], pts[3].y, -1, words, made, lane, layout)
    if (right === pts[1].x && left === pts[4].x)
        return pts
    return [pts[0], { x: right, y: pts[1].y }, { x: right, y: pts[2].y },
            { x: left, y: pts[3].y }, { x: left, y: pts[4].y }, pts[5]]
}

// Where an upright at `x`, from its run in at `end` (a box's out or in point)
// down to `low`, keeps clear of the words; `x` when the way out is not clear.
function _uprightOut(x, end, low, dir, words, made, lane, layout) {
    var top = Math.min(end.y, low)
    var bottom = Math.max(end.y, low)
    var at = x
    for (var tries = 0; tries <= words.length; tries++) {
        var moved = false
        for (var i = 0; i < words.length; i++) {
            var w = words[i]
            if (w.lane !== lane || w.y >= bottom || w.y + w.h <= top)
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
// `end`, meets a made box or gate.
function _wayBlocked(x, end, top, bottom, made, layout) {
    var bh = layout.box.h
    var up = { x: x - LINE_W / 2, y: top, w: LINE_W, h: bottom - top }
    var run = { x: Math.min(x, end.x) + 1, y: end.y - LINE_W / 2, w: Math.abs(x - end.x) - 2, h: LINE_W }
    var parts = []
    for (var i = 0; made && i < made.nodes.length; i++)
        parts.push({ x: made.nodes[i].x, y: made.nodes[i].y, w: layout.box.w, h: bh })
    for (var k = 0; made && k < made.gates.length; k++)
        parts.push({ x: made.gates[k].x, y: made.gates[k].y, w: made.gates[k].w, h: bh })
    for (var j = 0; j < parts.length; j++) {
        if (Hit.intersects(parts[j], up) || (run.w > 0 && Hit.intersects(parts[j], run)))
            return true
    }
    return false
}
