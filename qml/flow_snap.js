// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// Copied from the Device Mapping Editor's rig_snap.js, rig_rulers.js and RigGuides.qml by the
// user's choice, 2026-12-24 (D-16-NO-BANDS): not shared, so the Flow Editor can change on its
// own.
//
// The Binding Flow Editor's grid, snap and guides (16 S59, S339, S340), pure: arguments in,
// places out, as flow_world.js. Every place is a world point in chart units. `rects` are the
// other items' rectangles {x, y, w, h} (never the ones being moved); `lines` are the ruler
// guides {xs, ys} (vertical lines' x, horizontal lines' y; chart_json's `guides`).
// Left out of the copy: planes, background pictures' snap points, table packs, groups and draw
// items, hot points, the page's centre and edges (the chart has no page), rotate snap and
// Shift+arrow nudge.

// The grid sizes of View > Grid > Size (the Mapping Editor's), and the default.
var SIZES = [1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 200, 400]
var DEFAULT_SIZE = 8
// How near, in view pixels, a place snaps to an item's edge or a guide (the Mapping Editor's 8),
// and how near a move shows a guide line (its 10).
var REACH_PX = 8
var SLOP_PX = 10

// `w` rounded to the grid (snapWorld); unchanged when snapping is off.
function snapWorld(w, grid, on) {
    if (!on || !(grid >= 1))
        return w
    return Math.round(w / grid) * grid
}

// The nearest of lines within d of v, or v.
function _nearLine(v, lines, d) {
    var best = v
    for (var i = 0; i < lines.length; i++) {
        var dd = Math.abs(v - lines[i])
        if (dd < d) {
            d = dd
            best = lines[i]
        }
    }
    return best
}

function _lines(lines) {
    return { xs: (lines && lines.xs) || [], ys: (lines && lines.ys) || [] }
}

// Where a dragged item's top left `p` lands (snapEnt): with Ctrl held (offHeld) where it is;
// else the nearest within `reach` of the ruler guides and, with Snap to Entities on, of the
// other items' edges and middles; the grid point wins when it is as near (Snap to Grid on).
// With Snap to Entities off: the grid first, then a ruler guide within reach.
function snapPlace(p, rects, grid, snapOn, entOn, offHeld, reach, lines) {
    if (offHeld)
        return { x: p.x, y: p.y }
    var g = _lines(lines)
    if (!entOn) {
        var gx = snapWorld(p.x, grid, snapOn)
        var gy = snapWorld(p.y, grid, snapOn)
        return { x: _nearLine(gx, g.xs, reach), y: _nearLine(gy, g.ys, reach) }
    }
    var xs = g.xs.slice()
    var ys = g.ys.slice()
    var list = rects || []
    for (var i = 0; i < list.length; i++) {
        var r = list[i]
        xs.push(r.x, r.x + r.w, r.x + r.w * 0.5)
        ys.push(r.y, r.y + r.h, r.y + r.h * 0.5)
    }
    function nearest(v, arr) {
        var best = v
        var d = reach
        for (var j = 0; j < arr.length; j++) {
            var dd = Math.abs(v - arr[j])
            if (dd < d) {
                d = dd
                best = arr[j]
            }
        }
        if (snapOn) {
            var gv = snapWorld(v, grid, true)
            if (Math.abs(gv - v) <= d)
                best = gv
        }
        return best
    }
    return { x: nearest(p.x, xs), y: nearest(p.y, ys) }
}

// The guide lines a moved item `box` {x, y, w, h} shows (updateMoveGuides): {x, xKind, y,
// yKind}, x or y null when none. Within `slop` of a line; the best rank wins, then the
// nearest: a ruler guide 0, another item's middle 1, its edges 3. None with Ctrl held; the
// items' only with Snap to Entities on.
function guides(box, rects, entOn, offHeld, slop, lines) {
    var out = { x: null, xKind: "", y: null, yKind: "" }
    if (!box || offHeld)
        return out
    var cx = box.x + box.w * 0.5
    var cy = box.y + box.h * 0.5
    var left = box.x
    var right = box.x + box.w
    var top = box.y
    var bot = box.y + box.h
    var bestX = slop + 1
    var bestY = slop + 1
    var rankX = 9
    var rankY = 9
    function considerX(line, kind, rank, dist) {
        if (dist > slop)
            return
        if (rank < rankX || (rank === rankX && dist < bestX)) {
            out.x = line
            out.xKind = kind
            bestX = dist
            rankX = rank
        }
    }
    function considerY(line, kind, rank, dist) {
        if (dist > slop)
            return
        if (rank < rankY || (rank === rankY && dist < bestY)) {
            out.y = line
            out.yKind = kind
            bestY = dist
            rankY = rank
        }
    }
    // Ruler guides win: they were put there to line things up on.
    var g = _lines(lines)
    var gi
    for (gi = 0; gi < g.xs.length; gi++) {
        considerX(g.xs[gi], "center", 0, Math.abs(cx - g.xs[gi]))
        considerX(g.xs[gi], "left", 0, Math.abs(left - g.xs[gi]))
        considerX(g.xs[gi], "right", 0, Math.abs(right - g.xs[gi]))
    }
    for (gi = 0; gi < g.ys.length; gi++) {
        considerY(g.ys[gi], "center", 0, Math.abs(cy - g.ys[gi]))
        considerY(g.ys[gi], "top", 0, Math.abs(top - g.ys[gi]))
        considerY(g.ys[gi], "bottom", 0, Math.abs(bot - g.ys[gi]))
    }
    if (!entOn)
        return out
    var list = rects || []
    for (var i = 0; i < list.length; i++) {
        var o = list[i]
        if (o.w < 2 || o.h < 2)
            continue
        var oL = o.x
        var oR = o.x + o.w
        var oC = o.x + o.w * 0.5
        var oT = o.y
        var oB = o.y + o.h
        var oM = o.y + o.h * 0.5
        considerX(oC, "center", 1, Math.abs(cx - oC))
        considerX(oL, "left", 3, Math.abs(left - oL))
        considerX(oR, "right", 3, Math.abs(right - oR))
        considerX(oL, "right", 3, Math.abs(right - oL))
        considerX(oR, "left", 3, Math.abs(left - oR))
        considerY(oM, "center", 1, Math.abs(cy - oM))
        considerY(oT, "top", 3, Math.abs(top - oT))
        considerY(oB, "bottom", 3, Math.abs(bot - oB))
        considerY(oT, "bottom", 3, Math.abs(bot - oT))
        considerY(oB, "top", 3, Math.abs(top - oB))
    }
    return out
}

// The top left of `box` put on the guide lines `g` (commitGuideSnap): the line it was shown
// against, by its kind.
function guided(box, g) {
    var nx = box.x
    var ny = box.y
    if (g && g.x !== null && g.x !== undefined) {
        if (g.xKind === "center")
            nx = g.x - box.w * 0.5
        else if (g.xKind === "left")
            nx = g.x
        else if (g.xKind === "right")
            nx = g.x - box.w
    }
    if (g && g.y !== null && g.y !== undefined) {
        if (g.yKind === "center")
            ny = g.y - box.h * 0.5
        else if (g.yKind === "top")
            ny = g.y
        else if (g.yKind === "bottom")
            ny = g.y - box.h
    }
    return { x: nx, y: ny }
}

// ---- ruler guides (rig_rulers.js) -----------------------------------------------------------

// The ruler guide within `reach` of world point (wx, wy) as {axis, index}, or null: "x" a
// vertical guide, "y" a horizontal one.
function guideAt(lines, wx, wy, reach) {
    var g = _lines(lines)
    var i
    for (i = 0; i < g.xs.length; i++) {
        if (Math.abs(wx - g.xs[i]) <= reach)
            return { axis: "x", index: i }
    }
    for (i = 0; i < g.ys.length; i++) {
        if (Math.abs(wy - g.ys[i]) <= reach)
            return { axis: "y", index: i }
    }
    return null
}

// A guide let go at view point (vx, vy) (the chart's view: 0, 0 its top left) goes when it is
// back on its ruler: a vertical guide left of the view (the left ruler), a horizontal one above
// it (the top ruler).
function droppedOnRuler(axis, vx, vy) {
    return axis === "x" ? vx < 0 : vy < 0
}

// The guides as they are drawn while one is held: `held` {axis, index, at} (index -1 a new one
// out of a ruler) in place of its saved place.
function withHeld(lines, held) {
    var g = _lines(lines)
    var out = { xs: g.xs.slice(), ys: g.ys.slice() }
    if (!held)
        return out
    var list = held.axis === "x" ? out.xs : out.ys
    if (held.index >= 0 && held.index < list.length)
        list[held.index] = held.at
    else if (held.index < 0)
        list.push(held.at)
    return out
}

// The grid's drawn step (RigGrid.qml): the size, doubled until at most `most` lines cross
// `span` (so a coarse grid still falls on the size's lines), and every 4th step a major line.
function gridStep(size, span, most) {
    var step = Math.max(1, size)
    while (span / step > most)
        step *= 2
    return step
}
