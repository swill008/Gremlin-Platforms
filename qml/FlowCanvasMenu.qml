// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Menus
import "control_menu_insert.js" as InsertMenu

// The right-click menu of the Binding Flow Editor's chart, on the program's
// shared ContextMenu. Each row runs a declared id through the canvas's `act`
// (R2; 3.11 "need no new id"): a box's Edit Settings…, Duplicate, Delete and
// Insert after its point; a control's box's Move Earlier, Move Later (16 S21)
// and Insert; a connection's Move Earlier, Move Later and Delete (16 S81);
// Insert on empty chart. Insert lists `editor.insertMenu(box, point)` (the
// kinds that point passes, in the Add Action Menu's order) through the one
// converter the row menu uses too (control_menu_insert.js `submenu`, 2.3).
// Rows that change the profile are greyed while it runs (16 S92).
ContextMenu {
    id: _menu

    // The FlowCanvas.
    property var canvas: null
    // What was right-clicked: {kind: "box" | "start" | "pending" | "connection"
    // | "chart", node?, point?, connection?, x, y} (drawn places, R4).
    property var context: null

    build: function() { return _menu.modelFor(_menu.context) }

    function openFor(ctx, item, x, y) {
        context = ctx
        // A menu with no rows never opens (16 S15, D-16-NO-EMPTY-MENU).
        var m = modelFor(ctx)
        // Judged by the rows ContextMenu would show: while the profile runs
        // every row is greyed and hidden, so such a menu would open blank.
        if (!hasShownRows(m))
            return false
        openAt(item, x, y)
        return true
    }

    function _run(id, args) {
        return function() { _menu.canvas.act(id, args) }
    }

    // Why a connection can't move earlier (or later): "" when it can (16 S21).
    function _moveWhy(c, earlier) {
        return String(_menu.canvas.editor.connectionMoveReason(c, earlier) || "")
    }

    function _editing() {
        return !(_menu.canvas && _menu.canvas.editor && _menu.canvas.editor.running)
    }

    // The Insert submenu for `editor.insertMenu(box, point)`, or null when no
    // kind fits; `make(tag)` gives the id and arguments a row runs.
    function insertRows(box, point, make) {
        var editor = canvas ? canvas.editor : null
        var kinds = editor ? JSON.parse(editor.insertMenu(box, point) || "{}") : {}
        var on = _editing()
        var sub = InsertMenu.submenu(kinds, function(k) {
            var call = make(k.tag)
            return MenuModel.action(k.name, _run(call.id, call.args), on, { actionId: "flowEditor." + call.id })
        }, { enabled: on })
        return sub.quick.length || sub.sections.length ? sub : null
    }

    function modelFor(ctx) {
        if (!ctx)
            return null
        var on = _editing()
        if (ctx.kind === "connection") {
            var c = ctx.connection
            return MenuModel.menu("flow-connection", "", [
                MenuModel.action(qsTr("Move Earlier"), _run("connection.moveEarlier", { connection: c }),
                                 on && !_moveWhy(c, true),
                                 { actionId: "flowEditor.connection.moveEarlier" }),
                MenuModel.action(qsTr("Move Later"), _run("connection.moveLater", { connection: c }),
                                 on && !_moveWhy(c, false),
                                 { actionId: "flowEditor.connection.moveLater" }),
                MenuModel.action(qsTr("Delete"), _run("connection.delete", { connection: c }), on,
                                 { danger: true, hint: "Delete", actionId: "flowEditor.connection.delete" })
            ], [])
        }
        if (ctx.kind === "box") {
            var b = ctx.node.box
            var pts = b.points || []
            var point = ctx.point !== undefined && ctx.point !== null ? ctx.point
                      : (pts.length === 1 ? pts[0].name : null)
            var rows = [
                MenuModel.action(qsTr("Edit Settings…"), _run("box.edit", { box: b.id }), true,
                                 { hint: "Enter", actionId: "flowEditor.box.edit" }),
                MenuModel.action(qsTr("Duplicate"), _run("box.duplicate", { box: b.id }), on,
                                 { hint: "Ctrl+D", actionId: "flowEditor.box.duplicate" }),
                MenuModel.action(qsTr("Delete"), _run("box.delete", { box: b.id }), on,
                                 { danger: true, hint: "Delete", actionId: "flowEditor.box.delete" })
            ]
            if (point !== null)
                rows.push(insertRows(b.id, point, function(tag) {
                    return { id: "box.add", args: { kind: tag, after: { box: b.id, point: point } } }
                }))
            return MenuModel.menu("flow-box", b.name, rows, [])
        }
        if (ctx.kind === "start") {
            var s = ctx.node.binding
            var title = s.control.device_name + " · " + s.control.label
            return MenuModel.menu("flow-start", title, [
                MenuModel.action(qsTr("Edit Settings…"), _run("box.edit", { box: s.start }), true,
                                 { hint: "Enter", actionId: "flowEditor.box.edit" }),
                MenuModel.action(qsTr("Move Earlier"), _run("binding.moveEarlier", { binding: s.start }), on,
                                 { actionId: "flowEditor.binding.moveEarlier" }),
                MenuModel.action(qsTr("Move Later"), _run("binding.moveLater", { binding: s.start }), on,
                                 { actionId: "flowEditor.binding.moveLater" }),
                insertRows(s.start, "", function(tag) {
                    return { id: "box.add", args: { kind: tag, after: { box: s.start } } }
                })
            ], [])
        }
        if (ctx.kind === "pending") {
            var p = ctx.node.binding
            var mode = canvas.chart.lanes[ctx.node.lane].mode
            var ins = insertRows("", "", function(tag) {
                return { id: "binding.add", args: { device: p.control.device, control: p.control.control,
                                                    mode: mode, kind: tag } }
            })
            return ins ? MenuModel.menu("flow-pending", p.control.device_name + " · " + p.control.label, [ins], []) : null
        }
        if (ctx.kind === "chart") {
            var at = insertRows("", "", function(tag) {
                return { id: "box.add", args: { kind: tag, x: Math.round(ctx.x), y: Math.round(ctx.y) } }
            })
            return at ? MenuModel.menu("flow-chart", "", [at], []) : null
        }
        return null
    }
}
