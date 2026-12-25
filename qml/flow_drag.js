// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_select.js" as Select
.import "flow_hit.js" as Hit

// The Binding Flow Editor's drags as a small state machine (16 S78, S79, S82,
// S96, S200-S203). Pure: each step takes the state and answers the next one;
// a drag's end answers the declared action to run ({id, args}, R2) or null, so
// the canvas runs at most one id per drag. Every x, y is a drawn place in chart
// units (R4). Copied from rig_pointer.js (the move and drag state) and written
// again; rig_*.js is never imported.

// A press moves this far (view pixels) before it counts as a drag.
var START_PX = 4

function idle() {
    return { kind: "" }
}

// A connection drag from an out point. `pending`: the binding the point
// belongs to when it is a picked control with no binding yet (16 S63), as
// {device, control, mode}; else null.
function startConnect(from, point, pending, x, y) {
    return { kind: "connect", reverse: false, into: "", from: from, point: point, pending: pending,
             x0: x, y0: y, x: x, y: y, to: "", refused: "" }
}

// A connection drawn the other way (16 S78): from the way in of box `into`
// to a box's (or a control's box's) out point; the candidate under the pointer
// fills `from`, `point` and `pending`.
function startReverse(into, x, y) {
    return { kind: "connect", reverse: true, into: into, from: "", point: "", pending: null,
             x0: x, y0: y, x: x, y: y, to: "", refused: "" }
}

function pointer(state, x, y) {
    var s = _copy(state)
    s.x = x
    s.y = y
    return s
}

// The other end under `hit` (flow_cull.js hitAt): {to, from, point, pending}
// with `to` the box to highlight, or null. One way the end is another action
// box; the other way a box or control's box with an out point, at the point
// nearest the pointer. `modes` are chart_json's: a picked control's binding
// goes in its own box's mode.
function candidate(state, hit, layout, modes) {
    var n = hit.node
    if (!n)
        return null
    if (!state.reverse) {
        if (n.kind !== "box" || n.id === state.from)
            return null
        return { to: n.id, from: state.from, point: state.point, pending: state.pending }
    }
    if (n.id === state.into)
        return null
    var out = Hit.nearestOut(n, hit.x, hit.y, layout)
    if (!out)
        return null
    var pending = n.kind === "pending" ? pendingOf(n, modes) : null
    return { to: n.id, from: pending ? "" : n.id, point: out.name, pending: pending }
}

// What checkConnection is asked for a candidate: [from, point, to], or null
// (none, or a picked control with no binding yet: nothing to check).
function checkArgs(state, cand) {
    if (!cand || cand.pending)
        return null
    return [cand.from, cand.point, state.reverse ? state.into : cand.to]
}

// Over a candidate (null for none) with the refusal sentence checkConnection
// answered for it ("" when it fits, 16 S79).
function over(state, cand, refused) {
    var s = _copy(state)
    s.to = cand ? cand.to : ""
    s.refused = s.to ? (refused || "") : ""
    if (s.reverse) {
        s.from = cand ? cand.from : ""
        s.point = cand ? cand.point : ""
        s.pending = cand ? cand.pending : null
    }
    return s
}

// The id a connection drag runs when the mouse is let go: none off a target
// (16 S78, S200); on a red target `connection.add` all the same, which Rust
// refuses with the sentence in the status bar and no step (16 S80, R3).
function finishConnect(state) {
    if (state.kind !== "connect" || !state.to)
        return null
    var to = state.reverse ? state.into : state.to
    if (state.pending) {
        return { id: "binding.add", args: { device: state.pending.device, control: state.pending.control,
                                            mode: state.pending.mode, to: to } }
    }
    return { id: "connection.add", args: { from: state.from, point: state.point, to: to } }
}

// A move of `ids` (the selection, or the grabbed box alone) by the box
// `grabbed` ({id, x, y, origin?}: its drawn place and, for a gate, its control
// box's drawn place, which its saved place counts from).
// A central box moves the same way, alone (`grabbed.central` its id, `ids`
// ["central:<id>"]): the person's own central box (16 S70) moves like any item;
// its place is a plain world point, so it has no origin.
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
// (`origin`; arithmetic only). Rust takes off the column a box is drawn right
// of its place while paused (16 S75) and moves the rest of the selection by
// the same offset (`move_box`, 2.1).
function finishMove(state) {
    if (state.kind !== "move" || !state.started || (state.dx === 0 && state.dy === 0))
        return null
    var g = state.grabbed
    var o = g.origin || { x: 0, y: 0 }
    // A central box's place is a world point: its drawn place (D-16-WORLD-CANVAS).
    if (g.central)
        return { id: "central.move", args: { central: g.central, x: Math.round(g.x + state.dx - o.x),
                                             y: Math.round(g.y + state.dy - o.y) } }
    return { id: "box.move", args: { box: g.id, x: Math.round(g.x + state.dx - o.x),
                                     y: Math.round(g.y + state.dy - o.y) } }
}

// A band on empty chart (16 S82).
function startBand(x, y, add, scale) {
    return { kind: "band", x0: x, y0: y, x: x, y: y, add: !!add, started: false, scale: scale || 1 }
}

function bandTo(state, x, y) {
    var s = pointer(state, x, y)
    if (Math.abs(x - s.x0) * s.scale >= START_PX || Math.abs(y - s.y0) * s.scale >= START_PX)
        s.started = true
    return s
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
    // A central box's move never hands the selection over: it moves alone.
    if (state.grabbed && state.grabbed.central)
        return false
    return state.kind === "move" && state.started && selected > 0 && !!outside
}

// What a left press on `hit` (flow_cull.js hitAt) starts: {drag, call}, the
// call a select the press runs at once (or null). A press on a point draws a
// connection (greyed while the profile runs, 16 S92); on a box or a control's
// box it selects it (unless Ctrl is held: that waits for the release) and
// moves it with the selection; on a connection it selects it; on empty chart
// it starts a band. `modes` are chart_json's.
function press(hit, running, selection, modes, add, wx, wy, scale) {
    if (hit.kind === "point") {
        if (running)
            return { drag: idle(), call: null }
        var n = hit.node
        var pending = n.kind === "pending" ? pendingOf(n, modes) : null
        return { drag: startConnect(pending ? "" : n.id, hit.point, pending, wx, wy), call: null }
    }
    if (hit.kind === "inpoint")
        return { drag: running ? idle() : startReverse(hit.node.id, wx, wy), call: null }
    var free = hit.kind === "pending" && !!hit.node.binding.free
    if (hit.kind === "box" || hit.kind === "start" || hit.kind === "gate" || hit.kind === "chip" || free) {
        // A gate and a mode's inherited chip are selected and moved as a box is
        // (D-16-MOVE-ANY); a folded gate chip is its Mode gate.
        var item = hit.kind === "gate" ? hit.gate : hit.kind === "chip" ? hit.chip : hit.node
        var id = item.id
        var chosen = Select.hasBox(selection, id)
        var grabbed = { id: id, x: item.x, y: item.y, origin: item.origin }
        var call = !add && !chosen ? { id: "select.box", args: { box: id, add: false } } : null
        return { drag: startMove(Select.moving(selection, id), grabbed, wx, wy, scale), call: call }
    }
    if (hit.kind === "connection")
        return { drag: idle(), call: { id: "select.connection", args: { connection: hit.connection } } }
    // A Mode or Claim central box moves alone, like any item, and selects nothing (16 S70, S72).
    if (hit.kind === "central" && (hit.gate.kind === "mode" || hit.gate.kind === "claim")) {
        var c = hit.gate
        var held = { id: "central:" + c.id, central: c.id, x: c.x, y: c.y }
        return { drag: startMove([held.id], held, wx, wy, scale), call: null }
    }
    if (hit.kind === "chart")
        return { drag: startBand(wx, wy, add, scale), call: null }
    return { drag: idle(), call: null }
}

// What letting the mouse go runs. A move that never started is a click: with
// Ctrl it adds the item (a box, a gate, a chip) to the selection, in a
// selection of several it selects the item alone. `top`, `bottom`: a band's
// corners as drawn places.
function release(state, pressed, add, selected, top, bottom) {
    if (state.kind === "connect")
        return finishConnect(state)
    if (state.kind === "move") {
        if (state.started)
            return finishMove(state)
        // A click on a central box selects nothing (it is no box, 16 S72).
        if (state.grabbed && state.grabbed.central)
            return null
        return add || selected > 1 ? { id: "select.box", args: { box: pressed, add: add } } : null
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
function menuContext(hit) {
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
    if (hit.kind === "connection")
        return { kind: "connection", connection: hit.connection }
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

function _copy(state) {
    var s = {}
    for (var k in state)
        s[k] = state[k]
    return s
}
