// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// The Binding Flow Editor's layout actions (62 a, 63 a, 65 a): `layout.apply`, `layout.reset`
// and `option.defaultLayout`, written once, which flow_actions.js list() puts in the window's one
// list (13 S161). Every rule of what a call does is Rust's (flow_editor_window/layouts.rs): each
// run only calls the editor's invokable and answers with what it gives (R3: "" is done, a
// sentence is a refusal). A layout is layout, not wiring: it works while the profile runs.
//
//   actions(w, arg, answer): w is the window (its `editor`); arg and answer are flow_actions.js's
//   helpers.

// The four layouts, by the key the option and the `preset` argument use, in the menus' order.
var PRESETS = ["left-to-right", "top-to-bottom", "bands-by-mode", "bands-by-device"]
var PRESET_LABELS = ["Left to Right", "Top to Bottom", "Bands by Mode", "Bands by Device"]
var DEFAULT_KEY = "flow-editor-default-layout"

// What the scope argument holds as the editor takes it: JSON text; "" is the selection, else
// everything. An object is turned into its text.
function scopeText(args) {
    var s = args ? args.scope : undefined
    if (s === undefined || s === null)
        return ""
    return typeof s === "string" ? s : JSON.stringify(s)
}

// The Default Layout now, a key of PRESETS ("left-to-right" when the editor does not say).
function defaultKey(w) {
    try {
        var v = (JSON.parse(String(w.editor.optionsJson || "{}")) || {})[DEFAULT_KEY]
        return PRESETS.indexOf(v) >= 0 ? v : PRESETS[0]
    } catch (e) {
        return PRESETS[0]
    }
}

function actions(w, arg, answer) {
    function a(id, text, run, o) {
        var s = { id: "flowEditor." + id, text: text, run: run }
        for (var k in (o || {}))
            s[k] = o[k]
        return s
    }
    var scopeArg = arg("scope", "string", false,
                       "What to lay out, as JSON: {\"all\":true}, {\"box\":\"<id>\"} (its control's paths), {\"ids\":[\"<id>\"]}, " +
                       "{\"controls\":[\"<device uuid>/<control text>\"]} or {\"device\":\"<uuid>\"}; left out, the selection, else everything.")
    return [
        a("layout.apply", "Layout",
          function(args) { return answer(w.editor.applyLayout(String(args.preset), scopeText(args))) },
          { args: [ arg("preset", "string", true, "The layout: " + PRESETS.join(", ") + "."), scopeArg ] }),
        a("layout.reset", "Reset Layout",
          function(args) { return answer(w.editor.resetLayout(scopeText(args))) },
          { args: [ scopeArg ] }),
        a("option.defaultLayout", "Default Layout",
          function(args) { return answer(w.editor.setOption(DEFAULT_KEY, JSON.stringify(String(args.preset)))) },
          { args: [ arg("preset", "string", true, "The layout new items are laid out in, and Reset Layout and Tidy return to: " + PRESETS.join(", ") + ".") ],
            checked: function() { return defaultKey(w) } })
    ]
}
