// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Dialogs
import Gremlin.Menus
import "control_menu_insert.js" as InsertMenu
import "flow_cull.js" as Cull
import "flow_leader_menu.js" as LeaderMenu
import "flow_leader_actions.js" as LeaderActions

// The right-click menu of the Binding Flow Editor's chart, on the program's
// shared ContextMenu. Each row runs a declared id through the canvas's `act`
// (R2; 3.11 "need no new id"): a box's Reset Size (first row, then a divider; 16 S373), Edit Settings…, Duplicate, Delete and
// Insert after its point; a control's box's Move Earlier, Move Later (16 S21)
// and Insert; a leader's Move Earlier, Move Later (attached only, 16 S81) and the Leader, Leader
// Ends, Outline and Arrowheads rows of flow_leader_menu.js (the menu bar's Leader menu has the
// same); a box's Reconnect to This Box while a leader with a free end is selected (L14);
// Insert on empty chart; a path's own Mode or Claim gate's Make a Central Box,
// greyed with its reason when no other path of the mode passes that gate, and
// a central box's Split into Gates (16 S70). Insert lists `editor.insertMenu(box, point)` (the
// kinds that point passes, in the Add Action Menu's order) through the one
// converter the row menu uses too (control_menu_insert.js `submenu`, 2.3).
// Rows that change the profile are greyed while it runs (16 S92). Save as Flow… (16 S177)
// is on a selected box's menu and on empty chart while boxes are selected; greyed with
// "Select boxes first." when only controls are, and never greyed for the Run (it changes
// nothing in the profile).
ContextMenu {
    id: _menu

    // The FlowCanvas.
    property var canvas: null
    // What was right-clicked: {kind: "box" | "start" | "pending" | "leader"
    // | "gate" | "central" | "chart", node?, point?, leader?, segment?, spine?, gate?, x, y}
    // (drawn places, R4).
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

    // Why a control box's binding can't move earlier (or later) among its control's: "" when it
    // can (16 S21).
    function _bindingMoveWhy(s, earlier) {
        return String(_menu.canvas.editor.bindingMoveReason(s, earlier) || "")
    }

    function _editing() {
        return !(_menu.canvas && _menu.canvas.editor && _menu.canvas.editor.running)
    }

    // What flow_leader_menu.js and flow_leader_actions.js call "the window": the editor and the
    // canvas.
    function _host() {
        return { editor: _menu.canvas.editor, canvas: _menu.canvas }
    }

    // Leader Color…: the leaders it is for are kept while the dialog is open.
    property string _colorIds: ""
    ColorDialog {
        id: _colorDlg
        title: "Choose Color"
        onAccepted: _menu.canvas.act("leader.style", { ids: _menu._colorIds, color: selectedColor.toString() })
    }

    // A box's Reconnect to This Box (L14): shown while one selected leader has a free end; it
    // attaches that end (both free: the one nearer the box's middle).
    function _reconnectRow(b, ctx) {
        var sel = LeaderActions.selectedLeaders(_host())
        if (sel.length !== 1)
            return null
        var l = LeaderActions.leaderOf(_host(), sel[0])
        var size = _menu.canvas.chart && _menu.canvas.chart.layout ? _menu.canvas.chart.layout.box || {} : {}
        var end = LeaderMenu.endToReconnect(l, ctx.node.x + (size.w || 0) / 2, ctx.node.y + (size.h || 0) / 2)
        if (!end.length)
            return null
        return MenuModel.action(qsTr("Reconnect to This Box"), _run("leader.reconnect", { id: sel[0], end: end, box: b }),
                                _editing(), { shownOff: true, tip: _editing() ? "" : qsTr("The profile is running."),
                                              actionId: "flowEditor.leader.reconnect" })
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

    // The editor's selection: {boxes: [ids], leaders: [ids], spine, frames}.
    function _selection() {
        var editor = canvas ? canvas.editor : null
        try {
            return JSON.parse(String(editor ? editor.selectionJson : "{}")) || {}
        } catch (e) {
            return {}
        }
    }

    // Save as Flow… (16 S177): the row, or null when no box is selected at all; greyed with the
    // editor's reason when only controls are.
    function _saveFlowRow() {
        if ((_selection().boxes || []).length === 0)
            return null
        var why = String(canvas.editor.saveFlowReason || "")
        return MenuModel.action(qsTr("Save as Flow…"), _run("flow.save", {}), why.length === 0,
                                { shownOff: true, tip: why, actionId: "flowEditor.flow.save" })
    }

    // Reset Size (16 S373): the ids it acts on (the selection when the clicked box is in it, else
    // that box) and whether any of them has a size the person gave (chart_json's `size.saved`).
    function _sizeTargets(id) {
        var picked = _selection().boxes || []
        return picked.length >= 2 && picked.indexOf(id) >= 0 ? picked : [id]
    }
    function _anySaved(ids) {
        var boxes = (canvas && canvas.chart && canvas.chart.boxes) || []
        return boxes.some(function(x) { return ids.indexOf(x.id) >= 0 && !!x.size && !!x.size.saved })
    }
    function _resetSizeRow(id) {
        var ids = _sizeTargets(id)
        var saved = _anySaved(ids)
        return MenuModel.action(ids.length > 1 ? qsTr("Reset %1 Sizes").arg(ids.length) : qsTr("Reset Size"),
                                _run("box.resetSize", { ids: ids.join(",") }), saved,
                                { shownOff: true, tip: saved ? "" : qsTr("That box already has its normal size."),
                                  actionId: "flowEditor.box.resetSize" })
    }

    function modelFor(ctx) {
        if (!ctx)
            return null
        var on = _editing()
        // The person's central boxes are layout: like a move, they run while the profile runs (16 S70).
        if (ctx.kind === "gate") {
            var g = ctx.gate
            var why = g.joinable ? "" : qsTr("No other path in this mode passes this gate.")
            return MenuModel.menu("flow-gate", "", [
                MenuModel.action(qsTr("Make a Central Box"), _run("gate.joinCentral", { start: g.start, gate: g.gate }),
                                 !!g.joinable, { shownOff: true, tip: why, actionId: "flowEditor.gate.joinCentral" })
            ], [])
        }
        if (ctx.kind === "central") {
            return MenuModel.menu("flow-central", "", [
                MenuModel.action(qsTr("Split into Gates"), _run("central.split", { central: ctx.gate.id }), true,
                                 { actionId: "flowEditor.central.split" })
            ], [])
        }
        if (ctx.kind === "leader") {
            var c = String(ctx.leader)
            var l = LeaderActions.leaderOf(_host(), c)
            // Move Earlier and Later are for an attached leader (a connection, 16 S21, S81).
            var attached = !!l && !l.loose
            var rows = attached ? [
                MenuModel.action(qsTr("Move Earlier"), _run("connection.moveEarlier", { connection: c }),
                                 on && !_moveWhy(c, true),
                                 { shownOff: on, tip: _moveWhy(c, true),
                                   actionId: "flowEditor.connection.moveEarlier" }),
                MenuModel.action(qsTr("Move Later"), _run("connection.moveLater", { connection: c }),
                                 on && !_moveWhy(c, false),
                                 { shownOff: on, tip: _moveWhy(c, false),
                                   actionId: "flowEditor.connection.moveLater" })
            ] : []
            var built = LeaderMenu.rows(_host(), {
                ctx: ctx,
                run: function(id, args) { _menu.canvas.act(id, args) },
                pickColor: function(ids, current) {
                    _colorIds = ids
                    if (current.length)
                        _colorDlg.selectedColor = current
                    _colorDlg.open()
                }
            })
            return MenuModel.menu("flow-leader", "", rows, built.sections)
        }
        if (ctx.kind === "box") {
            var b = ctx.node.box
            var pts = b.points || []
            var point = ctx.point !== undefined && ctx.point !== null ? ctx.point
                      : (pts.length === 1 ? pts[0].name : null)
            var picked = _selection().boxes || []
            // With 2 or more boxes selected, their one settings window first (16 S83; 3.9).
            var several = picked.length >= 2 && picked.indexOf(b.id) >= 0
            // Reset Size is the first row, then a divider (16 S373).
            var rows = [
                _resetSizeRow(b.id),
                MenuModel.separator(),
                several ? MenuModel.action(qsTr("Edit Settings of %1 Boxes…").arg(picked.length),
                                           _run("boxes.edit", {}), on,
                                           { actionId: "flowEditor.boxes.edit" })
                        : MenuModel.action(qsTr("Edit Settings…"), _run("box.edit", { box: b.id }), true,
                                           { hint: "Enter", actionId: "flowEditor.box.edit" }),
                MenuModel.action(qsTr("Duplicate"), _run("box.duplicate", { box: b.id }), on,
                                 { hint: "Ctrl+D", actionId: "flowEditor.box.duplicate" }),
                MenuModel.action(qsTr("Delete"), _run("box.delete", { box: b.id }), on,
                                 { danger: true, hint: "Delete", actionId: "flowEditor.box.delete" })
            ]
            // On a selected box only (16 S177).
            if ((_selection().boxes || []).indexOf(b.id) >= 0)
                rows.splice(4, 0, _saveFlowRow())
            rows.push(_reconnectRow(b.id, ctx))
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
                MenuModel.action(qsTr("Move Earlier"), _run("binding.moveEarlier", { binding: s.start }),
                                 on && !_bindingMoveWhy(s.start, true),
                                 { shownOff: true, tip: _bindingMoveWhy(s.start, true),
                                   actionId: "flowEditor.binding.moveEarlier" }),
                MenuModel.action(qsTr("Move Later"), _run("binding.moveLater", { binding: s.start }),
                                 on && !_bindingMoveWhy(s.start, false),
                                 { shownOff: true, tip: _bindingMoveWhy(s.start, false),
                                   actionId: "flowEditor.binding.moveLater" }),
                _reconnectRow(s.start, ctx),
                insertRows(s.start, "", function(tag) {
                    return { id: "box.add", args: { kind: tag, after: { box: s.start } } }
                })
            ], [])
        }
        if (ctx.kind === "pending") {
            var p = ctx.node.binding
            var mode = Cull.modeName(canvas.chart, ctx.node.binding.mode)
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
            var chartRows = [at, _saveFlowRow()].filter(function(r) { return r !== null })
            return chartRows.length ? MenuModel.menu("flow-chart", "", chartRows, []) : null
        }
        return null
    }
}
