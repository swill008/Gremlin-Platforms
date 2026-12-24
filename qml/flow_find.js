// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// Press to find in the Binding Flow Editor (16 S105): a control pressed on a
// device is found, whether the profile is running or not. Pure: the canvas
// reads the hardware (one PairLiveThrottle per device) every 50 ms and passes a
// reader in; a newly pressed control is the hit, which the canvas gives to
// `pressFound(device, control)` with R5's texts. Joystick buttons, axes and
// hats only (user question 11 a): not the Keyboard's keys, which typed in the
// editor are its own shortcuts, and not the Logical Device (setup_json's
// `logical`, never read here). The rule is the Device Mapping Editor's
// (rig_find.js _findPressed and findTick, copied, not imported).

// An axis counts as pressed past this far from centre, and as let go again
// below the second value, so a resting axis that wobbles does not refire.
var AXIS_ON = 0.6
var AXIS_OFF = 0.3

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

// Whether a control is pressed now; `was` keeps an axis pressed until it comes
// back below AXIS_OFF.
function pressed(kind, value, was) {
    if (kind === "axis") {
        var v = Math.abs(value)
        return was ? v > AXIS_OFF : v > AXIS_ON
    }
    return value > 0.5
}

// One tick: `read(device, kind, index)` gives the value now; `prev` is each
// control's state at the last tick ({"<device>/<control>": pressed}). Answers
// {prev, hit}: hit is the first control that is pressed now and was let go at
// the last tick, or null. A control read for the first time (the window has
// just opened, or the device or control is new to the list) is only noted, so
// an axis resting at an end, such as a throttle at idle, is never a press.
function tick(list, read, prev) {
    var next = {}
    var hit = null
    var last = prev || {}
    for (var i = 0; i < list.length; i++) {
        var c = list[i]
        var key = c.device + "/" + c.control
        var was = last[key]
        var now = pressed(c.kind, read(c.device, c.kind, c.index), !!was)
        next[key] = now
        if (now && was === false && !hit)
            hit = c
    }
    return { prev: next, hit: hit }
}
