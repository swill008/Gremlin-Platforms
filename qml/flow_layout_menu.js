// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus
.import "flow_layout_actions.js" as LayoutActions

// The one builder of the layout rows (62 a, 63 a): Layout › (Left to Right, Top to Bottom, Bands
// by Mode, Bands by Device) and Reset Layout. The map's right-click menu (FlowCanvasMenu.qml)
// and the Setup tree's (FlowSetupMenu.qml) both render what `rows()` gives, and Arrange and
// Options use the same words; each row runs a declared action of flow_layout_actions.js through
// the host's `run(id, args)` (id without "flowEditor.").
//
// `scope` is what the row acts on, as the editor's scope text (JSON): the map passes
// {"all":true} on empty map, {"box":id} on a box and "" (the selection) when the clicked item is
// in a selection of two or more; the Setup tree passes controls / device / ids by the row clicked.

var M = Menus.MenuModel

var NOTHING = "There's nothing to lay out here."

// Whether the map draws anything a layout could place (chart_json: bindings, boxes).
function hasItems(w) {
    var c = w.canvas && w.canvas.chart ? w.canvas.chart : null
    if (!c)
        return true
    return (c.bindings || []).length + (c.boxes || []).length > 0
}

// The rows, as plain data: [{text: "Layout", sub: [{text, preset}]}, {text: "Reset Layout"}], each
// with `enabled` and `reason` (what is missing, "" when enabled).
function rows(w, scope) {
    var on = hasItems(w)
    var why = on ? "" : NOTHING
    var sub = LayoutActions.PRESETS.map(function(key, i) {
        return { text: LayoutActions.PRESET_LABELS[i], preset: key, enabled: on, reason: why }
    })
    return [
        { text: "Layout", actionId: "flowEditor.layout.apply", scope: scope, enabled: on, reason: why, sub: sub },
        { text: "Reset Layout", actionId: "flowEditor.layout.reset", scope: scope, enabled: on, reason: why }
    ]
}

// The same rows as MenuModel items for a ContextMenu: `run(id, args)` runs an action.
function menuRows(w, scope, run) {
    return rows(w, scope).map(function(row) {
        if (row.sub === undefined)
            return M.action(row.text, function() { run("layout.reset", { scope: scope }) }, row.enabled,
                            { shownOff: true, tip: row.reason, actionId: row.actionId })
        var items = row.sub.map(function(s) {
            return M.action(s.text, function() { run("layout.apply", { preset: s.preset, scope: scope }) }, s.enabled,
                            { shownOff: true, tip: s.reason, actionId: row.actionId })
        })
        return M.submenu(row.text, items, [], { enabled: row.enabled, actionId: row.actionId })
    })
}

// One of the editor's program options as `optionsJson` gives it (`fallback` when it does not).
function optionOf(w, key, fallback) {
    try {
        var v = (JSON.parse(String(w.editor.optionsJson || "{}")) || {})[key]
        return v === undefined ? fallback : v
    } catch (e) {
        return fallback
    }
}
