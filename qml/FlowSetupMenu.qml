// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Menus
import "flow_layout_menu.js" as LayoutMenu

// The right-click menu of the Binding Flow Editor's Setup tree (16 S62; the user, 2026-12-25,
// 70 a), on the program's shared ContextMenu. An Unbound row has Show on Map and Delete, then
// Layout › and Reset Layout; a control, a group of controls (Axes, Buttons...) and a device row
// have Layout › and Reset Layout; a control and a device row start with Open View and a divider
// (89 a-99 a, picture V2). Layout and Reset Layout are N-LAYOUT's rows
// (flow_layout_menu.js `rows(w, scope)`), here with the scope the row names: `{"ids": [...]}`
// for an Unbound row's boxes, `{"controls": ["<device>/<control>", ...]}` for a control or a
// group, `{"device": "<uuid>"}` for a device. Each row runs a declared id through the window's
// `act` (R2). Delete runs `unbound.show` and then the existing `delete`: one Undo step.
// Rows that change the profile are greyed while it runs (16 S92); Show on Map changes nothing.
ContextMenu {
    id: _menu

    // The window (WindowBindingFlowEditor.qml): its `editor` and `act`.
    property var win: null
    // What was right-clicked: {kind: "unbound" | "control" | "group" | "device", id, boxes?,
    // controls?, device?}.
    property var context: null

    build: function() { return _menu.modelFor(_menu.context) }

    function openFor(ctx, item, x, y) {
        context = ctx
        var m = modelFor(ctx)
        if (!hasShownRows(m))
            return false
        openAt(item, x, y)
        return true
    }

    // Rename… of a control asks for the name in the one rename editor (LG19), made when used.
    function _askName(device, control) {
        var made = Qt.createComponent("FlowRenameDialog.qml")
        if (made.status !== Component.Ready)
            return
        made.createObject(_menu.win).ask(function(id, args) { return _menu.win.act(id, args) }, device, control,
                                         String(_menu.win.editor.controlName(device + "/" + control) || ""))
    }

    function _run(id, args) {
        return function() { _menu.win.act(id, args) }
    }

    function _editing() {
        return !(_menu.win && _menu.win.editor && _menu.win.editor.running)
    }

    // The scope text a row names (the layout calls' `scope`).
    function scopeOf(ctx) {
        if (ctx.kind === "unbound")
            return JSON.stringify({ ids: ctx.boxes || [] })
        if (ctx.kind === "device")
            return JSON.stringify({ device: String(ctx.device || "") })
        return JSON.stringify({ controls: ctx.controls || [] })
    }

    // The view.open arguments of a control row (its id "<device>/<control>") or a device row.
    function openArgs(ctx) {
        if (ctx.kind === "device")
            return { device: String(ctx.device || "") }
        var id = String((ctx.controls || [""])[0])
        var at = id.indexOf("/")
        return { device: id.substring(0, at), control: id.substring(at + 1) }
    }

    // Layout › and Reset Layout, from N-LAYOUT's rows.
    function layoutRows(ctx) {
        var scope = scopeOf(ctx)
        var out = []
        LayoutMenu.rows(_menu.win, scope).forEach(function(r) {
            var tip = r.enabled === false ? String(r.reason || "") : ""
            if (r.sub) {
                var subs = r.sub.map(function(s) {
                    return MenuModel.action(s.text, _run("layout.apply", { preset: s.preset, scope: scope }),
                                            r.enabled !== false, { actionId: "flowEditor.layout.apply" })
                })
                out.push(MenuModel.submenu(r.text, subs, [], { enabled: r.enabled !== false,
                                                               actionId: "flowEditor.layout.apply" }))
            } else {
                out.push(MenuModel.action(r.text, _run("layout.reset", { scope: scope }), r.enabled !== false,
                                          { shownOff: true, tip: tip, actionId: "flowEditor.layout.reset" }))
            }
        })
        return out
    }

    function modelFor(ctx) {
        if (!ctx)
            return null
        var rows = []
        if (ctx.kind === "unbound") {
            rows.push(MenuModel.action(qsTr("Show on Map"), _run("unbound.show", { id: ctx.id }), true,
                                       { actionId: "flowEditor.unbound.show" }))
            rows.push(MenuModel.action(qsTr("Delete"), function() {
                          _menu.win.act("unbound.show", { id: ctx.id })
                          _menu.win.act("delete", {})
                      }, _editing(),
                      { danger: true, shownOff: true, hint: "Delete",
                        tip: _editing() ? "" : qsTr("The profile is running."),
                        actionId: "flowEditor.delete" }))
            rows.push(MenuModel.separator())
        }
        // Open View, first (picture V2): a control's or a device's own view.
        if (ctx.kind === "control" || ctx.kind === "device") {
            rows.push(MenuModel.action(qsTr("Open View"), _run("view.open", openArgs(ctx)), true,
                                       { actionId: "flowEditor.view.open" }))
            rows.push(MenuModel.separator())
        }
        // LG19: Rename… and Clear Name of a control (Clear only when it has a name of its own).
        if (ctx.kind === "control" && ctx.nameable) {
            var at = openArgs(ctx)
            rows.push(MenuModel.action(qsTr("Rename…"), function() { _askName(at.device, at.control) },
                                       true, { actionId: "flowEditor.control.rename" }))
            if (ctx.renamed)
                rows.push(MenuModel.action(qsTr("Clear Name"), _run("control.clearName", at), true,
                                           { actionId: "flowEditor.control.clearName" }))
            rows.push(MenuModel.separator())
        }
        rows = rows.concat(layoutRows(ctx))
        return MenuModel.menu("flow-setup", "", rows, [])
    }
}
