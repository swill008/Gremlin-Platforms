// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Dialogs
import Gremlin.Menus
import "control_menu_insert.js" as InsertMenu
import "flow_actions.js" as FlowActions
import "flow_cull.js" as Cull
import "flow_leader_menu.js" as LeaderMenu
import "flow_leader_actions.js" as LeaderActions
import "flow_layout_menu.js" as LayoutMenu

// The right-click menu of the Binding Flow Editor's chart, on the program's
// shared ContextMenu. Each row runs a declared id through the canvas's `act`
// (R2; 3.11 "need no new id"). The rows every item shares come from what it can do (55 a, LG9:
// abilitiesOf()): an item that can be resized (a box, a control's box, a free control box, a path's
// own Mode or Claim gate, a Mode or Claim central box) has Reset Size first, then a divider (16
// S373); a box has Delete; a leader's Delete Leader, Copy Format and Paste Format are its Leader
// section's (the menu bar's Leader menu has the same). The rest are a kind's own: a box's Edit
// Settings…, Duplicate and Insert after its point; a control's box's Move Earlier, Move Later (16 S21)
// and Insert; a leader's Move Earlier, Move Later (attached only, 16 S81) and the Leader, Leader
// Ends, Outline and Arrowheads rows of flow_leader_menu.js (the menu bar's Leader menu has the
// same); a box's Reconnect to This Box while a leader with a free end is selected (L14);
// Insert on empty chart; a path's own Mode or Claim gate's Make a Central Box,
// greyed with its reason when no other path of the mode passes that gate, and
// a central box's Split into Gates (16 S70). Insert lists `editor.insertMenu(box, point)` (the
// kinds that point passes, in the Add Action Menu's order) through the one
// converter the row menu uses too (control_menu_insert.js `submenu`, 2.3).
// Every menu with rows of its own starts with Undo and Redo (with the step's name and key) and
// gets the rows its abilities allow (LG17 78 a, 79 a; 16 S386-S390): Cut, Copy, Duplicate, Paste
// Here; Copy Format, Paste Format, Copy Settings, Paste Settings; Select Same Kind, Show in Setup,
// Zoom to Selection; Align ›, Distribute ›, New Frame from Selection; a control box's History….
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

    // Rename… of a control box asks for the name in the one rename editor (LG19), made when used.
    function _askName(device, control) {
        var made = Qt.createComponent("FlowRenameDialog.qml")
        if (made.status !== Component.Ready)
            return
        made.createObject(_menu.canvas).ask(function(id, args) { return _menu.canvas.act(id, args) }, device, control,
                                            String(_menu.canvas.editor.controlName(device + "/" + control) || ""))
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

    // Reset Size (16 S373): the ids it acts on (the selection when the clicked item is in it, else
    // that item); greyed unless one of them has a size the person gave (flow_actions.js
    // canResetSize(), the declared action's own test).
    function _sizeTargets(id) {
        var picked = _selection().boxes || []
        return picked.length >= 2 && picked.indexOf(id) >= 0 ? picked : [id]
    }
    function _resetSizeRow(id) {
        var ids = _sizeTargets(id)
        var saved = FlowActions.canResetSize(_host(), ids)
        return MenuModel.action(ids.length > 1 ? qsTr("Reset %1 Sizes").arg(ids.length) : qsTr("Reset Size"),
                                _run("box.resetSize", { ids: ids.join(",") }), saved,
                                { shownOff: true, tip: saved ? "" : FlowActions.whyResetSize(),
                                  actionId: "flowEditor.box.resetSize" })
    }

    // Layout › and Reset Layout (62 a, 63 a): they act on what was clicked, as the editor's scope text: on
    // empty map everything, on a box (or a start or gate) its control's paths, on a selection of two or
    // more that holds the clicked item the selection. A layout is layout: it works while the profile runs.
    function _layoutScope(id) {
        var picked = _selection().boxes || []
        if (id === null)
            return picked.length >= 2 ? "" : JSON.stringify({ all: true })
        return picked.length >= 2 && picked.indexOf(id) >= 0 ? "" : JSON.stringify({ box: id })
    }
    function _layoutRows(id) {
        return [MenuModel.separator()].concat(LayoutMenu.menuRows(_host(), _layoutScope(id), function(call, args) {
            _menu.canvas.act(call, args)
        }))
    }

    // What the right-clicked item can do (55 a, LG9; LG17 78 a, 79 a; the Binding Flow Editor
    // only): {resize, remove, copy, format, settings, sameKind, setupRow, control, rename, paste}.
    // `resize` the item id Reset Size acts on, "" for an item that is never resized (a leader, a
    // picked control, a Pause gate, empty chart); `remove` the call Delete runs, null for an item
    // deleted another way (a leader's Delete Leader is in its Leader section; a central box splits
    // back into gates); `copy` a box Cut and Copy take; `format` a box or control box whose size
    // Copy Format holds; `settings` a box's {id, kind} for Copy and Paste Settings; `sameKind`
    // the item Select Same Kind matches; `setupRow` the control's Setup row Show in Setup picks;
    // `control` a control box's control for History…; `rename` the control Rename… and Clear Name act
    // on (a control box, a free control box; null when the owner keeps no name for it); `paste` the point
    // Paste Here pastes at
    // (empty chart). A new kind of item says here what it can do; the guard test
    // (tst_flow_canvas_menu.qml) checks that each one's menu shows those rows.
    // LG19: what Rename… and Clear Name need of a control box's control: {device, control, renamed}.
    function _renameOf(c) {
        return c.nameable === false ? null : { device: c.device, control: c.control, renamed: !!c.renamed }
    }

    function abilitiesOf(ctx) {
        var none = { resize: "", remove: null, copy: "", format: "", settings: null, sameKind: "",
                     setupRow: "", control: null, rename: null, paste: null }
        var can = function(o) {
            var out = {}
            for (var k in none)
                out[k] = o[k] !== undefined ? o[k] : none[k]
            return out
        }
        if (!ctx)
            return none
        var rowOf = function(c, mode) {
            return { row: c.device + "/" + c.control, device: c.device, control: c.control,
                     mode: Cull.modeName(_menu.canvas ? _menu.canvas.chart : null, mode) }
        }
        if (ctx.kind === "box") {
            var b = ctx.node.box
            return can({ resize: b.id, remove: { id: "box.delete", args: { box: b.id } }, copy: b.id,
                         format: b.id, settings: { id: b.id, kind: String(b.kind || "") }, sameKind: b.id })
        }
        if (ctx.kind === "start") {
            var s = ctx.node.binding
            var at = rowOf(s.control, s.mode)
            return can({ resize: s.start, format: s.start, sameKind: s.start, setupRow: at.row, control: at,
                         rename: _renameOf(s.control) })
        }
        if (ctx.kind === "pending") {
            var p = ctx.node.binding
            return p.free ? can({ resize: String(ctx.node.id), sameKind: String(ctx.node.id),
                                  setupRow: rowOf(p.control, p.mode).row,
                                  rename: _renameOf(p.control) })
                          : none
        }
        if (ctx.kind === "gate")
            return can({ resize: String(ctx.gate.id || ""), sameKind: String(ctx.gate.id || "") })
        if (ctx.kind === "central")
            return can({ resize: "central/" + ctx.gate.id, sameKind: "central/" + ctx.gate.id })
        if (ctx.kind === "chart")
            return can({ paste: { x: Math.round(ctx.x), y: Math.round(ctx.y) } })
        return none
    }

    // What the window holds for the pastes (`clipboardJson`): {boxes, format, settings}.
    function _held() {
        try {
            return JSON.parse(String(canvas && canvas.editor ? canvas.editor.clipboardJson || "{}" : "{}")) || {}
        } catch (e) {
            return {}
        }
    }

    // Undo and Redo on top (78 a), each with its step's name and key ("Undo Resize Map to vJoy
    // Ctrl+Z"); while the profile runs only the one it allows now (16 S93), so a menu with
    // nothing else still never opens blank.
    function _undoRows() {
        var e = canvas && canvas.editor ? canvas.editor : {}
        var free = _editing()
        var rows = []
        var row = function(id, text, word, on, key) {
            if (!free && !on)
                return
            rows.push(MenuModel.action(String(text || "").length ? String(text) : word, _run(id, {}), !!on,
                                       { shownOff: true, hint: key, actionId: "flowEditor." + id }))
        }
        row("undo", e.undoText, qsTr("Undo"), e.canUndo, "Ctrl+Z")
        row("redo", e.redoText, qsTr("Redo"), e.canRedo, "Ctrl+Y")
        return rows.length ? rows.concat([MenuModel.separator()]) : []
    }

    // A row that first selects `ids` (the clicked item, or the selection holding it) and then
    // runs `id`: the selection's actions on what was right-clicked.
    function _onPicked(ids, id, args) {
        return function() {
            var picked = _selection().boxes || []
            if (picked.length !== ids.length || ids.some(function(i) { return picked.indexOf(i) < 0 }))
                _menu.canvas.act("select.box", { box: ids[0] })
            _menu.canvas.act(id, args)
        }
    }

    // The rows the abilities give (78 a, 79 a), in groups split by dividers: Cut, Copy, Paste Here;
    // Copy and Paste Format, Copy and Paste Settings; Select Same Kind, Show in Setup, Zoom to
    // Selection; Align ›, Distribute ›, New Frame from Selection (2 or more selected); History….
    function _abilityRows(can) {
        var on = _editing()
        var held = _held()
        var why = function(ok, text) { return ok ? "" : text }
        var groups = []
        var clip = []
        if (can.copy) {
            var ids = _sizeTargets(can.copy)
            clip.push(MenuModel.action(qsTr("Cut"), _onPicked(ids, "cut", {}), on,
                                       { shownOff: true, tip: why(on, qsTr("The profile is running.")),
                                         actionId: "flowEditor.cut" }))
            clip.push(MenuModel.action(qsTr("Copy"), _onPicked(ids, "copy", {}), true, { actionId: "flowEditor.copy" }))
            clip.push(MenuModel.action(qsTr("Duplicate"), _run("box.duplicate", { box: can.copy }), on,
                                       { hint: "Ctrl+D", actionId: "flowEditor.box.duplicate" }))
        }
        if (can.paste) {
            var full = on && (held.boxes || 0) > 0
            clip.push(MenuModel.action(qsTr("Paste Here"), _run("paste", can.paste), full,
                                       { shownOff: true, tip: why(full, on ? qsTr("Copy or cut a box first.")
                                                                         : qsTr("The profile is running.")),
                                         actionId: "flowEditor.paste" }))
        }
        groups.push(clip)
        var look = []
        if (can.format) {
            var targets = _sizeTargets(can.format).join(",")
            look.push(MenuModel.action(qsTr("Copy Format"), _run("box.copyFormat", { box: can.format }), true,
                                       { hint: "Ctrl+Alt+C", actionId: "flowEditor.box.copyFormat" }))
            look.push(MenuModel.action(qsTr("Paste Format"), _run("box.pasteFormat", { ids: targets }), !!held.format,
                                       { shownOff: true, hint: "Ctrl+Alt+V", tip: why(!!held.format, qsTr("Copy a box's format first.")),
                                         actionId: "flowEditor.box.pasteFormat" }))
        }
        if (can.settings) {
            var same = String(held.settings || "") === can.settings.kind && can.settings.kind.length > 0
            var into = _sizeTargets(can.settings.id).join(",")
            look.push(MenuModel.action(qsTr("Copy Settings"), _run("box.copySettings", { box: can.settings.id }), true,
                                       { actionId: "flowEditor.box.copySettings" }))
            look.push(MenuModel.action(qsTr("Paste Settings"), _run("box.pasteSettings", { ids: into }), on && same,
                                       { shownOff: true,
                                         tip: why(on && same, !on ? qsTr("The profile is running.")
                                                             : qsTr("Copy the settings of a box of this kind first.")),
                                         actionId: "flowEditor.box.pasteSettings" }))
        }
        groups.push(look)
        var picks = []
        if (can.sameKind)
            picks.push(MenuModel.action(qsTr("Select Same Kind"), _run("select.sameKind", { id: can.sameKind }), true,
                                        { actionId: "flowEditor.select.sameKind" }))
        if (can.setupRow)
            picks.push(MenuModel.action(qsTr("Show in Setup"), _run("setup.reveal", { row: can.setupRow }), true,
                                        { actionId: "flowEditor.setup.reveal" }))
        var picked = _selection().boxes || []
        if (picked.length > 0)
            picks.push(MenuModel.action(qsTr("Zoom to Selection"), _run("zoomToSelection", {}), true,
                                        { actionId: "flowEditor.zoomToSelection" }))
        groups.push(picks)
        // Align and Distribute act on the selection: on its items or on empty chart (2 or more).
        var mine = can.paste || (can.sameKind && picked.indexOf(can.sameKind) >= 0)
        var arrange = []
        if (mine && picked.length >= 2) {
            var aligns = [[qsTr("Align Left"), "left"], [qsTr("Align Center"), "center"], [qsTr("Align Right"), "right"],
                          [qsTr("Align Top"), "top"], [qsTr("Align Middle"), "middle"], [qsTr("Align Bottom"), "bottom"]]
            arrange.push(MenuModel.submenu(qsTr("Align"), aligns.map(function(r) {
                return MenuModel.action(r[0], _run("align", { how: r[1] }), true, { actionId: "flowEditor.align" })
            }), [], { enabled: true }))
            var spread = picked.length >= 3
            var dist = [[qsTr("Distribute Across"), "horizontal"], [qsTr("Distribute Down"), "vertical"]]
            arrange.push(MenuModel.submenu(qsTr("Distribute"), dist.map(function(r) {
                return MenuModel.action(r[0], _run("distribute", { how: r[1] }), spread,
                                        { shownOff: true, tip: why(spread, FlowActions.whyDistribute()),
                                          actionId: "flowEditor.distribute" })
            }), [], { enabled: true }))
        }
        if (mine && picked.length >= 1)
            arrange.push(MenuModel.action(qsTr("New Frame from Selection"), _run("frame.fromSelection", {}), true,
                                          { actionId: "flowEditor.frame.fromSelection" }))
        groups.push(arrange)
        // LG19: Rename… and Clear Name (only for a control that has a name of its own) of a control box.
        if (can.rename) {
            var rn = can.rename
            var named = [MenuModel.action(qsTr("Rename…"), function() { _askName(rn.device, rn.control) },
                                          true, { actionId: "flowEditor.control.rename" })]
            if (rn.renamed)
                named.push(MenuModel.action(qsTr("Clear Name"), _run("control.clearName", { device: rn.device, control: rn.control }), true,
                                            { actionId: "flowEditor.control.clearName" }))
            groups.push(named)
        }
        if (can.control)
            groups.push([MenuModel.action(qsTr("History…"), _run("control.history", {
                device: can.control.device, control: can.control.control, mode: can.control.mode }), true,
                { actionId: "flowEditor.control.history" })])
        var out = []
        groups.forEach(function(g) {
            if (g.length)
                out = out.concat([MenuModel.separator()], g)
        })
        return out
    }

    // The shared rows on top: Undo and Redo, then Reset Size and a divider for an item that can be
    // resized (16 S373).
    function _topRows(can) {
        return can.resize ? [_resetSizeRow(can.resize), MenuModel.separator()] : []
    }
    // The shared Delete row, or null.
    function _deleteRow(can) {
        if (!can.remove)
            return null
        return MenuModel.action(qsTr("Delete"), _run(can.remove.id, can.remove.args), _editing(),
                                { danger: true, hint: "Delete", actionId: "flowEditor." + can.remove.id })
    }
    // A kind's menu: Undo and Redo, then the shared rows round its own (`own`, then the ability
    // rows, before Delete; `after` after it: a box's Reconnect to This Box and Insert); null when
    // it has no row of its own at all (Undo and Redo alone make no menu, D-16-NO-EMPTY-MENU).
    function _menuOf(kind, title, can, own, after, sections) {
        var keep = function(r) { return r !== null && r !== undefined }
        var rows = _topRows(can).concat(own.filter(keep)).concat(_abilityRows(can))
        var del = _deleteRow(can)
        if (del)
            rows.push(del)
        rows = rows.concat((after || []).filter(keep))
        if (!rows.length && !(sections || []).length)
            return null
        return MenuModel.menu(kind, title, _tidy(_undoRows().concat(rows)), sections || [])
    }
    // No divider first, last or twice in a row.
    function _tidy(rows) {
        var out = []
        rows.forEach(function(r) {
            var line = r && r.kind === "separator"
            if (line && (!out.length || out[out.length - 1].kind === "separator"))
                return
            out.push(r)
        })
        while (out.length && out[out.length - 1].kind === "separator")
            out.pop()
        return out
    }

    function modelFor(ctx) {
        if (!ctx)
            return null
        var on = _editing()
        var can = abilitiesOf(ctx)
        // The person's central boxes are layout: like a move, they run while the profile runs (16 S70).
        if (ctx.kind === "gate") {
            var g = ctx.gate
            var why = g.joinable ? "" : qsTr("No other path in this mode passes this gate.")
            return _menuOf("flow-gate", "", can, [
                MenuModel.action(qsTr("Make a Central Box"), _run("gate.joinCentral", { start: g.start, gate: g.gate }),
                                 !!g.joinable, { shownOff: true, tip: why, actionId: "flowEditor.gate.joinCentral" })
            ].concat(_layoutRows(g.start)))
        }
        if (ctx.kind === "central") {
            return _menuOf("flow-central", "", can, [
                MenuModel.action(qsTr("Split into Gates"), _run("central.split", { central: ctx.gate.id }), true,
                                 { actionId: "flowEditor.central.split" })
            ])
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
            return _menuOf("flow-leader", "", can, rows, [], built.sections)
        }
        if (ctx.kind === "box") {
            var b = ctx.node.box
            var pts = b.points || []
            var point = ctx.point !== undefined && ctx.point !== null ? ctx.point
                      : (pts.length === 1 ? pts[0].name : null)
            var picked = _selection().boxes || []
            // With 2 or more boxes selected, their one settings window first (16 S83; 3.9).
            var several = picked.length >= 2 && picked.indexOf(b.id) >= 0
            return _menuOf("flow-box", b.name, can, [
                several ? MenuModel.action(qsTr("Edit Settings of %1 Boxes…").arg(picked.length),
                                           _run("boxes.edit", {}), on,
                                           { actionId: "flowEditor.boxes.edit" })
                        : MenuModel.action(qsTr("Edit Settings…"), _run("box.edit", { box: b.id }), true,
                                           { hint: "Enter", actionId: "flowEditor.box.edit" }),
                // On a selected box only (16 S177).
                picked.indexOf(b.id) >= 0 ? _saveFlowRow() : null
            ], [
                _reconnectRow(b.id, ctx),
                point !== null ? insertRows(b.id, point, function(tag) {
                    return { id: "box.add", args: { kind: tag, after: { box: b.id, point: point } } }
                }) : null
            ].concat(_layoutRows(b.id)))
        }
        if (ctx.kind === "start") {
            var s = ctx.node.binding
            var title = s.control.device_name + " · " + s.control.label
            return _menuOf("flow-start", title, can, [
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
            ].concat(_layoutRows(s.start)))
        }
        if (ctx.kind === "pending") {
            var p = ctx.node.binding
            var mode = Cull.modeName(canvas.chart, ctx.node.binding.mode)
            var ins = insertRows("", "", function(tag) {
                return { id: "binding.add", args: { device: p.control.device, control: p.control.control,
                                                    mode: mode, kind: tag } }
            })
            return _menuOf("flow-pending", p.control.device_name + " · " + p.control.label, can, [ins])
        }
        if (ctx.kind === "chart") {
            var at = insertRows("", "", function(tag) {
                return { id: "box.add", args: { kind: tag, x: Math.round(ctx.x), y: Math.round(ctx.y) } }
            })
            return _menuOf("flow-chart", "", can, [at, _saveFlowRow()].concat(_layoutRows(null)))
        }
        return null
    }
}
