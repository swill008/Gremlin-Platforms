// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// Press to find in the Binding Flow Editor (16 S105): a control pressed on a
// device is found, whether the profile is running or not. Pure: the canvas
// reads the hardware (one PairLiveThrottle per device) every 50 ms and passes a
// reader in; a newly pressed control is the hit, which the canvas gives to
// `pressFound(device, control)` with R5's texts. Joystick buttons, axes and
// hats only (user question 11 a): not the Keyboard's keys (a key typed in the
// editor is its own shortcut), and not the Logical Device (setup_json's
// `logical`, never read here). The rule is the Device Mapping Editor's
// (rig_find.js _findPressed and findTick, copied, not imported).

// An axis counts as pressed while it moves (D-16-AXIS-MOVE, the user 2026-12-24): by at
// least the Screen Saver Mode movement percentage of its range (-1 to 1, so a span of 2)
// within the last second, the rule Screen Saver Mode measures controller use by. An axis
// resting anywhere, a throttle at idle or a stick held out, is not pressed.
var WINDOW_MS = 1000

var _KINDS = { button: true, axis: true, hat: true }

// The joystick controls of setup_json's devices: [{device, control, kind, index}].
function controls(setup) {
    var out = []
    var devices = (setup && setup.devices) || []
    for (var i = 0; i < devices.length; i++) {
        var groups = devices[i].groups || []
        for (var g = 0; g < groups.length; g++) {
            var rows = groups[g].rows || []
            for (var r = 0; r < rows.length; r++) {
                var row = rows[r]
                if (_KINDS[row.kind])
                    out.push({ device: row.device, control: row.control, kind: row.kind, index: row.index })
            }
        }
    }
    return out
}

// The devices that have a joystick control, each once, for the reads.
function devices(list) {
    var seen = {}
    var out = []
    for (var i = 0; i < list.length; i++) {
        if (!seen[list[i].device]) {
            seen[list[i].device] = true
            out.push(list[i].device)
        }
    }
    return out
}

// Whether a button or hat is pressed now.
function pressed(kind, value) {
    return value > 0.5
}

// Whether an axis moved at least `pct` percent of its range within the last second:
// `track[key]` keeps its samples [{t, v}] of that second (changed in place). `pct` of 0
// or less (the setting not known) counts nothing.
function moving(track, key, value, pct, now) {
    var list = track[key] || (track[key] = [])
    list.push({ t: now, v: value })
    while (list.length && list[0].t < now - WINDOW_MS)
        list.shift()
    if (!(pct > 0))
        return false
    var lo = value
    var hi = value
    for (var i = 0; i < list.length; i++) {
        lo = Math.min(lo, list[i].v)
        hi = Math.max(hi, list[i].v)
    }
    return (hi - lo) / 2 * 100 >= pct
}

// One tick: `read(device, kind, index)` gives the value now; `prev` is each
// control's state at the last tick ({"<device>/<control>": pressed}); `pct` is the
// movement percentage, `now` the time in ms, `track` the axes' samples (see moving).
// Answers {prev, hit}: hit is the first control that is pressed now and was let go at
// the last tick, or null. A control read for the first time (the window has
// just opened, or the device or control is new to the list) is only noted, so
// an axis resting at an end, such as a throttle at idle, is never a press.
function tick(list, read, prev, pct, now, track) {
    var next = {}
    var hit = null
    var last = prev || {}
    var samples = track || {}
    for (var i = 0; i < list.length; i++) {
        var c = list[i]
        var key = c.device + "/" + c.control
        var was = last[key]
        var value = read(c.device, c.kind, c.index)
        var on = c.kind === "axis" ? moving(samples, key, value, pct, now) : pressed(c.kind, value)
        next[key] = on
        if (on && was === false && !hit)
            hit = c
    }
    return { prev: next, hit: hit }
}
