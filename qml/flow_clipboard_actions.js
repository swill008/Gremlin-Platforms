// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus
.import "helpers.js" as Helpers

// The Binding Flow Editor's right-click row actions (LG17 78 a, 79 a; 16 S386-S390): Cut, Copy,
// Paste Here, a box's Copy Format and Paste Format (its size) and Copy Settings and Paste
// Settings (between boxes of the same kind), Select Same Kind, Show in Setup, New Frame from
// Selection, a control box's History…, Rename… and Clear Name (LG19), written once, which flow_actions.js list() puts in the window's one list (13 S161).
// Every rule of what a call does is Rust's (flow_editor_window/clipboard.rs, frames.rs): each run
// only calls the editor's invokable and answers with what it gives (R3: "" or JSON is done, a
// sentence is a refusal). Formats, picks and frames are layout (they work while the profile
// runs); Cut and the pastes of boxes and settings are wiring (greyed while it runs, 16 S92).
//
//   actions(w, arg, edit, answer): w is the window (its `editor`); arg, edit and answer are
//   flow_actions.js's helpers.

var RUNNING = "The profile is running."
var SELECT_BOX = "Select a box first."

// What the window holds (`clipboardJson`): {boxes: n, format: bool, settings: kind or ""}.
function held(w) {
    try {
        return JSON.parse(String(w.editor.clipboardJson || "{}")) || {}
    } catch (e) {
        return {}
    }
}

// The selected boxes' ids, from the editor's selection.
function selectedBoxes(w) {
    try {
        return (JSON.parse(String(w.editor.selectionJson || "{}")) || {}).boxes || []
    } catch (e) {
        return []
    }
}

// The boxes a paste works on: `ids` (commas), else the selected boxes.
function _ids(w, args) {
    var t = args && args.ids !== undefined && args.ids !== null ? String(args.ids).trim() : ""
    return t.length ? t : selectedBoxes(w).join(",")
}

// The box a copy works on: `box`, else the first selected box.
function _box(w, args) {
    return args && args.box !== undefined && args.box !== null ? String(args.box) : (selectedBoxes(w)[0] || "")
}

function actions(w, arg, edit, answer) {
    function a(id, text, run, o) {
        var s = { id: "flowEditor." + id, text: text, run: run }
        for (var k in (o || {}))
            s[k] = o[k]
        return s
    }
    var boxArg = arg("box", "string", false, "The box (its id); left out, the first selected box.")
    var idsArg = arg("ids", "string", false, "Box ids joined by commas; left out, the selected boxes.")
    var some = function() { return selectedBoxes(w).length > 0 }
    return [
        a("cut", "Cut", function() { return answer(w.editor.cutSelection()) },
          edit({ enabled: function() { return !w.editor.running && some() }, reason: function() { return w.editor.running ? RUNNING : "Select a box to cut." } })),
        a("copy", "Copy", function() { return answer(w.editor.copySelection()) },
          { enabled: some, reason: function() { return "Select a box to copy." } }),
        a("paste", "Paste Here",
          function(args) { return answer(w.editor.pasteHere(Math.round(Number(args.x)), Math.round(Number(args.y)))) },
          edit({ args: [ arg("x", "number", true, "The pasted boxes' left, a world point (chart units)."),
                         arg("y", "number", true, "Their top.") ],
                 enabled: function() { return !w.editor.running && (held(w).boxes || 0) > 0 },
                 reason: function() { return w.editor.running ? RUNNING : "Copy or cut a box first." } })),
        a("box.copyFormat", "Copy Format", function(args) { return answer(w.editor.copyBoxFormat(_box(w, args))) },
          { args: [ boxArg ], enabled: function(args) { return _box(w, args).length > 0 },
            reason: function() { return SELECT_BOX } }),
        a("box.pasteFormat", "Paste Format", function(args) { return answer(w.editor.pasteBoxFormat(_ids(w, args))) },
          { args: [ idsArg ], enabled: function() { return !!held(w).format },
            reason: function() { return "Copy a box's format first." } }),
        a("box.copySettings", "Copy Settings", function(args) { return answer(w.editor.copyBoxSettings(_box(w, args))) },
          { args: [ boxArg ], enabled: function(args) { return _box(w, args).length > 0 },
            reason: function() { return SELECT_BOX } }),
        a("box.pasteSettings", "Paste Settings", function(args) { return answer(w.editor.pasteBoxSettings(_ids(w, args))) },
          edit({ args: [ idsArg ], enabled: function() { return !w.editor.running && String(held(w).settings || "").length > 0 },
                 reason: function() { return w.editor.running ? RUNNING : "Copy a box's settings first." } })),
        a("select.sameKind", "Select Same Kind", function(args) { return answer(w.editor.selectSameKind(String(args.id))) },
          { args: [ arg("id", "string", true, "An item's id: a box, a control box, a gate, a central box.") ] }),
        a("setup.reveal", "Show in Setup", function(args) { return answer(w.editor.showInSetup(String(args.row))) },
          { args: [ arg("row", "string", true, "The control's Setup row id: \"<device>/<control>\".") ] }),
        a("frame.fromSelection", "New Frame from Selection", function() { return answer(w.editor.frameFromSelection()) },
          { enabled: some, reason: function() { return "Select boxes first." } }),
        // Tools › History filtered to the control in its mode, as the Device Bindings row's History
        // opens it (DeviceBindingsPage.qml historyFilter: deviceId, inputType, inputId, mode).
        a("control.history", "History…",
          function(args) {
              var parts = String(args.control).trim().split(" ")
              var filter = { deviceId: String(args.device), inputType: parts[0], inputId: parts[parts.length - 1] }
              if (args.mode !== undefined && args.mode !== null && String(args.mode).length)
                  filter.mode = String(args.mode)
              Helpers.createComponent("DialogHistory.qml", { filter: JSON.stringify(filter) })
          },
          { args: [ arg("device", "string", true, "The control's device (its uuid)."),
                    arg("control", "string", true, "The control as the chart names it: \"button 3\", \"axis 1\"."),
                    arg("mode", "string", false, "The mode; left out, every mode.") ] }),
        // LG19 (the user 2026-12-25, "so this wuld need one owner."): the name the Device Bindings
        // page's Rename sets, held by the one owner until File > Save Profile. Rename… is the
        // row's own editor's answer; Clear Name is for a control that has a name of its own.
        a("control.rename", "Rename…",
          function(args) {
              return answer(w.editor.renameControl(String(args.device) + "/" + String(args.control),
                                                   String(args.text === undefined || args.text === null ? "" : args.text)))
          },
          { args: [ arg("device", "string", true, "The control's device (its uuid)."),
                    arg("control", "string", true, "The control as the chart names it: \"button 3\", \"axis 1\"."),
                    arg("text", "string", false, "The name; blank, or the control's system name, clears it.") ] }),
        a("control.clearName", "Clear Name",
          function(args) { return answer(w.editor.clearControlName(String(args.device) + "/" + String(args.control))) },
          { args: [ arg("device", "string", true, "The control's device (its uuid)."),
                    arg("control", "string", true, "The control as the chart names it: \"button 3\", \"axis 1\".") ],
            enabled: function(args) { return String(w.editor.controlName(String(args.device) + "/" + String(args.control))).length > 0 },
            reason: function() { return "This control has no name of its own." } })
    ]
}
