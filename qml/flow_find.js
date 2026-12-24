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

// An axis counts when the program's input highlighting counts it (16 S105, S112,
// D-16-AXIS-ONE-RULE, the user 2026-12-24): it moved more than a third of its travel from
// where it was last seen, the one `Significance` rule Listen and the Device Bindings page use.
// The editor asks it (`significant(device, index, value)`, the FlowEditor's axisSignificant);
// this file holds no rule of its own. An axis is found again only after it was quiet for
// HIT_GAP_MS, so a stick being swept is found once, not at every step.
var HIT_GAP_MS = 1000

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

// One tick: `read(device, kind, index)` gives the value now and `significant(device, index,
// value)` says whether an axis reading counts; `prev` is each control's state at the last tick
// ({"<device>/<control>": pressed}); `now` is the time in ms and `track` keeps when each axis
// last counted (changed in place).
// Answers {prev, hit}: hit is the first control that is pressed now and was let go at
// the last tick, or null. A control read for the first time (the window has
// just opened, or the device or control is new to the list) is only noted, so
// an axis resting at an end, such as a throttle at idle, is never a press.
function tick(list, read, prev, significant, now, track) {
    var next = {}
    var hit = null
    var last = prev || {}
    var counted = track || {}
    for (var i = 0; i < list.length; i++) {
        var c = list[i]
        var key = c.device + "/" + c.control
        var was = last[key]
        var value = read(c.device, c.kind, c.index)
        var on = false
        var fresh = true
        if (c.kind === "axis") {
            on = !!significant(c.device, c.index, value)
            fresh = counted[key] === undefined || now - counted[key] > HIT_GAP_MS
            if (on)
                counted[key] = now
        } else {
            on = pressed(c.kind, value)
        }
        next[key] = on
        if (on && was === false && fresh && !hit)
            hit = c
    }
    return { prev: next, hit: hit }
}
