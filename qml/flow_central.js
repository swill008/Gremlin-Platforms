// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_hit.js" as Hit

// A gate that several paths pass, drawn once (16 S70-S73, S75, S102; the
// central box, D-6). Pure: chart_json's `central` list and each binding's
// `through` list come in as arguments, every place is in chart units and every
// word is Rust's. A path's line is drawn in pieces that each end at a point, so
// no line enters the box (2.4):
//   1. the control box's out point -> its point on the first such gate;
//   2. a gate's right point -> its point on the next one (Mode, Claim, Pause);
//   3. the last gate's right point -> the boxes: the connection itself, which
//      flow_cull.js pathOf() starts at outOf().
// Pieces 1-2 are drawn lines, not connections: a click there selects nothing.

// The gates drawn once, as made: each gate of chart_json's `central` (one flat
// list, every mode's; `mode` its mode's index in `modes`) with `x`, `y`, `w`,
// `h`, `index` (its place in the list, which a path's `through` names) and
// `chip` added.
function gatesOf(central, layout, chips) {
    var list = central || []
    var out = []
    for (var i = 0; i < list.length; i++) {
        var g = list[i]
        var d = {}
        for (var k in g)
            d[k] = g[k]
        d.index = i
        d.x = g.place.x
        d.y = g.place.y
        d.w = g.size && g.size.w > 0 ? g.size.w : layout.box.w
        d.h = g.size && g.size.h > 0 ? g.size.h : layout.box.h
        d.rows = g.rows || []
        d.chip = !!chips
        out.push(d)
    }
    return out
}

// The gates a path passes once, in drawing order: [{kind, gate, number, left,
// right}], or [].
function throughOf(binding) {
    return binding && binding.through ? binding.through : []
}

// Where a connection from that start begins: the last gate's right point, else
// null (a path that passes no such gate keeps today's out point).
function outOf(binding) {
    var t = throughOf(binding)
    return t.length ? t[t.length - 1].right : null
}

// The two-bend line of the canvas, from p to q; its upright at `elbowX` (a central box's trunk,
// G1) when that lies between them, else in the middle.
function line(p, q, elbowX) {
    if (Math.abs(p.y - q.y) < 1 || q.x <= p.x)
        return [{ x: p.x, y: p.y }, { x: q.x, y: q.y }]
    var mid = elbowX !== undefined && elbowX !== null && elbowX > p.x && elbowX < q.x ? elbowX : (p.x + q.x) / 2
    return [{ x: p.x, y: p.y }, { x: mid, y: p.y }, { x: mid, y: q.y }, { x: q.x, y: q.y }]
}

// Pieces 1-2 of one path: [{start, index, prev, next, pts}]. `prev` is the kind
// of the gate the piece leaves ("" for the control's box), `next` the kind of
// the gate it enters; the light of a piece is its `prev`'s (the box's own when
// ""), as the path lights green up to the gate that held it (2.6). `central` chart_json's list:
// the piece into the first gate drawn once turns on that gate's left trunk (`trunk.left`, G1),
// and a piece into a gate whose row says the path is cut there (row `cut`, 2.5) is `cut`: drawn
// dashed, as a loose leader.
function rowPieces(binding, startNode, layout, central) {
    var t = throughOf(binding)
    if (!t.length || !startNode)
        return []
    var outs = Hit.outPoints(startNode, layout)
    if (!outs.length)
        return []
    var out = []
    for (var i = 0; i < t.length; i++) {
        var from = i === 0 ? outs[0] : t[i - 1].right
        var g = (central || [])[t[i].gate] || null
        var trunk = i === 0 && g && g.trunk ? g.trunk.left : null
        out.push({ start: binding.start, index: i, prev: i === 0 ? "" : t[i - 1].kind, next: t[i].kind,
                   cut: cutInto(g, binding.start, t[i].kind), pts: line(from, t[i].left, trunk) })
    }
    return out
}

// The rectangle of a gate, {x, y, w, h}.
// Whether path `start`'s leader into central box `g` (of kind `kind`) is cut: its row there says
// so (chart_json's row `cut`, 2.5).
function cutInto(g, start, kind) {
    var rows = (g && g.rows) || []
    for (var i = 0; i < rows.length; i++) {
        if (rows[i].start === start && rows[i].cut === kind)
            return true
    }
    return false
}

function rectOf(g) {
    return { x: g.x, y: g.y, w: g.w, h: g.h }
}

function rects(gates) {
    var out = []
    for (var i = 0; i < gates.length; i++)
        out.push(rectOf(gates[i]))
    return out
}

// The point of a gate within `radius` of (px, py), else the gate under it, else
// null: {kind: "centralPoint", gate, start, side: "left" | "right"} or
// {kind: "central", gate}. A point on the gate's edge wins over the gate.
function hitAt(gates, px, py, radius, noPoints) {
    for (var i = gates.length - 1; i >= 0 && !noPoints; i--) {
        var g = gates[i]
        for (var j = 0; j < g.rows.length; j++) {
            var r = g.rows[j]
            var sides = [["left", r.left], ["right", r.right]]
            for (var s = 0; s < 2; s++) {
                var q = sides[s][1]
                var dx = px - q.x
                var dy = py - q.y
                if (dx * dx + dy * dy <= radius * radius)
                    return { kind: "centralPoint", gate: g, start: r.start, side: sides[s][0] }
            }
        }
    }
    for (var k = gates.length - 1; k >= 0; k--) {
        var b = gates[k]
        if (Hit.inRect(px, py, b.x, b.y, b.w, b.h))
            return { kind: "central", gate: b }
    }
    return null
}

// The piece of a path (1-2) within `tol` of (px, py): {kind: "row", start}.
function pieceAt(pieces, px, py, tol) {
    for (var i = pieces.length - 1; i >= 0; i--) {
        if (Hit.onPath(pieces[i].pts, px, py, tol))
            return { kind: "row", start: pieces[i].start }
    }
    return null
}

// Whether the axis-aligned segment a-b crosses the inside of rectangle r.
function _crosses(a, b, r) {
    var x0 = Math.min(a.x, b.x), x1 = Math.max(a.x, b.x)
    var y0 = Math.min(a.y, b.y), y1 = Math.max(a.y, b.y)
    return x1 > r.x && x0 < r.x + r.w && y1 > r.y && y0 < r.y + r.h
}

// A connection's line `pts` that would pass through one of `gates` (the gates
// the path does not pass once, an Xbox-only path at a Claim gate, 2.4) goes
// round it: under it when the path's row is below the gate's middle, else over
// it, in the 40 units between the columns. Lines clear of every gate come back
// unchanged.
function routeRound(pts, gates) {
    var out = pts
    var list = gates.slice().sort(function(a, b) { return a.x - b.x })
    for (var gi = 0; gi < list.length; gi++) {
        var g = list[gi]
        var r = rectOf(g)
        var hit = false
        for (var i = 1; i < out.length && !hit; i++)
            hit = _crosses(out[i - 1], out[i], r)
        if (!hit)
            continue
        var p = out[0]
        var q = out[out.length - 1]
        var under = p.y > g.y + g.h / 2
        var y = under ? g.y + g.h + 8 : g.y - 8
        var left = g.x - 12
        var right = g.x + g.w + 12
        if (p.x >= left || q.x <= right)
            continue
        out = [{ x: p.x, y: p.y }, { x: left, y: p.y }, { x: left, y: y }, { x: right, y: y },
               { x: right, y: q.y }, { x: q.x, y: q.y }]
    }
    return out
}
