// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_hit.js" as Hit
.import "flow_zoom.js" as Zoom

// Which parts of the Binding Flow Editor's chart are made, and where each lane
// is drawn (16 S103, S104). Pure: the chart (chart_json parsed), the lanes'
// own scrolls and the view come in as arguments.
//
// Places: chart_json gives every place in chart units, lanes stacked by their
// full heights (R4). On the canvas each lane is drawn at most as tall as the
// chart's visible height less the next lane's title row (user question 15 a),
// and scrolls on its own; "screen" places below are chart units of that drawn
// stack (unzoomed). `chartY()` undoes a lane's scroll, so every x, y the canvas
// sends is a drawn place in chart units again.

// chart_json's `layout` (flow_layout's constants); a chart with none draws
// nothing, so no constant is copied here.
function layoutOf(chart) {
    if (chart && chart.layout && chart.layout.box)
        return chart.layout
    return { box: { w: 0, h: 0 }, chip_below: 0, zoom: { min: 100, max: 100 } }
}

function parse(json) {
    if (!json)
        return { lanes: [], boxes: [], connections: [], size: { w: 0, h: 0 } }
    var c = JSON.parse(json)
    c.lanes = c.lanes || []
    c.boxes = c.boxes || []
    c.connections = c.connections || []
    c.size = c.size || { w: 0, h: 0 }
    return c
}

// A pending control box (a picked control with no binding, 16 S63) has no id
// of its own: it is named by its lane and place in that lane.
function pendingId(lane, n) {
    return "pending:" + lane + ":" + n
}

// Every drawn box by id: {id, kind: "start" | "pending" | "box", lane, x, y,
// origin, box?, binding?}. `origin` is chart_json's drawn point the saved place
// counts from (user question 16 a); a pending control box has none and never
// moves.
function nodes(chart) {
    var out = {}
    for (var i = 0; i < chart.lanes.length; i++) {
        var list = chart.lanes[i].bindings || []
        for (var j = 0; j < list.length; j++) {
            var b = list[j]
            var id = b.pending ? pendingId(i, j) : b.start
            out[id] = { id: id, kind: b.pending ? "pending" : "start", lane: i,
                        x: b.place.x, y: b.place.y, origin: b.origin, binding: b }
        }
    }
    for (var k = 0; k < chart.boxes.length; k++) {
        var bx = chart.boxes[k]
        out[bx.id] = { id: bx.id, kind: "box", lane: bx.lane, x: bx.place.x, y: bx.place.y,
                       origin: bx.origin, box: bx }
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

// Each lane's drawn frame: {index, mode, top, height (chart), screenTop,
// drawnHeight, maxScroll}. viewH and titleRow are in chart units.
function laneFrames(chart, viewH, titleRow) {
    var lanes = chart.lanes
    var out = []
    var screen = lanes.length ? lanes[0].top : 0
    var cap = Math.max(titleRow * 2, viewH - titleRow)
    for (var i = 0; i < lanes.length; i++) {
        var l = lanes[i]
        if (i > 0)
            screen += Math.max(0, l.top - (lanes[i - 1].top + lanes[i - 1].height))
        var drawn = Math.min(l.height, cap)
        out.push({ index: i, mode: l.mode, top: l.top, height: l.height, screenTop: screen,
                   drawnHeight: drawn, maxScroll: Math.max(0, l.height - drawn) })
        screen += drawn
    }
    return out
}

// The drawn stack's height: the lanes as drawn, plus the chart's foot.
function stackHeight(chart, frames) {
    if (!frames.length)
        return chart.size.h
    var last = frames[frames.length - 1]
    var foot = Math.max(0, chart.size.h - (last.top + last.height))
    return last.screenTop + last.drawnHeight + foot
}

function scrollOf(scrolls, i) {
    return (scrolls && scrolls[i]) || 0
}

function screenY(frame, scroll, chartY) {
    return frame.screenTop + chartY - frame.top - scroll
}

function chartY(frame, scroll, sy) {
    return frame.top + sy - frame.screenTop + scroll
}

// The lane whose drawn frame holds screen y `sy`, or -1.
function laneAt(frames, sy) {
    for (var i = 0; i < frames.length; i++) {
        var f = frames[i]
        if (sy >= f.screenTop && sy < f.screenTop + f.drawnHeight)
            return i
    }
    return -1
}

// A screen place as a drawn place (R4): {x, y, lane}; outside every lane the
// place is the screen place (it belongs to no lane).
function toDrawn(frames, scrolls, sx, sy) {
    var i = laneAt(frames, sy)
    if (i < 0)
        return { x: sx, y: sy, lane: -1 }
    return { x: sx, y: chartY(frames[i], scrollOf(scrolls, i), sy), lane: i }
}

// A lane's scroll kept inside its range.
function clampScroll(frame, s) {
    return Math.max(0, Math.min(frame.maxScroll, s))
}

// The scroll that shows chart y `y` (a box's top) in its lane, or the scroll it
// has when the box is in view already.
function scrollToShow(frame, scroll, y, h, titleRow) {
    var top = y - frame.top
    if (top - titleRow >= scroll && top + h <= scroll + frame.drawnHeight)
        return scroll
    return clampScroll(frame, top - (frame.drawnHeight - h) / 2)
}

// How many of a lane's bindings are drawn in its window (16 S104).
function shownBindings(lane, frame, scroll, layout) {
    var n = 0
    var list = lane.bindings || []
    for (var i = 0; i < list.length; i++) {
        var y = list[i].place.y - frame.top
        if (y + layout.box.h > scroll && y < scroll + frame.drawnHeight)
            n++
    }
    return n
}

// The line of one connection from its out point to its target's in point; a
// Wait box's loop back runs under both boxes (16 S79).
function pathOf(c, from, to, layout) {
    var pts = Hit.outPoints(from, layout)
    var p = pts[0]
    for (var i = 0; i < pts.length; i++) {
        if (pts[i].name === c.point)
            p = pts[i]
    }
    var q = Hit.inPoint(to, layout)
    if (!p)
        return []
    if (c.loop_back) {
        var low = Math.max(from.y, to.y) + layout.box.h + layout.box.h / 4
        var g = layout.box.h / 4
        return [{ x: p.x, y: p.y }, { x: p.x + g, y: p.y }, { x: p.x + g, y: low },
                { x: q.x - g, y: low }, { x: q.x - g, y: q.y }, { x: q.x, y: q.y }]
    }
    if (Math.abs(p.y - q.y) < 1 || q.x <= p.x)
        return [{ x: p.x, y: p.y }, { x: q.x, y: q.y }]
    var mid = (p.x + q.x) / 2
    return [{ x: p.x, y: p.y }, { x: mid, y: p.y }, { x: mid, y: q.y }, { x: q.x, y: q.y }]
}

function _bounds(pts) {
    var x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity
    for (var i = 0; i < pts.length; i++) {
        x0 = Math.min(x0, pts[i].x); y0 = Math.min(y0, pts[i].y)
        x1 = Math.max(x1, pts[i].x); y1 = Math.max(y1, pts[i].y)
    }
    return { x: x0, y: y0, w: Math.max(1, x1 - x0), h: Math.max(1, y1 - y0) }
}

// Each lane's window cut to `view` (screen units), in chart units, or null
// where the lane is out of view; `grow` adds that part of the lane's drawn
// height above and below, so a small lane scroll stays inside it.
function windows(frames, scrolls, view, grow) {
    var out = []
    for (var i = 0; i < frames.length; i++) {
        var f = frames[i]
        var y0 = Math.max(f.screenTop, view.y)
        var y1 = Math.min(f.screenTop + f.drawnHeight, view.y + view.h)
        var g = f.drawnHeight * (grow || 0)
        out.push(y1 <= y0 ? null
                 : { x: view.x, y: chartY(f, scrollOf(scrolls, i), y0) - g, w: view.w, h: y1 - y0 + 2 * g })
    }
    return out
}

// Whether every lane window of `now` is inside the grown one `made` was culled for.
function windowsInside(now, made) {
    if (!made || now.length !== made.length)
        return false
    for (var i = 0; i < now.length; i++) {
        if (now[i] && !(made[i] && inside(now[i], made[i])))
            return false
    }
    return true
}

// The gates of one binding as drawn: [{start, gate: "mode" | "claim" |
// "folded", text, state, pause, x, y, w}] (16 S70-S72, S75, S102).
function gatesOf(b, layout, chips) {
    if (b.pending || !b.gates || !b.gate_places)
        return []
    var w = layout.box.w
    var mode = b.gate_places.mode
    var claim = b.gate_places.claim
    if (chips) {
        var right = claim ? claim.x + w : mode.x + w
        return [{ start: b.start, gate: "folded", text: "", state: b.gates.mode.state,
                  pause: !!b.gates.pause, claim: !!claim, x: mode.x, y: mode.y, w: right - mode.x }]
    }
    var pause = !!b.gates.pause
    // The Pause gate goes under the last gate drawn (16 S75).
    var out = [{ start: b.start, gate: "mode", text: b.gates.mode.text, state: b.gates.mode.state,
                 pause: pause && !(claim && b.gates.claim), x: mode.x, y: mode.y, w: w }]
    if (claim && b.gates.claim)
        out.push({ start: b.start, gate: "claim", text: b.gates.claim.text, state: b.gates.claim.state,
                   pause: pause, x: claim.x, y: claim.y, w: w })
    return out
}

// What is made now (16 S103): per lane the nodes, gates and connections whose
// place meets the lane's window (`rects`, windows()'s answer), in chart places,
// so a lane's scroll inside its grown window remakes nothing: [{nodes, gates,
// connections}].
function visible(chart, all, rects, layout, chips) {
    var lanes = []
    for (var i = 0; i < rects.length; i++)
        lanes.push({ nodes: [], gates: [], connections: [] })
    var bw = layout.box.w
    var bh = layout.box.h
    var seen = {}
    for (var id in all) {
        var n = all[id]
        var r = rects[n.lane]
        if (r && Hit.intersects(r, { x: n.x, y: n.y, w: bw, h: bh })) {
            lanes[n.lane].nodes.push(n)
            seen[id] = true
        }
    }
    for (var li = 0; li < chart.lanes.length; li++) {
        var list = chart.lanes[li].bindings || []
        for (var j = 0; j < list.length; j++) {
            var gs = gatesOf(list[j], layout, chips)
            for (var g = 0; g < gs.length; g++) {
                if (rects[li] && Hit.intersects(rects[li], { x: gs[g].x, y: gs[g].y, w: gs[g].w, h: bh }))
                    lanes[li].gates.push(gs[g])
            }
        }
    }
    for (var k = 0; k < chart.connections.length; k++) {
        var c = chart.connections[k]
        var from = all[c.from]
        var to = all[c.to]
        if (!from || !to || from.lane !== to.lane)
            continue
        var pts = pathOf(c, from, to, layout)
        var lr = rects[from.lane]
        if (lr && (seen[c.from] || seen[c.to] || Hit.intersects(lr, _bounds(pts))))
            lanes[from.lane].connections.push({ id: c.id, c: c, pts: pts })
    }
    return lanes
}

// The connections that cross from one lane into another (a shared box, 16
// S69), in screen places, each end in its own lane's drawn window: they follow
// the lanes' scrolls, and there are few.
function crossings(chart, all, frames, scrolls, view, layout) {
    var cross = []
    for (var k = 0; view && k < chart.connections.length; k++) {
        var c = chart.connections[k]
        var from = all[c.from]
        var to = all[c.to]
        if (!from || !to || from.lane === to.lane)
            continue
        var fs = frames[from.lane]
        var ts = frames[to.lane]
        if (!fs || !ts)
            continue
        var pts = pathOf(c, from, to, layout)
        var a = pts[0]
        var b = pts[pts.length - 1]
        var sa = { x: a.x, y: _clampY(fs, screenY(fs, scrollOf(scrolls, from.lane), a.y)) }
        var sb = { x: b.x, y: _clampY(ts, screenY(ts, scrollOf(scrolls, to.lane), b.y)) }
        var line = [sa, { x: (sa.x + sb.x) / 2, y: sa.y }, { x: (sa.x + sb.x) / 2, y: sb.y }, sb]
        if (Hit.intersects(view, _bounds(line)))
            cross.push({ id: c.id, c: c, pts: line })
    }
    return cross
}

function _clampY(frame, y) {
    return Math.max(frame.screenTop, Math.min(frame.screenTop + frame.drawnHeight, y))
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

// What is under the point (wx, wy) of the drawn stack (chart units): an out
// point, a box ("start", "pending" or "box"), a gate, a connection or empty
// chart, each with the drawn place under the pointer as x, y (R4). `made` is
// visible()'s answer and `crossed` crossings()'s; the point and line reach
// are view pixels at `zoom`.
function hitAt(made, crossed, frames, scrolls, layout, zoom, wx, wy) {
    var tol = 5 / zoom
    var cross = Hit.connectionAt(crossed, wx, wy, tol)
    var li = laneAt(frames, wy)
    if (li < 0) {
        if (cross)
            return { kind: "connection", connection: cross.id, lane: -1, x: wx, y: wy }
        return { kind: "chart", lane: -1, x: wx, y: wy }
    }
    var cy = chartY(frames[li], scrollOf(scrolls, li), wy)
    var L = made[li] || { nodes: [], gates: [], connections: [] }
    var p = Hit.pointAt(L.nodes, wx, cy, layout, 8 / zoom)
    if (p)
        return { kind: "point", node: p.node, point: p.point.name, lane: li, x: wx, y: cy }
    var into = Hit.inPointAt(L.nodes, wx, cy, layout, 8 / zoom)
    if (into)
        return { kind: "inpoint", node: into, lane: li, x: wx, y: cy }
    var n = Hit.nodeAt(L.nodes, wx, cy, layout)
    if (n)
        return { kind: n.kind, node: n, lane: li, x: wx, y: cy }
    var g = Hit.gateAt(L.gates, wx, cy, layout)
    if (g)
        return { kind: "gate", gate: g, lane: li, x: wx, y: cy }
    var c = Hit.connectionAt(L.connections, wx, cy, tol) || cross
    if (c)
        return { kind: "connection", connection: c.id, lane: li, x: wx, y: cy }
    return { kind: "chart", lane: li, x: wx, y: cy }
}

// Where the control boxes start (the inherited chips line up with them).
function leftEdge(chart) {
    var x = Infinity
    for (var i = 0; i < chart.lanes.length; i++) {
        var list = chart.lanes[i].bindings || []
        for (var j = 0; j < list.length; j++)
            x = Math.min(x, list[j].place.x)
    }
    return x === Infinity ? 0 : x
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

// The lane scrolls that show the boxes `ids` (16 S105), and the drawn rectangle
// round them (null when none is drawn): {scrolls, rect}.
function bringIntoView(all, frames, scrolls, ids, layout, titleRow) {
    var next = {}
    for (var k in scrolls)
        next[k] = scrolls[k]
    var rects = []
    for (var i = 0; i < ids.length; i++) {
        var n = all[ids[i]]
        if (!n || !frames[n.lane])
            continue
        var f = frames[n.lane]
        next[n.lane] = scrollToShow(f, next[n.lane] || 0, n.y, layout.box.h, titleRow)
        rects.push({ x: n.x, y: screenY(f, next[n.lane], n.y), w: layout.box.w, h: layout.box.h })
    }
    return { scrolls: next, rect: Zoom.bounds(rects) }
}
