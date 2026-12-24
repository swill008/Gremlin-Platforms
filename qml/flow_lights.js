// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The live layer of the Binding Flow Editor (16 S107-S113): how the lights of
// `lights_json` are drawn. Pure. Every word comes from Rust ("×3", "round 3",
// "stopped here: …", a gate's "not run: …", the hover tip); this file only says
// which box, connection and gate is lit, red or labelled, and when each control's
// lights go out (D-16-LIGHTS-PER-CONTROL): each control has its own, which its
// next event replaces; they go out 2 s after that control's last event, or 2 s
// after its release while it is held (flow_find.js's pressed rule), or never with
// View › Fade Highlights off; at once when the profile is not running (16 S113).

var FADE_MS = 2000

// One control's record: {event, boxes, connections, gates, status}, each list by id.
function _record(r) {
    var out = { event: r.event, boxes: {}, connections: {}, gates: {}, status: r.status || "" }
    var bs = r.boxes || []
    for (var i = 0; i < bs.length; i++)
        out.boxes[bs[i].id] = bs[i]
    var cs = r.connections || []
    for (var j = 0; j < cs.length; j++)
        out.connections[cs[j].id] = cs[j]
    var gs = r.gates || []
    for (var k = 0; k < gs.length; k++)
        out.gates[gs[k].start + "/" + gs[k].gate] = gs[k].text || ""
    return out
}

// lights_json: {status, controls: [{key, n, event, boxes, connections, gates, …}]}
// → {status, keys: [key, …] (the newest last), controls: {key: record with its n}},
// or null when nothing is lit.
function parse(json) {
    if (!json)
        return null
    var r = JSON.parse(json)
    var list = (r && r.controls) || []
    var out = { status: (r && r.status) || "", keys: [], controls: {} }
    for (var i = 0; i < list.length; i++) {
        if (!list[i] || !list[i].event || list[i].key === undefined)
            continue
        var rec = _record(list[i])
        rec.n = list[i].n
        out.keys.push(String(list[i].key))
        out.controls[String(list[i].key)] = rec
    }
    return out.keys.length ? out : null
}

// The records of the controls lit now ({key: true}) drawn as one: where two
// controls lit the same box, connection or gate, the newer control's entry shows.
// null when none is lit.
function merge(lights, on) {
    if (!lights || !on)
        return null
    var out = { boxes: {}, connections: {}, gates: {} }
    var any = false
    for (var i = 0; i < lights.keys.length; i++) {
        var key = lights.keys[i]
        if (!on[key])
            continue
        any = true
        var rec = lights.controls[key]
        for (var b in rec.boxes)
            out.boxes[b] = rec.boxes[b]
        for (var c in rec.connections)
            out.connections[c] = rec.connections[c]
        for (var g in rec.gates)
            out.gates[g] = rec.gates[g]
    }
    return any ? out : null
}

// Which controls are lit at `now` (ms): {on: {key: true}, next: ms until the
// next one goes out, or 0}. `since[key]` is when the control's last event or its
// release came (ms), `held[key]` true while flow_find.js reads it pressed; with
// `fade` false every control stays lit (View › Fade Highlights off).
function litAt(lights, since, held, fade, now) {
    var on = {}
    var next = 0
    for (var i = 0; lights && i < lights.keys.length; i++) {
        var key = lights.keys[i]
        if (!fade || held[key]) {
            on[key] = true
            continue
        }
        var left = (since[key] || 0) + FADE_MS - now
        if (left > 0) {
            on[key] = true
            next = next === 0 ? left : Math.min(next, left)
        }
    }
    return { on: on, next: next }
}

// "" (grey), "lit" (the press took it), "output" (lit, and it sends an output:
// it stands out, D-16-LIGHTS-PER-CONTROL) or "stop" (it stopped there, 16 S109).
function boxState(lights, id) {
    if (!lights)
        return ""
    var b = lights.boxes[id]
    if (!b)
        return ""
    return b.stop ? "stop" : b.output ? "output" : "lit"
}

// The words under a lit box: its count (16 S108), its axis values (16 S110)
// and where it stopped (16 S109), on one line: the band under a row holds one
// (flow_cull.js), and the words are never cut.
function boxNote(lights, id) {
    if (!lights)
        return ""
    var b = lights.boxes[id]
    if (!b)
        return ""
    var lines = []
    if (b.count)
        lines.push(String(b.count))
    if (b.value_in !== undefined && b.value_out !== undefined)
        lines.push(String(b.value_in) + " → " + String(b.value_out))
    else if (b.value_in !== undefined)
        lines.push(String(b.value_in))
    else if (b.value_out !== undefined)
        lines.push(String(b.value_out))
    if (b.stop)
        lines.push(String(b.stop))
    return lines.join(" · ")
}

// A connection's light: {lit, value, tip} (16 S110, S111).
function connection(lights, id) {
    var c = lights ? lights.connections[id] : null
    if (!c)
        return { lit: false, value: "", tip: "" }
    return { lit: true, value: c.value === undefined ? "" : String(c.value), tip: c.tip || "" }
}

// A gate's words for this record ("not run: another mode"), or "".
function gateText(lights, start, gate) {
    return lights ? (lights.gates[start + "/" + gate] || "") : ""
}

// The gates in the order a press meets them (16 S70-S75).
var GATES = ["mode", "claim", "pause"]

// A gate is lit when its path is lit and neither it nor a gate before it (Mode, Claim, Pause)
// holds words for the press: a binding held at a gate lights up to that gate and no further
// (16 S109, question 4 a; lights_json gives the held binding's start as a lit box).
function gateLit(lights, start, gate) {
    if (boxState(lights, start) === "")
        return false
    var at = GATES.indexOf(gate)
    for (var i = 0; i < at; i++) {
        if (gateText(lights, start, GATES[i]) !== "")
            return false
    }
    return gateText(lights, start, gate) === ""
}
