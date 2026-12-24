// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The live layer of the Binding Flow Editor (16 S107-S113): how one record of
// `lights_json` is drawn. Pure. Every word comes from Rust ("×3", "round 3",
// "stopped here: …", a gate's "not run: …", the hover tip); this file only says
// which box, connection and gate is lit, red or labelled, and when the lights
// go out: 2 s after the record arrived (16 S107, no setting), at once when the
// profile is not running (16 S113). A new record replaces the old one.

var FADE_MS = 2000

function parse(json) {
    if (!json)
        return null
    var r = JSON.parse(json)
    if (!r || !r.event)
        return null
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

// "" (grey), "lit" (the press took it) or "stop" (it stopped there, 16 S109).
function boxState(lights, id) {
    if (!lights)
        return ""
    var b = lights.boxes[id]
    if (!b)
        return ""
    return b.stop ? "stop" : "lit"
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
