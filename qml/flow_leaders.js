// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_hit.js" as Hit
.import "flow_central.js" as Central
.import "flow_cull.js" as Cull
.import "flow_values.js" as Values

// The leaders of the Binding Flow Editor's chart (16 S68, S78-S80; to-do 272 L1-L5, L12, L15):
// the one owner of a leader's drawn path, its hit tests and the middle of a segment. Pure:
// chart_json's `leaders` (contract 2.4) and the drawn boxes come in as arguments, every place is
// a world point in chart units. A leader runs from its output end (a box's point, or a free end
// {x, y}) through its spines to its input end (a box's way in, or a free end); segment 0 leaves
// the output end, segment k leaves spine k-1, each drawn by its own shape: "right-angle" (the
// elbow every connection had: level, upright at the middle, level), "straight" or "curved" (the
// Device Mapping Editor's curve through the spines, rig_leaders.js _bezierCtrl). A leader with a
// free end is loose: layout only, drawn dashed and dimmer with an open ring at each free end
// (FlowLeader.qml), never lit. A Wait box's loop back with no spines keeps its loop route.

// How near, in view pixels, a press takes an end or spine handle, and a leader's line.
var HANDLE_PX = 7
var LINE_PX = 5
// The open ring drawn at a free end: its radius in chart units.
var RING_R = 4
// The points a curved segment is drawn and hit with.
var CURVE_STEPS = 16

// chart_json's leaders (contract 2.4): [] when it has none.
function leadersOf(chart) {
    return (chart && chart.leaders) || []
}

// A leader's style with chart_json's defaults filled in (contract 2.4, 2.6): weight in tenths,
// color "" for the theme's line colour.
function styleOf(l) {
    var s = (l && l.style) || {}
    return { weight: s.weight || 15, color: s.color || "", outline: s.outline || "solid",
             head_start: s.head_start || "none", head_end: s.head_end || "none" }
}

// The box id an end names, or "" for a free end.
function boxOf(end) {
    return end && end.box !== undefined && end.box !== null ? String(end.box) : ""
}

// The place a free end names, or null for an end on a box.
function freeOf(end) {
    return end && boxOf(end) === "" && end.x !== undefined ? { x: end.x, y: end.y } : null
}

// Where a binding's or box's point `name` lets its leaders out: the point down the box's right
// edge; a control's box lets them out of its last gate (each gate draws its own line in), or of
// the last central gate its path passes (flow_central.js outOf()). null when it has none.
function outPointOf(node, name, layout) {
    // A gate's one out point (2.8).
    if (node && node.kind === "gate")
        return Hit.outPoints(node, layout)[0]
    var pts = Hit.outPoints(node, layout)
    var p = pts[0]
    for (var i = 0; i < pts.length; i++) {
        if (pts[i].name === (name || ""))
            p = pts[i]
    }
    var gate = node && node.kind !== "box" ? Cull.lastGateOut(node.binding, layout) : null
    if (gate && p)
        p = gate
    if (!p)
        return null
    var o = node.kind === "start" ? Central.outOf(node.binding) : null
    return o ? { x: o.x, y: o.y } : { x: p.x, y: p.y }
}

// A gate leader's output end (contract 2.1): into Mode it leaves the control's own out point
// (the right edge of its box, not its last gate); into Claim the Mode gate's out point.
function gateOutOf(node, layout) {
    var pts = Hit.outPoints(node, layout)
    return pts.length ? { x: pts[0].x, y: pts[0].y } : null
}

// The right-angle line from p to q (16 S68): level to the middle, upright, level; one straight
// line when level already or when q is not right of p. `elbowX` (chart_json's `elbow_x`, 2.5):
// the upright at that x instead of the middle, so a central box's leaders gather on its trunk
// (G1), when it lies between p and q.
function rightAngle(p, q, elbowX) {
    if (Math.abs(p.y - q.y) < 1 || q.x <= p.x)
        return [{ x: p.x, y: p.y }, { x: q.x, y: q.y }]
    var mid = elbowX !== undefined && elbowX !== null && elbowX > p.x && elbowX < q.x ? elbowX : (p.x + q.x) / 2
    return [{ x: p.x, y: p.y }, { x: mid, y: p.y }, { x: mid, y: q.y }, { x: q.x, y: q.y }]
}

// A Wait box's loop back from p (its out point) to q (the in point it loops to), under both
// boxes, LOOP_Y below the lower one, clear of their live words (16 S79).
function loopRoute(p, q, from, to, layout) {
    var low = Math.max(from.y, to.y) + layout.box.h + Cull.LOOP_Y
    var g = Cull.loopSide(layout)
    return [{ x: p.x, y: p.y }, { x: p.x + g, y: p.y }, { x: p.x + g, y: low },
            { x: q.x - g, y: low }, { x: q.x - g, y: q.y }, { x: q.x, y: q.y }]
}

// The line of one connection with no spines from its out point to its target's in point (the
// Action Library's How it flows draws its connections so, LibraryFlowChart.qml): `c` {point,
// loop_back}, `from` and `to` drawn boxes.
function pathOf(c, from, to, layout) {
    var p = outPointOf(from, c.point, layout)
    if (!p)
        return []
    var q = Hit.inPoint(to, layout)
    return c.loop_back ? loopRoute(p, q, from, to, layout) : rightAngle(p, q)
}

// The drawn points of segment k through `knots` ([output end, spines…, input end]); `elbowX`
// the trunk's x for a right-angle segment with no spines (rightAngle()).
function segmentPoints(knots, k, shape, elbowX) {
    var p = knots[k]
    var q = knots[k + 1]
    if (shape === "straight")
        return [{ x: p.x, y: p.y }, { x: q.x, y: q.y }]
    if (shape === "curved")
        return _curve(knots, k)
    return rightAngle(p, q, elbowX)
}

// A curved segment: the Device Mapping Editor's curve through the spines (rig_leaders.js
// _bezierCtrl); at the leader's own ends it leaves and enters level, as a line leaves a point.
function _curve(knots, k) {
    var p1 = knots[k]
    var p2 = knots[k + 1]
    var h = Math.abs(p2.x - p1.x) / 2
    var c1 = k > 0 ? { x: p1.x + (p2.x - knots[k - 1].x) / 6, y: p1.y + (p2.y - knots[k - 1].y) / 6 }
                   : { x: p1.x + h, y: p1.y }
    var c2 = k + 2 < knots.length ? { x: p2.x - (knots[k + 2].x - p1.x) / 6, y: p2.y - (knots[k + 2].y - p1.y) / 6 }
                                  : { x: p2.x - h, y: p2.y }
    var out = []
    for (var i = 0; i <= CURVE_STEPS; i++) {
        var t = i / CURVE_STEPS
        var u = 1 - t
        out.push({ x: u * u * u * p1.x + 3 * u * u * t * c1.x + 3 * u * t * t * c2.x + t * t * t * p2.x,
                   y: u * u * u * p1.y + 3 * u * u * t * c1.y + 3 * u * t * t * c2.y + t * t * t * p2.y })
    }
    return out
}

// The segments from `a` through `spines` to `b`: [{shape, pts}], `first` the shape of segment 0
// and each spine's `shape` the one of the segment leaving it.
function segmentsOf(a, b, first, spines, elbowX) {
    var knots = [a]
    var shapes = [first || "right-angle"]
    for (var i = 0; i < spines.length; i++) {
        knots.push({ x: spines[i].x, y: spines[i].y })
        shapes.push(spines[i].shape || "right-angle")
    }
    knots.push(b)
    var out = []
    for (var k = 0; k + 1 < knots.length; k++)
        out.push({ shape: shapes[k], pts: segmentPoints(knots, k, shapes[k], spines.length ? null : elbowX) })
    return out
}

// The segments' points as one line, each joint once.
function _joined(segs) {
    var out = []
    for (var i = 0; i < segs.length; i++) {
        var pts = segs[i].pts
        for (var j = i > 0 ? 1 : 0; j < pts.length; j++)
            out.push(pts[j])
    }
    return out
}

// A drawn box where it is drawn now: `place(id, x, y)` is the canvas's movedPlace, so a box a
// drag moves takes its leaders with it (L3).
function _moved(node, place) {
    if (!node || !place)
        return node || null
    var at = place(node.id, node.x, node.y)
    if (!at || (at.x === node.x && at.y === node.y))
        return node
    var out = {}
    for (var k in node)
        out[k] = node[k]
    out.x = at.x
    out.y = at.y
    return out
}

// One leader as drawn: {id, l, a, b, spines, segs, pts, loose, faint, loopBack, fromBox, toBox}, or
// null when an end's box is not drawn. `nodes` are flow_cull.js nodes(); `round` the gates drawn
// once a control's line goes round (flow_cull.js notPassed()); `drag` the canvas's drag: an end
// or a spine being dragged is drawn at the pointer (flow_drag.js).
function lineOf(l, nodes, layout, place, round, drag) {
    var fromBox = boxOf(l.from)
    var toBox = boxOf(l.to)
    // A gate leader's ends are on the path's own gates (flow_cull.js endNode(), 2.1).
    var from = fromBox ? _moved(Cull.endNode(nodes, fromBox, layout), place) : null
    var to = toBox ? _moved(Cull.endNode(nodes, toBox, layout), place) : null
    if ((fromBox && !from) || (toBox && !to))
        return null
    var a = !from ? freeOf(l.from) : l.gate ? gateOutOf(from, layout) : outPointOf(from, l.from.point, layout)
    var b = to ? Hit.inPoint(to, layout) : freeOf(l.to)
    var spines = (l.spines || []).map(function(s) { return { x: s.x, y: s.y, shape: s.shape || "right-angle" } })
    var dragged = !!drag && drag.leader === l.id && drag.started
    if (dragged && drag.kind === "end") {
        if (drag.end === "output")
            a = { x: drag.x, y: drag.y }
        else
            b = { x: drag.x, y: drag.y }
    } else if (dragged && drag.kind === "spine" && spines[drag.index]) {
        spines[drag.index] = { x: drag.x, y: drag.y, shape: spines[drag.index].shape }
    }
    if (!a || !b)
        return null
    var loopBack = !!l.loop_back && !spines.length && !!from && !!to && !(dragged && drag.kind === "end")
    var segs = loopBack ? [{ shape: "loop", pts: loopRoute(a, b, from, to, layout) }]
                        : segmentsOf(a, b, l.first, spines, l.elbow_x)
    // A control's line with no spines goes round the gates drawn once its path does not pass.
    if (!loopBack && !spines.length && from && from.kind === "start" && !l.gate && segs[0].shape === "right-angle" && round)
        segs[0] = { shape: "right-angle", pts: Central.routeRound(segs[0].pts, round(from.binding)) }
    return { id: l.id, l: l, a: a, b: b, spines: spines, segs: segs, pts: _joined(segs),
             loose: !!l.loose || !from || !to, faint: Cull.dimOf(l), loopBack: loopBack, fromBox: fromBox, toBox: toBox }
}

// The gates drawn once a control's line goes round, by its binding (lineOf()'s `round`):
// `chips` folds them as the chart does.
function rounder(chart, layout, chips) {
    var central = Central.gatesOf((chart && chart.central) || [], layout, chips)
    return function(binding) { return Cull.notPassed(central, binding) }
}

// Every made leader as drawn (lineOf()), in chart_json's order: `leaders` flow_cull.js
// visible()'s made ones, `round` rounder()'s answer.
function lines(leaders, nodes, layout, round, place, drag) {
    var out = []
    for (var i = 0; i < leaders.length; i++) {
        var line = lineOf(leaders[i], nodes, layout, place, round, drag)
        if (line)
            out.push(line)
    }
    return out
}

// The line a draw drag shows (16 S78; L5): from the output end (the pressed point, or the
// candidate's point the other way) to the input end (the candidate's way in, or the pointer),
// right-angle, as a new leader is drawn.
function previewOf(drag, nodes, layout) {
    if (!drag || drag.kind !== "draw" || !drag.started)
        return []
    var at = { x: drag.x, y: drag.y }
    var ring = drag.to ? drag.ring : null
    if (!drag.reverse)
        return rightAngle({ x: drag.x0, y: drag.y0 }, ring || at)
    var into = Cull.endNode(nodes, drag.into, layout)
    var q = into ? Hit.inPoint(into, layout) : { x: drag.x0, y: drag.y0 }
    return rightAngle(ring || at, q)
}

// The ends and spines a press can take: a selected leader's end handles and spines, and every
// loose leader's free ends (drawn with their open ring). Topmost (last drawn) first:
// {kind: "leaderEnd", leader, end, attached, other, x, y} or {kind: "spine", leader, index, x, y}.
function handleAt(lines, sel, wx, wy, reach) {
    function near(p) {
        return (p.x - wx) * (p.x - wx) + (p.y - wy) * (p.y - wy) <= reach * reach
    }
    for (var i = lines.length - 1; i >= 0; i--) {
        var m = lines[i]
        if (m.faint)
            continue
        var chosen = !!sel && !!sel.leaders && !!sel.leaders[m.id]
        var outFree = m.fromBox === ""
        var inFree = m.toBox === ""
        if ((chosen || outFree) && near(m.a))
            return { kind: "leaderEnd", leader: m.id, end: "output", attached: !outFree,
                     other: { box: m.toBox, point: "" }, x: wx, y: wy }
        if ((chosen || inFree) && near(m.b))
            return { kind: "leaderEnd", leader: m.id, end: "input", attached: !inFree,
                     other: { box: m.fromBox, point: m.fromBox ? (m.l.from.point || "") : "" }, x: wx, y: wy }
        for (var k = 0; chosen && k < m.spines.length; k++) {
            if (near(m.spines[k]))
                return { kind: "spine", leader: m.id, index: k, x: wx, y: wy }
        }
    }
    return null
}

// The topmost leader whose line is within `tol` of (wx, wy): {kind: "leader", leader, segment,
// x, y}, or null. A faint leader (Show Only a Mode) takes no hit.
function lineAt(lines, wx, wy, tol) {
    for (var i = lines.length - 1; i >= 0; i--) {
        var m = lines[i]
        if (m.faint)
            continue
        for (var k = 0; k < m.segs.length; k++) {
            if (Hit.onPath(m.segs[k].pts, wx, wy, tol))
                return { kind: "leader", leader: m.id, segment: m.loopBack ? 0 : k, x: wx, y: wy }
        }
    }
    return null
}

// What is under (wx, wy) with the leaders counted (16 S78; L15): `base` is flow_cull.js hitAt()'s
// answer. A selected leader's end handle sits on its box's point and is taken before it (so an
// end can be dragged off its point, L2); then the points; then the other handles (a free end, a
// selected leader's spine); then what `base` found (a box, a gate…); a leader's line only where
// `base` found empty chart.
function hitOver(base, lines, sel, zoom, wx, wy, chips) {
    // Below the chip zoom a press on a chip is the chip's: no end handle, spine handle or line takes it
    // (67 a, 68 a).
    if (chips && (base.kind === "box" || base.kind === "start" || base.kind === "pending" || base.kind === "gate"
                  || base.kind === "central" || base.kind === "chip"))
        return base
    var reach = HANDLE_PX / zoom
    var h = handleAt(lines, sel, wx, wy, reach)
    if (h && h.kind === "leaderEnd" && h.attached)
        return h
    if (base.kind === "point")
        return gateLeaderEndAt(base, lines, wx, wy) || base
    if (base.kind === "inpoint")
        return base
    if (h)
        return h
    if (base.kind !== "chart")
        return base
    return lineAt(lines, wx, wy, LINE_PX / zoom) || base
}

// A press on a control's out point while its Mode leader is whole takes that leader's output end
// (36 a), and on a Mode gate's out point its Claim leader's (2.6): the leaderEnd hit for it, or
// null (no such leader drawn, or its output end is free: the press draws a new one).
function gateLeaderEndAt(base, lines, wx, wy) {
    var n = base.node
    if (!n || (n.kind !== "start" && !(n.kind === "gate" && n.gate === "mode")))
        return null
    var id = n.kind === "start" ? n.id + "/into-mode" : n.start + "/into-claim"
    for (var i = 0; i < lines.length; i++) {
        var m = lines[i]
        if (m.id === id && m.fromBox === n.id && !m.faint)
            return { kind: "leaderEnd", leader: m.id, end: "output", attached: true,
                     other: { box: m.toBox, point: "" }, x: wx, y: wy }
    }
    return null
}

// The leader a hit is on ("" for none): what hover highlights (L15).
function leaderOfHit(hit) {
    return hit && (hit.kind === "leader" || hit.kind === "leaderEnd" || hit.kind === "spine") ? hit.leader : ""
}

// The point halfway along `pts`, by length.
function _halfway(pts) {
    var total = 0
    for (var i = 1; i < pts.length; i++)
        total += Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y)
    var left = total / 2
    for (var j = 1; j < pts.length; j++) {
        var d = Math.hypot(pts[j].x - pts[j - 1].x, pts[j].y - pts[j - 1].y)
        if (d >= left && d > 0) {
            var t = left / d
            return { x: pts[j - 1].x + (pts[j].x - pts[j - 1].x) * t, y: pts[j - 1].y + (pts[j].y - pts[j - 1].y) * t }
        }
        left -= d
    }
    return pts.length ? { x: pts[0].x, y: pts[0].y } : null
}

// The middle of segment `segment` of leader `id` as drawn now (a world point, rounded), or null:
// where Add Straight Spine and Add Curved Spine put the spine (MENUS, contract 3). Out of range:
// the middle of the whole leader.
function midOf(lines, id, segment) {
    for (var i = 0; i < lines.length; i++) {
        if (lines[i].id !== id)
            continue
        var s = lines[i].segs[segment]
        var p = _halfway(s ? s.pts : lines[i].pts)
        return p ? { x: Math.round(p.x), y: Math.round(p.y) } : null
    }
    return null
}

// What a spine or a free end snaps to with Snap to Entities on (L12): the boxes' edges and
// middles (`nodes`, flow_cull.js made nodes), their points, and the other spines' x and y, as
// rectangles flow_snap.js snapPlace() takes (a point is one of no size). `skip` is the leader
// being dragged: its own spines are left out.
function snapTargets(nodes, lines, layout, skip) {
    var out = []
    for (var i = 0; i < nodes.length; i++) {
        var n = nodes[i]
        if (Cull.dimOf(n))
            continue
        // Its drawn edges: a sized box's, a chip's below the chip zoom (LG6, Values.widthOf()).
        out.push({ x: Values.leftOf(n, layout), y: n.y, w: Values.widthOf(n, layout), h: layout.box.h })
        var pts = Hit.outPoints(n, layout)
        for (var j = 0; j < pts.length; j++)
            out.push({ x: pts[j].x, y: pts[j].y, w: 0, h: 0 })
        if (n.kind === "box") {
            var q = Hit.inPoint(n, layout)
            out.push({ x: q.x, y: q.y, w: 0, h: 0 })
        }
    }
    for (var k = 0; k < lines.length; k++) {
        if (lines[k].id === skip)
            continue
        for (var s = 0; s < lines[k].spines.length; s++)
            out.push({ x: lines[k].spines[s].x, y: lines[k].spines[s].y, w: 0, h: 0 })
    }
    return out
}

// An arrowhead at the start (`atStart`) or the end of `pts`: [tip, left, right], `size` long,
// pointing along the line's last stretch; [] when the line has no length there.
function headOf(pts, atStart, size) {
    if (!pts || pts.length < 2)
        return []
    var tip = atStart ? pts[0] : pts[pts.length - 1]
    var from = null
    for (var i = 1; i < pts.length && !from; i++) {
        var p = atStart ? pts[i] : pts[pts.length - 1 - i]
        if (Math.hypot(p.x - tip.x, p.y - tip.y) > 0.5)
            from = p
    }
    if (!from)
        return []
    var d = Math.hypot(tip.x - from.x, tip.y - from.y)
    var ux = (tip.x - from.x) / d
    var uy = (tip.y - from.y) / d
    var bx = tip.x - ux * size
    var by = tip.y - uy * size
    var w = size * 0.5
    return [{ x: tip.x, y: tip.y }, { x: bx - uy * w, y: by + ux * w }, { x: bx + uy * w, y: by - ux * w }]
}
