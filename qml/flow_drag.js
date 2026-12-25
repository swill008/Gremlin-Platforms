// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_select.js" as Select
.import "flow_hit.js" as Hit

// The Binding Flow Editor's drags as a small state machine (16 S78, S79, S82,
// S96, S200-S203; leaders L1-L5, L12). Pure: each step takes the state and answers the next one;
// a drag's end answers the declared action to run ({id, args}, R2) or null, so
// the canvas runs at most one id per drag. Every x, y is a drawn place in chart
// units (R4). Copied from rig_pointer.js (the move and drag state) and written
// again; rig_*.js is never imported.

// A press moves this far (view pixels) before it counts as a drag.
var START_PX = 4

function idle() {
    return { kind: "" }
}

// A leader drawn from an out point (16 S78; L5): a line follows the pointer from the point.
// `pending`: the binding the point belongs to when it is a picked control with no binding yet
// (16 S63), as {device, control, mode}; else null.
function startDraw(from, point, pending, x, y, scale) {
    return { kind: "draw", reverse: false, into: "", from: from, point: point, pending: pending,
             x0: x, y0: y, x: x, y: y, to: "", ring: null, refused: "", free: false,
             started: false, scale: scale || 1 }
}

// A leader drawn the other way (16 S78): from the way in of box `into` to a box's (or a
// control's box's) out point; the candidate under the pointer fills `from`, `point` and
// `pending`.
function startDrawBack(into, x, y, scale) {
    return { kind: "draw", reverse: true, into: into, from: "", point: "", pending: null,
             x0: x, y0: y, x: x, y: y, to: "", ring: null, refused: "", free: false,
             started: false, scale: scale || 1 }
}

// An end of leader `leader` dragged by its handle (L2, L5): `end` "output" | "input",
// `attached` whether it is on a point now, `other` the end that stays ({box, point}, box "" when
// free). The input end looks for a box's way in, the output end for an out point.
function startEnd(leader, end, attached, other, x, y, scale) {
    return { kind: "end", leader: leader, end: end, attached: !!attached, other: other || { box: "", point: "" },
             reverse: end === "output", into: end === "output" ? (other ? other.box : "") : "",
             from: end === "input" ? (other ? other.box : "") : "", point: end === "input" && other ? other.point : "",
             pending: null, x0: x, y0: y, x: x, y: y, to: "", ring: null, refused: "", free: false,
             started: false, scale: scale || 1 }
}

// A spine of leader `leader` dragged (L1, L12).
function startSpine(leader, index, x, y, scale) {
    return { kind: "spine", leader: leader, index: index, x0: x, y0: y, x: x, y: y,
             started: false, scale: scale || 1 }
}

// The pointer at (x, y): the drag has started once it moved START_PX view pixels.
function pointer(state, x, y) {
    var s = _copy(state)
    s.x = x
    s.y = y
    if (s.scale !== undefined && (Math.abs(x - s.x0) * s.scale >= START_PX || Math.abs(y - s.y0) * s.scale >= START_PX))
        s.started = true
    return s
}

// The other end under `hit` (flow_cull.js hitAt, never a leader's) for a draw or an end drag:
// {to, from, point, pending, ring} with `to` the box to highlight and `ring` the point ringed
// green (or red when refused), or null. One way the end is another action box's way in (its
// point or its body); the other way a box or control's box with an out point, at the point
// nearest the pointer. `modes` are chart_json's: a picked control's binding goes in its own
// box's mode.
function candidate(state, hit, layout, modes) {
    // A path's own Mode or Claim gate takes a gate leader's ends (2.8): its in point one way, its
    // out point the other.
    var n = hit.node || (hit.kind === "gate" && !hit.gate.chip ? hit.gate.node : null)
    if (!n)
        return null
    if (!state.reverse) {
        if ((n.kind !== "box" && n.kind !== "gate") || n.id === state.from)
            return null
        return { to: n.id, from: state.from, point: state.point, pending: state.pending, ring: Hit.inPoint(n, layout) }
    }
    if (n.id === state.into)
        return null
    var out = Hit.nearestOut(n, hit.x, hit.y, layout)
    if (!out)
        return null
    var pending = n.kind === "pending" ? pendingOf(n, modes) : null
    if (pending && state.kind === "end")
        return null
    return { to: n.id, from: pending ? "" : n.id, point: out.name, pending: pending, ring: { x: out.x, y: out.y },
             gates: pathGates(n) }
}

// What checkConnection is asked for a candidate: [from, point, to], or null (none, a picked
// control with no binding yet, or an end whose other end is free: nothing to check). A
// connection from a path's last gate is its control's (2.6): asked as from the control.
function checkArgs(state, cand) {
    if (!cand || cand.pending)
        return null
    var to = state.reverse ? state.into : cand.to
    if (!cand.from || !to)
        return null
    var g = gateOf(cand.from)
    return g ? [g.start, "", to] : [cand.from, cand.point, to]
}

// The words of 2.6 (status bar and refusal, exact).
var THROUGH_GATES = "A path goes through its Mode and Claim gates."
var INTO_MODE = "A control's leader goes into its own Mode gate."
var INTO_CLAIM = "A Mode gate's leader goes into its own Claim gate."

// {start, gate} of a gate id "<start>/mode" | "<start>/claim", or null.
function gateOf(id) {
    var m = /^(.*)\/(mode|claim)$/.exec(String(id || ""))
    return m ? { start: m[1], gate: m[2] } : null
}

// {start, gate} of a gate leader id "<start>/into-mode" | "<start>/into-claim", or null.
function gateLeaderOf(id) {
    var m = /^(.*)\/into-(mode|claim)$/.exec(String(id || ""))
    return m ? { start: m[1], gate: m[2] } : null
}

// The own gates of the path a node is on (a control box or one of its gates): their ids in
// order ("<start>/mode", then "<start>/claim" while the path has one), [] when it draws none.
function pathGates(node) {
    var b = node ? node.binding : null
    if (!b || b.pending || !b.gates || !b.gate_places)
        return []
    return ["mode", "claim"].filter(function(k) { return !!b.gates[k] && !!b.gate_places[k] })
                            .map(function(k) { return b.start + "/" + k })
}

// What the path's order refuses for a line from `from` (a control or a gate id) to `to` (a box
// or a gate id), with `gates` the path's own gates (pathGates()): the sentence of 2.6, "" when
// it fits (a gate leader into its own next gate), or null when the gates have nothing to say
// (a connection from the last gate, or a path with no gates of its own: checkConnection asks).
function pathRefusal(from, to, gates) {
    if (!gates.length || !from || !to)
        return null
    var last = gates[gates.length - 1]
    var next = from === last ? "" : gates.indexOf(from) >= 0 ? gates[gates.indexOf(from) + 1] : gates[0]
    if (from === last && !gateOf(to))
        return null
    if (to === next)
        return ""
    if (!gateOf(to))
        return THROUGH_GATES
    return gateOf(from) ? INTO_CLAIM : INTO_MODE
}

// The refusal for the candidate under a draw or an end drag (16 S79): the path's order first
// (pathRefusal(); a gate leader's end goes back only on its own spot, 2.6), else `check(from,
// point, to)` (the editor's checkConnection) on checkArgs(); "" when it fits.
function refusalFor(state, cand, check) {
    if (!cand || !cand.to)
        return ""
    var gl = state.kind === "end" ? gateLeaderOf(state.leader) : null
    if (gl) {
        var own = state.end === "output" ? (gl.gate === "mode" ? gl.start : gl.start + "/mode")
                                         : gl.start + "/" + gl.gate
        return cand.to === own ? "" : gl.gate === "mode" ? INTO_MODE : INTO_CLAIM
    }
    var from = state.reverse ? cand.from : state.from
    var to = state.reverse ? state.into : cand.to
    var said = pathRefusal(from, to, (state.reverse ? cand.gates : state.gates) || [])
    if (said !== null)
        return said
    var a = checkArgs(state, cand)
    return a && check ? (check(a[0], a[1], a[2]) || "") : ""
}

// Over a candidate (null for none) with the refusal sentence checkConnection answered for it
// ("" when it fits, 16 S79).
function over(state, cand, refused) {
    var s = _copy(state)
    s.to = cand ? cand.to : ""
    s.ring = cand ? cand.ring : null
    s.refused = s.to ? (refused || "") : ""
    if (s.reverse) {
        s.from = cand ? cand.from : ""
        s.point = cand ? cand.point : ""
        s.pending = cand ? cand.pending : null
    }
    return s
}

// Whether the pointer is over empty chart, where a free end can be let go (L2, L5).
function overEmpty(state, empty) {
    var s = _copy(state)
    s.free = !!empty
    return s
}

// The one call a draw runs when the mouse is let go (16 S78-S80; L5): on a box's way in (or
// its out point the other way) `leader.draw` with both ends, and the place it was let go as the
// let-go end's free place, so a refused fit leaves that end free there (Rust sends the sentence
// to the status bar, 16 S80); on empty chart `leader.draw` with that end free; elsewhere none. A
// picked control with no binding yet adds its binding on a box (`binding.add`, 16 S63) and has
// no free end.
function finishDraw(state) {
    if (state.kind !== "draw" || !state.started)
        return null
    var x = Math.round(state.x)
    var y = Math.round(state.y)
    if (state.pending) {
        if (!state.to)
            return null
        var into = state.reverse ? state.into : state.to
        return { id: "binding.add", args: { device: state.pending.device, control: state.pending.control,
                                            mode: state.pending.mode, to: into } }
    }
    if (!state.reverse) {
        if (state.to)
            return { id: "leader.draw", args: { from_box: state.from, from_point: _fromPoint(state.from, state.point, state.to),
                                                to_box: state.to, to_x: x, to_y: y } }
        return state.free ? { id: "leader.draw", args: { from_box: state.from, from_point: state.point,
                                                         to_x: x, to_y: y } } : null
    }
    if (state.to)
        return { id: "leader.draw", args: { from_box: state.from, from_point: _fromPoint(state.from, state.point, state.into),
                                            to_box: state.into, from_x: x, from_y: y } }
    return state.free ? { id: "leader.draw", args: { to_box: state.into, from_x: x, from_y: y } } : null
}

// The point a line leaves `from` by: a control's leader into a gate leaves its point "out"
// (contract 2.1), every other line the point pressed.
function _fromPoint(from, point, to) {
    return gateOf(to) && !gateOf(from) ? "out" : point
}

// The one call an end drag runs (L2, L5): on a box's way in (or out point) `leader.reconnect`
// with the place let go, so a refused fit leaves the end free there; on empty chart
// `leader.moveEnd` (an attached end is detached there); elsewhere, or a click, none.
function finishEnd(state) {
    if (state.kind !== "end" || !state.started)
        return null
    var x = Math.round(state.x)
    var y = Math.round(state.y)
    if (state.to) {
        var args = { id: state.leader, end: state.end, box: state.to, x: x, y: y }
        if (state.end === "output")
            args.point = gateLeaderOf(state.leader) ? "out" : state.point
        return { id: "leader.reconnect", args: args }
    }
    return state.free ? { id: "leader.moveEnd", args: { id: state.leader, end: state.end, x: x, y: y } } : null
}

// The one call a spine drag runs: `leader.spine.move` where it was let go (snapped by the canvas).
function finishSpine(state) {
    if (state.kind !== "spine" || !state.started)
        return null
    return { id: "leader.spine.move", args: { id: state.leader, index: state.index,
                                              x: Math.round(state.x), y: Math.round(state.y) } }
}

// A resize of item `id` by its handle `handle` (16 S-resize, G2; flow_hit.js handleAt()): `rect`
// the item as drawn {x, y, w, h}, `min` its smallest size (flow_values.js minSize()), `origin`
// a gate's control box's drawn place (its saved place counts from it, as a move's).
function startResize(id, handle, rect, min, origin, x, y, scale) {
    return { kind: "resize", id: id, handle: handle, rect0: rect, rect: rect, min: min,
             origin: origin || { x: 0, y: 0 }, x0: x, y0: y, x: x, y: y, started: false, scale: scale || 1 }
}

// The pointer at (x, y) during a resize: an edge changes one side, a corner both; the left and
// top sides move the place too; never smaller than `min`.
function resizeTo(state, x, y) {
    var s = pointer(state, x, y)
    var r = s.rect0
    var h = s.handle
    var dx = x - s.x0
    var dy = y - s.y0
    var left = r.x, top = r.y, right = r.x + r.w, bottom = r.y + r.h
    if (h.indexOf("w") >= 0)
        left = Math.min(r.x + dx, right - s.min.w)
    if (h.indexOf("e") >= 0)
        right = Math.max(right + dx, left + s.min.w)
    if (h.indexOf("n") >= 0)
        top = Math.min(r.y + dy, bottom - s.min.h)
    if (h.indexOf("s") >= 0)
        bottom = Math.max(bottom + dy, top + s.min.h)
    s.rect = { x: left, y: top, w: right - left, h: bottom - top }
    return s
}

// The one `box.resize` a handle drag runs, at release (one Undo step, 31 a): the drawn place
// (a gate's less its control box's, as box.move), the sides the handle changed, `selection`
// (the selected items of its type take the same new size, LG10 60 a) and `invert` (Alt was held
// as it was let go, LG8 58 a); a click runs none.
function finishResize(state) {
    if (state.kind !== "resize" || !state.started)
        return null
    var r = state.rect
    var args = { id: state.id, x: Math.round(r.x - state.origin.x), y: Math.round(r.y - state.origin.y) }
    if (state.handle.indexOf("e") >= 0 || state.handle.indexOf("w") >= 0)
        args.w = Math.round(r.w)
    if (state.handle.indexOf("n") >= 0 || state.handle.indexOf("s") >= 0)
        args.h = Math.round(r.h)
    args.selection = true
    args.invert = !!state.invert
    return { id: "box.resize", args: args }
}

// A resize drag with Alt held as it is let go (`alt`): Auto-Adjust the other way for it (LG8,
// 58 a). Any other drag as it is.
function withInvert(state, alt) {
    if (state.kind !== "resize")
        return state
    var out = {}
    for (var k in state)
        out[k] = state[k]
    out.invert = !!alt
    return out
}

// A move of `ids` (the selection, or the grabbed box alone) by the box
// `grabbed` ({id, x, y, origin?}: its drawn place and, for a gate, its control
// box's drawn place, which its saved place counts from).
// A central box moves the same way, with the selection (`grabbed.id`
// "central/<id>", 16 S72, question 37 a); its place is a plain world point, so
// it has no origin.
function startMove(ids, grabbed, x, y, scale) {
    return { kind: "move", ids: ids, grabbed: grabbed, x0: x, y0: y, dx: 0, dy: 0,
             started: false, scale: scale || 1 }
}

function moveTo(state, x, y) {
    var s = _copy(state)
    s.dx = x - s.x0
    s.dy = y - s.y0
    if (Math.abs(s.dx) * s.scale >= START_PX || Math.abs(s.dy) * s.scale >= START_PX)
        s.started = true
    return s
}

// Where a moved box is drawn now.
function movedPlace(state, id, x, y) {
    if (state.kind !== "move" || !state.started || state.ids.indexOf(id) < 0)
        return { x: x, y: y }
    return { x: x + state.dx, y: y + state.dy }
}

// The one `box.move` a drag runs, on release only (16 S96: one step per
// drag), for the grabbed box (13 S171): its drawn point on the world as it is
// (D-16-WORLD-CANVAS; 13 S125, answer 3a), a gate's less its control box's
// (`origin`; arithmetic only), a central box's its drawn place. Rust takes off
// the column a box is drawn right of its place while paused (16 S75) and moves
// the rest of the selection by the same offset (`move_box`, 2.1).
function finishMove(state) {
    if (state.kind !== "move" || !state.started || (state.dx === 0 && state.dy === 0))
        return null
    var g = state.grabbed
    var o = g.origin || { x: 0, y: 0 }
    return { id: "box.move", args: { box: g.id, x: Math.round(g.x + state.dx - o.x),
                                     y: Math.round(g.y + state.dy - o.y) } }
}

// A band on empty chart (16 S82).
function startBand(x, y, add, scale) {
    return { kind: "band", x0: x, y0: y, x: x, y: y, add: !!add, started: false, scale: scale || 1 }
}

function bandTo(state, x, y) {
    return pointer(state, x, y)
}

// A band that never grew is a click on empty chart: select nothing (unless
// Ctrl was held). `top` and `bottom` are the band's corners as drawn places.
function finishBand(state, top, bottom) {
    if (state.kind !== "band")
        return null
    if (!state.started)
        return state.add ? null : { id: "select.none", args: {} }
    return { id: "select.area", args: { x: Math.round(Math.min(top.x, bottom.x)),
                                        y: Math.round(Math.min(top.y, bottom.y)),
                                        width: Math.round(Math.abs(bottom.x - top.x)),
                                        height: Math.round(Math.abs(bottom.y - top.y)) } }
}

// A library row over the chart (16 S200, S202, S203): a target only on empty
// chart (`onto` ""), on an in-point of a box, which counts as empty chart there
// (16 S192: onto an open end of another flow nothing is connected; detail 3.10 b),
// or on a control's box (`onto` its start), and only where checkInsert answers ""
// (16 S190).
function dropTarget(name, hit, running, checkInsert) {
    if (running || !name || !hit)
        return { ok: false, onto: "" }
    var onto
    if (hit.kind === "chart" || hit.kind === "inpoint")
        onto = ""
    else if (hit.kind === "start")
        onto = hit.node.id
    else
        return { ok: false, onto: "" }
    return { ok: checkInsert(name, onto) === "", onto: onto }
}

// A control dragged from the Setup tree (its row id "<device>/<control>"), let go
// over `hit`: on empty chart, anywhere on the world (a point left of or above the
// origin too, D-16-NO-BANDS), it places its free control box with its top left at
// (x, y) (16 S63, D-16-FREE-CONTROL), in the mode the status bar shows (Rust's
// edits.rs, answer 13 a: the chart has no band to take a mode from); anywhere else
// nothing (an open end is 16 S204, stage 2).
function finishControlDrop(row, hit, x, y) {
    var at = row ? row.indexOf("/") : -1
    if (at <= 0 || !hit || hit.kind !== "chart")
        return null
    return { id: "control.place", args: { device: row.slice(0, at), control: row.slice(at + 1),
                                          x: Math.round(x), y: Math.round(y) } }
}

// The id a drop runs: `flow.insert` on a target, nothing elsewhere (16 S200).
// (x, y) is where the dropped box's top left goes on empty chart (16 S99); its
// mode is the one the status bar shows (answer 13 a, Rust's). Every real point is kept, a
// negative one too (NOBANDS-NEG-DROP); a drop onto a control's box sends no x and y: "no point"
// (13 S174).
function finishDrop(name, target, x, y) {
    if (!target || !target.ok)
        return null
    if (target.onto)
        return { id: "flow.insert", args: { item: name, onto: target.onto } }
    return { id: "flow.insert", args: { item: name, x: Math.round(x), y: Math.round(y), onto: "" } }
}

// A Setup control over the chart (16 S200, S204; D-Q7 a): a target only on a box's way in (an
// in-point), and only where checkFromSetup answers "" (S190). On empty chart, a gate, a box's
// body or a control's box nothing is taken (S63). `control` is {device, control}; answers
// {ok, target} (`target` the box whose way in it is).
function setupTarget(control, hit, running, checkFromSetup) {
    if (running || !control || !hit || hit.kind !== "inpoint")
        return { ok: false, target: "" }
    return { ok: checkFromSetup(control.device, control.control, hit.node.id) === "", target: hit.node.id }
}

// The id a Setup control's drop runs: `connection.fromSetup` on a target, nothing elsewhere.
function finishSetupDrop(control, target) {
    if (!control || !target || !target.ok)
        return null
    return { id: "connection.fromSetup", args: { device: control.device, control: control.control,
                                                 target: target.target } }
}

// Whether a box move hands over to the selection's system drag (16 S205): the move has started,
// something is selected and the pointer has left the chart (outside), so the drop can land on
// Mine. Inside the chart a drag keeps moving the boxes (16 S96).
function handsOver(state, selected, outside) {
    return state.kind === "move" && state.started && selected > 0 && !!outside
}

// What a left press on `hit` (flow_leaders.js hitOver) starts: {drag, call}, the
// call a select the press runs at once (or null). A press on a point draws a
// leader (greyed while the profile runs, 16 S92); on a box or a control's
// box it selects it (unless Ctrl is held: that waits for the release) and
// moves it with the selection; on a leader it selects it, on a spine selects
// the spine and drags it, on an end handle drags the end (an attached end not
// while running: that removes a connection, 16 S92, S93); on empty chart it
// starts a band. `modes` are chart_json's.
function press(hit, running, selection, modes, add, wx, wy, scale) {
    if (hit.kind === "handle")
        return { drag: startResize(hit.id, hit.handle, hit.rect, hit.min, hit.origin, wx, wy, scale), call: null }
    if (hit.kind === "point") {
        if (running)
            return { drag: idle(), call: null }
        var n = hit.node
        var pending = n.kind === "pending" ? pendingOf(n, modes) : null
        var d = startDraw(pending ? "" : n.id, hit.point, pending, wx, wy, scale)
        // The path's own gates: a line from the control or its gates keeps their order (37 a).
        d.gates = pathGates(n)
        return { drag: d, call: null }
    }
    if (hit.kind === "inpoint") {
        if (running)
            return { drag: idle(), call: null }
        var back = startDrawBack(hit.node.id, wx, wy, scale)
        back.gates = pathGates(hit.node)
        return { drag: back, call: null }
    }
    if (hit.kind === "leaderEnd")
        return { drag: running && hit.attached ? idle() : startEnd(hit.leader, hit.end, hit.attached, hit.other, wx, wy, scale),
                 call: null }
    if (hit.kind === "spine")
        return { drag: startSpine(hit.leader, hit.index, wx, wy, scale),
                 call: { id: "select.leader", args: { id: hit.leader, spine: hit.index } } }
    if (hit.kind === "leader")
        return { drag: idle(), call: { id: "select.leader", args: { id: hit.leader } } }
    var free = hit.kind === "pending" && !!hit.node.binding.free
    if (hit.kind === "box" || hit.kind === "start" || hit.kind === "gate" || hit.kind === "chip" || free) {
        // A gate and a mode's inherited chip are selected and moved as a box is
        // (D-16-MOVE-ANY); a folded gate chip is its Mode gate.
        var item = hit.kind === "gate" ? hit.gate : hit.kind === "chip" ? hit.chip : hit.node
        var id = item.id
        return _pressItem(id, { id: id, x: item.x, y: item.y, origin: item.origin }, selection, add,
                          wx, wy, scale)
    }
    // A Mode or Claim central box is selected and moved as a box is (16 S72,
    // question 37 a): its item id is "central/<id>", its drawn place a world
    // point. A Pause central box follows its Claim box and takes no press.
    if (hit.kind === "central" && (hit.gate.kind === "mode" || hit.gate.kind === "claim")) {
        var central = "central/" + hit.gate.id
        return _pressItem(central, { id: central, x: hit.gate.x, y: hit.gate.y }, selection, add,
                          wx, wy, scale)
    }
    if (hit.kind === "chart")
        return { drag: startBand(wx, wy, add, scale), call: null }
    return { drag: idle(), call: null }
}

// What letting the mouse go runs. A move that never started is a click: with
// Ctrl it adds the item the press grabbed (a box, a gate, a chip, a central
// box) to the selection, in a selection of several it selects the item alone.
// `top`, `bottom`: a band's corners as drawn places.
function release(state, add, selected, top, bottom) {
    if (state.kind === "draw")
        return finishDraw(state)
    if (state.kind === "end")
        return finishEnd(state)
    if (state.kind === "spine")
        return finishSpine(state)
    if (state.kind === "resize")
        return finishResize(state)
    if (state.kind === "move") {
        if (state.started)
            return finishMove(state)
        return add || selected > 1 ? { id: "select.box", args: { box: state.grabbed.id, add: add } } : null
    }
    if (state.kind === "band")
        return finishBand(state, top, bottom)
    return null
}

// A double-click: a box's or control's box's settings (16 S83, S85); a Claim
// gate opens Module Setup (16 S72); nothing elsewhere.
function doubleClick(hit) {
    if (hit.kind === "box" || hit.kind === "start" || hit.kind === "inpoint")
        return { id: "box.edit", args: { box: hit.node.id } }
    if (hit.kind === "gate" && hit.gate.gate === "claim")
        return { id: "gate.open", args: { start: hit.gate.start, gate: "claim" } }
    // A central Claim box: its first path's device (16 S72; one stick per Claim box).
    if (hit.kind === "central" && hit.gate.kind === "claim")
        return { id: "gate.open", args: { start: hit.gate.rows[0].start, gate: "claim" } }
    return null
}

// What a right-click on `hit` opens the menu for (FlowCanvasMenu.qml), or null.
// A path's own Mode or Claim gate offers Make a Central Box, a Mode or Claim
// central box (or a point on it) Split into Gates (16 S70); a Pause gate, the
// Pause central box (it follows its Claim box) and the folded chip have none.
// A leader (its line, a spine or an end handle; contract Addendum A): {kind:
// "leader", leader, segment?, spine?, x, y}, x, y the world point clicked.
function menuContext(hit) {
    if (hit.kind === "leader")
        return { kind: "leader", leader: hit.leader, segment: hit.segment, x: hit.x, y: hit.y }
    if (hit.kind === "spine")
        return { kind: "leader", leader: hit.leader, spine: hit.index, x: hit.x, y: hit.y }
    if (hit.kind === "leaderEnd")
        return { kind: "leader", leader: hit.leader, x: hit.x, y: hit.y }
    if (hit.kind === "gate" && (hit.gate.gate === "mode" || hit.gate.gate === "claim"))
        return { kind: "gate", gate: hit.gate }
    if ((hit.kind === "central" || hit.kind === "centralPoint")
            && (hit.gate.kind === "mode" || hit.gate.kind === "claim"))
        return { kind: "central", gate: hit.gate }
    if (hit.kind === "point")
        return { kind: hit.node.kind, node: hit.node, point: hit.point }
    if (hit.kind === "box" || hit.kind === "start" || hit.kind === "pending")
        return { kind: hit.kind, node: hit.node }
    if (hit.kind === "inpoint")
        return { kind: "box", node: hit.node }
    if (hit.kind === "chart")
        return { kind: "chart", x: hit.x, y: hit.y }
    return null
}

// A picked control's box (16 S63) as the binding a connection from it adds:
// {device, control, mode}, `mode` the name of its own mode (`n.mode`, an index
// into chart_json's `modes`).
function pendingOf(n, modes) {
    var m = modes ? modes[n.mode] : null
    return { device: n.binding.control.device, control: n.binding.control.control, mode: m ? m.mode : "" }
}

// A press on an item that is selected and moved as a box is (D-16-MOVE-ANY):
// it selects the item at once unless Ctrl is held or it is selected already,
// and moves it with the selection; `grabbed` is {id, x, y, origin?}.
function _pressItem(id, grabbed, selection, add, wx, wy, scale) {
    var call = !add && !Select.hasBox(selection, id) ? { id: "select.box", args: { box: id, add: false } } : null
    return { drag: startMove(Select.moving(selection, id), grabbed, wx, wy, scale), call: call }
}

function _copy(state) {
    var s = {}
    for (var k in state)
        s[k] = state[k]
    return s
}
