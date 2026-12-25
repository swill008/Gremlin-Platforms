// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// The Binding Flow Editor's view actions (16 S62, S63, S55; the user, 2026-12-25, 89 a-99 a;
// 13 S169): `flowEditor.view.open`, `view.switch`, `view.close` and `overview.tick`, written
// once; flow_actions.js list() puts them in the window's one list (13 S161). Which views are
// open, what each keeps (zoom, pan, selection) and what the Overview ticks hide are Rust's
// (flow_editor_window/views.rs); each run only calls the editor by the contract's name and
// answers with what it gives (R3: "" is done, a sentence is a refusal). The calls that leave a
// view carry the canvas's pan so the view keeps it. Looking: all four work while the profile
// runs.
//
//   actions(w, arg, answer): w is the window (its `editor`, `canvas`); arg and answer are
//   flow_actions.js's helpers.

function _json(text) {
    try {
        return JSON.parse(String(text || ""))
    } catch (e) {
        return null
    }
}

// The canvas's pan, whole pixels, for the calls that leave a view.
function pan(w) {
    var c = w.canvas || {}
    return [Math.round(Number(c.panX) || 0), Math.round(Number(c.panY) || 0)]
}

// The views the editor gives ({current, serial, zoom, panX, panY, views: [{id, kind, name,
// closable}]}); an empty one when it can't be read.
function views(w) {
    return _json(w.editor.viewsJson) || { current: "overview", views: [] }
}

function _same(a, b) {
    return String(a).trim().toLowerCase() === String(b).trim().toLowerCase()
}

// The device the Setup tree lists by id or shown name (any case): its row {id, name, groups}, or
// null.
function _device(setup, name) {
    var devices = (setup.devices || []).concat(setup.logical ? [setup.logical] : [])
    var bare = String(name).replace(/\/$/, "")
    var found = devices.filter(function(d) {
        return _same(String(d.id).replace(/\/$/, ""), bare) || _same(d.name, name)
    })
    return found.length ? found : []
}

// The row a view.open names, "<device id>/" or "<device id>/<control text>", worked out from the
// Setup tree the way show_control finds its control: the device by id or shown name, the control
// by its text ("button 3") or its shown name, any case. Throws the run's not_found or bad_args
// with show_control's sentences.
function rowFor(w, device, control) {
    var setup = _json(w.editor.setupJson) || {}
    var devices = _device(setup, device)
    if (devices.length !== 1) {
        if (devices.length > 1)
            throw Menus.Commands.fail("bad_args", devices.length + " devices are called " + device + ".")
        throw Menus.Commands.fail("not_found", "No device called '" + device + "'.")
    }
    var d = devices[0]
    var id = String(d.id).replace(/\/$/, "") + "/"
    if (control === undefined || control === null || !String(control).trim().length)
        return id
    var rows = []
    ;(d.groups || []).forEach(function(g) { rows = rows.concat(g.rows || []) })
    var text = String(control).trim()
    var byText = rows.filter(function(r) { return r.control !== undefined && _same(r.control, text) })
    if (byText.length === 1)
        return id + String(byText[0].control)
    var byName = rows.filter(function(r) { return r.control !== undefined && _same(r.label, text) })
    if (byName.length === 1)
        return id + String(byName[0].control)
    if (byName.length > 1)
        throw Menus.Commands.fail("bad_args", byName.length + " controls on " + d.name + " are called " + text + ": "
                                  + byName.map(function(r) { return r.control }).join(", ") + ".")
    // Keys and the Logical Device's controls are not all listed: Rust's open_view checks them.
    if (/^[a-z]+ \d+$/i.test(text))
        return id + text.toLowerCase()
    throw Menus.Commands.fail("not_found", "No control " + text + " on " + d.name + ".")
}

function actions(w, arg, answer) {
    function a(id, text, run, o) {
        var s = { id: "flowEditor." + id, text: text, run: run }
        for (var k in (o || {}))
            s[k] = o[k]
        return s
    }
    return [
        a("view.open", "Open View",
          function(args) {
              var row = rowFor(w, String(args.device), args.control)
              var p = pan(w)
              return answer(w.editor.openView(row, p[0], p[1]))
          },
          { args: [ arg("device", "string", true, "The device's GUID or its shown name."),
                    arg("control", "string", false, "The control: \"<input type> <id>\" (\"button 3\") or its shown name; left out, the device's view.") ] }),
        a("view.switch", "Switch View",
          function(args) {
              var p = pan(w)
              return answer(w.editor.switchView(String(args.view), p[0], p[1]))
          },
          { args: [ arg("view", "string", true, "\"overview\" or an open view's id (\"<device>/<control>\" or \"<device>/\").") ] }),
        a("view.close", "Close View",
          function(args) { return answer(w.editor.closeView(String(args.view))) },
          { args: [ arg("view", "string", true, "An open view's id; the Overview can't be closed.") ] }),
        a("overview.tick", "Tick in the Overview",
          function(args) {
              var state = args.on === undefined || args.on === null ? "" : (args.on ? "on" : "off")
              return answer(w.editor.tick(String(args.row), state))
          },
          { args: [ arg("row", "string", true, "A Setup row's tick id: \"<device>/\", \"<device>#<Axes|Buttons|Hats>\", \"<device>/<control>\", \"mode/<name>\", \"modes\", \"unbound\" or \"unbound-mode/<mode>\"."),
                    arg("on", "bool", false, "On or off; left out, it flips.") ] })
    ]
}

// The pan the window applies for `viewsJson`'s data, or null: only when `serial` is not the one
// last applied (`seen`; a switch, an open, a close or a load), never on the editor's other changes.
// -> {serial, x, y}
function panFor(data, seen) {
    var s = data ? data.serial : undefined
    if (typeof s !== "number" || s === seen)
        return null
    return { serial: s, x: Number(data.panX) || 0, y: Number(data.panY) || 0 }
}
