// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// The Binding Flow Editor's unbound-item actions (16 S62, S63, S106; the user, 2026-12-25, 64 a,
// 69 a, 70 a): `flowEditor.option.showUnbound` (Options › Show Unbound Items) and
// `flowEditor.unbound.show` (Show on Map), written once; flow_actions.js list() puts them in the
// window's one list (13 S161). What is unbound, what a view draws of it and how a Setup row is
// found are Rust's (flow_layout/unbound.rs, flow_editor_window/unbound.rs): each run only calls
// the editor by the contract's name and answers with what it gives (R3: "" is done, a sentence
// is a refusal). Neither changes the profile, so both work while it runs. The Setup row's
// Delete runs `unbound.show` and then the existing `delete`, one Undo step.
//
//   actions(w, arg, answer): w is the window (its `editor`, `canvas`); arg and answer are
//   flow_actions.js's helpers.

var KEY = "flow-editor-show-unbound"

// The option as the editor's `optionsJson` gives it; on when it can't be read.
function showUnbound(w) {
    try {
        return JSON.parse(String(w.editor.optionsJson || "{}"))[KEY] !== false
    } catch (e) {
        return true
    }
}

function actions(w, arg, answer) {
    function a(id, text, run, o) {
        var s = { id: "flowEditor." + id, text: text, run: run }
        for (var k in (o || {}))
            s[k] = o[k]
        return s
    }
    return [
        a("option.showUnbound", "Show Unbound Items",
          function(args) {
              var on = args && args.on !== undefined ? !!args.on : !showUnbound(w)
              return answer(w.editor.setOption(KEY, JSON.stringify(on)))
          },
          { args: [ arg("on", "bool", false, "On or off; left out, it flips.") ],
            checked: function() { return showUnbound(w) } }),
        a("unbound.show", "Show on Map",
          function(args) {
              var r = answer(w.editor.showUnboundItem(String(args.id)))
              if (r === undefined && w.canvas && w.canvas.zoomToSelection)
                  w.canvas.zoomToSelection()
              return r
          },
          { args: [ arg("id", "string", true, "A Setup Unbound row's id (\"unbound/<head box id>\") or a box's id.") ] })
    ]
}
