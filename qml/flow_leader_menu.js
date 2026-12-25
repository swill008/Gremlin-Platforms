// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus
.import "flow_leader_actions.js" as LeaderActions

// The one builder of the leader rows (16 S57, S61; to-do 272, L4, L5, L10, L11): Leader,
// Leader Ends, Outline and Arrowheads, with the Device Mapping Editor's names (rig_menu.js
// _leader / _leaderEnds; "Color", never "Colour", and the same menu in both places, 07 S134).
// The canvas's right-click menu (FlowCanvasMenu.qml) and the menu bar's Leader menu
// (FlowLeaderMenu.qml) both read what `rows()` gives; each row runs a declared action of
// flow_leader_actions.js through the host's `run(id, args)` (id without "flowEditor.").
//
// What CANVAS gives the right-click menu for a leader (contract Addendum A 2):
//   { kind: "leader", leader: <id>, segment?: <int>, spine?: <int>, x: <world x>, y: <world y> }
// The menu bar's Leader menu has no context: it works on the selected leaders, the segment
// leading to the selected spine (else the first), and the selected spine.
//
//   rows(w, o): w is the window (its `editor`, `canvas`); o = { ctx, run, pickColor }.
//   ctx is the right-click's context or null; run(id, args) runs an action; pickColor(ids,
//   current) asks for a color and runs leader.style {ids, color} with it.
// It answers { quick: [], sections: [...] } for MenuModel.menu(kind, title, quick, sections).

var M = Menus.MenuModel

var WEIGHTS = [8, 11, 15, 20, 25, 30, 40]
var SHAPES = ["curved", "straight", "right-angle"]
var SHAPE_LABELS = ["Curved", "Straight", "Right-Angle"]
var OUTLINES = ["solid", "dashed", "dotted"]
var OUTLINE_LABELS = ["Solid", "Dashed", "Dotted"]
var HEADS = ["none", "solid", "hollow"]
var HEAD_LABELS = ["None", "Solid", "Hollow"]

// The leaders the rows work on: the right-clicked one with the selection it belongs to, else
// the selection.
function targets(w, ctx) {
    var sel = LeaderActions.selectedLeaders(w)
    if (ctx && ctx.leader !== undefined && ctx.leader !== null) {
        var id = String(ctx.leader)
        return sel.indexOf(id) >= 0 ? sel : [id]
    }
    return sel
}

// The segment "This Segment" works on, and the spine "Delete Spine" does (-1: none).
function segmentOf(w, ctx) {
    if (ctx && ctx.segment !== undefined && ctx.segment !== null)
        return Number(ctx.segment)
    var s = LeaderActions.selection(w).spine
    return s && s.index >= 0 ? Number(s.index) : 0
}
function spineOf(w, ctx) {
    if (ctx && ctx.spine !== undefined && ctx.spine !== null)
        return Number(ctx.spine)
    var s = LeaderActions.selection(w).spine
    return s ? Number(s.index) : -1
}

// The shape of segment k of a chart leader (0 leaves the output end; k leaves spine k-1).
function shapeOfSegment(l, k) {
    if (!l)
        return ""
    if (k <= 0)
        return String(l.first || "right-angle")
    var sp = l.spines || []
    return k - 1 < sp.length ? String(sp[k - 1].shape || "right-angle") : ""
}

function rows(w, o) {
    var ctx = o.ctx || null
    var ids = targets(w, ctx)
    var first = ids.length ? LeaderActions.leaderOf(w, ids[0]) : null
    var one = ids.length === 1
    var has = ids.length > 0
    var running = !!w.editor.running
    var seg = segmentOf(w, ctx)
    var spine = spineOf(w, ctx)
    var csv = ids.join(",")
    var style = first && first.style ? first.style : {}
    var none = has ? "" : LeaderActions.NO_LEADER
    function act(id, args) { return function() { o.run(id, args) } }
    function anyHas(f) {
        for (var i = 0; i < ids.length; i++) {
            var l = LeaderActions.leaderOf(w, ids[i])
            if (l && f(l))
                return true
        }
        return false
    }
    function allShape() {
        var s = ""
        for (var i = 0; i < ids.length; i++) {
            var l = LeaderActions.leaderOf(w, ids[i])
            for (var j = 0; l && j <= (l.spines || []).length; j++) {
                var v = shapeOfSegment(l, j)
                if (s === "")
                    s = v
                else if (s !== v)
                    return ""
            }
        }
        return s
    }
    // Where Add Spine puts it: the middle of the segment (the canvas's leaderMid, world point).
    function addSpine(shape) {
        return function() {
            var at = w.canvas && w.canvas.leaderMid ? w.canvas.leaderMid(ids[0], Math.max(0, seg)) : null
            if (at)
                o.run("leader.spine.add", { id: ids[0], segment: Math.max(0, seg), shape: shape,
                                            x: Math.round(at.x), y: Math.round(at.y) })
        }
    }
    function pickShape(text, segment, current) {
        return M.pick(text, SHAPES, SHAPE_LABELS, current, function(v) {
            o.run("leader.segment", { id: ids[0], segment: segment, shape: v })
        }, one, { actionId: "flowEditor.leader.segment" })
    }
    function endRow(text, side, attached) {
        var why = !one ? (has ? "Select one leader." : none) : (attached ? (running ? LeaderActions.RUNNING : "") : "That end is already free.")
        return M.action(text, act("leader.detach", { id: ids[0], end: side }), one && attached && !running,
                        { actionId: "flowEditor.leader.detach", shownOff: true, tip: why })
    }
    function styleRow(label, values, labels, key, current) {
        return M.pick(label, values, labels, current, function(v) {
            var a = { ids: csv }
            a[key] = v
            o.run("leader.style", a)
        }, has, { actionId: "flowEditor.leader.style", tip: none })
    }

    var leader = M.section("leader", "Leader", [
        M.action("Leader Color…", function() { o.pickColor(csv, String(style.color || "")) }, has,
                 { actionId: "flowEditor.leader.style", shownOff: true, tip: none }),
        styleRow("Weight", WEIGHTS, WEIGHTS.map(function(x) { return (x / 10).toFixed(1) }), "weight",
                 function(v) { return Number(style.weight) === v }),
        M.action("Add Straight Spine", addSpine("straight"), one,
                 { actionId: "flowEditor.leader.spine.add", shownOff: true, tip: one ? "" : (has ? "Select one leader." : none) }),
        M.action("Add Curved Spine", addSpine("curved"), one,
                 { actionId: "flowEditor.leader.spine.add", shownOff: true, tip: one ? "" : (has ? "Select one leader." : none) }),
        pickShape("This Segment", seg, function(v) { return shapeOfSegment(first, seg) === v }),
        M.pick("All Segments", SHAPES, SHAPE_LABELS, function(v) { return allShape() === v }, function(v) {
            for (var i = 0; i < ids.length; i++)
                o.run("leader.segment", { id: ids[i], segment: -1, shape: v })
        }, has, { actionId: "flowEditor.leader.segment", tip: none }),
        M.action("Clear All Spines", act("leader.spine.clear", { ids: csv }),
                 has && anyHas(function(l) { return (l.spines || []).length > 0 }),
                 { actionId: "flowEditor.leader.spine.clear", shownOff: true, tip: none }),
        M.action("Delete Spine", act("leader.spine.delete", { id: ids[0], index: spine }), one && spine >= 0,
                 { actionId: "flowEditor.leader.spine.delete", shownOff: true, tip: spine >= 0 ? "" : "Select a spine first." }),
        M.action("Delete Leader", act("leader.delete", { ids: csv }), LeaderActions.canDeleteLeaders(w, { ids: csv }),
                 { actionId: "flowEditor.leader.delete", danger: true, hint: "Delete", shownOff: true,
                                         tip: LeaderActions.canDeleteLeaders(w, { ids: csv }) ? "" : LeaderActions.whyDeleteLeaders(w, { ids: csv }) }),
        // The Mapping Editor's Copy Format and Paste Format, last in the section (Addendum B 1).
        M.action("Copy Format", act("leader.copyFormat", { id: ids[0] }), has,
                 { actionId: "flowEditor.leader.copyFormat", hint: "Ctrl+Alt+C", shownOff: true, tip: none }),
        M.action("Paste Format", act("leader.pasteFormat", { ids: csv }), LeaderActions.canPasteFormat(w, { ids: csv }),
                 { actionId: "flowEditor.leader.pasteFormat", hint: "Ctrl+Alt+V", shownOff: true,
                                              tip: LeaderActions.canPasteFormat(w, { ids: csv }) ? "" : LeaderActions.whyPasteFormat(w, { ids: csv }) })
    ])
    var ends = M.section("ends", "Leader Ends", [
        endRow("Detach Output End", "output", !!(first && first.from && first.from.box !== undefined)),
        endRow("Detach Input End", "input", !!(first && first.to && first.to.box !== undefined))
    ])
    var line = M.section("line", "Line", [
        styleRow("Outline", OUTLINES, OUTLINE_LABELS, "outline", function(v) { return String(style.outline) === v }),
        M.submenu("Arrowheads", [
            styleRow("Start", HEADS, HEAD_LABELS, "head_start", function(v) { return String(style.head_start) === v }),
            styleRow("End", HEADS, HEAD_LABELS, "head_end", function(v) { return String(style.head_end) === v }),
            M.action("Swap Heads", act("leader.swapHeads", { ids: csv }), has,
                     { actionId: "flowEditor.leader.swapHeads", shownOff: true, tip: none })
        ], [], { enabled: has, actionId: "flowEditor.leader.style" })
    ])
    return { quick: [], sections: [leader, ends, line] }
}

// Whether the leader of the chart has a free end, and which: "output", "input", "both" or "".
// (Reconnect to This Box, L14.)
function freeEnds(l) {
    if (!l)
        return ""
    var out = !!(l.from && l.from.box === undefined)
    var inn = !!(l.to && l.to.box === undefined)
    return out && inn ? "both" : (out ? "output" : (inn ? "input" : ""))
}

// The end Reconnect to This Box attaches for a box at (bx, by): the free one; with both free
// the one nearer the box's middle; "" when none is free.
function endToReconnect(l, bx, by) {
    var f = freeEnds(l)
    if (f !== "both")
        return f
    function d(p) { return Math.pow(Number(p.x) - bx, 2) + Math.pow(Number(p.y) - by, 2) }
    return d(l.from) <= d(l.to) ? "output" : "input"
}

// ---- Options › Leader Defaults (16 S2.6; FlowMenuBar.qml) ------------------------------

// The program-wide defaults a new leader's look is stamped from (the editor's `optionsJson`).
var DEFAULT_KEYS = { shape: "flow-editor-leader-shape", weight: "flow-editor-leader-weight",
                     color: "flow-editor-leader-color", outline: "flow-editor-leader-outline",
                     headStart: "flow-editor-leader-head-start", headEnd: "flow-editor-leader-head-end" }

function _choices(values, labels) {
    return values.map(function(v, i) { return { value: v, text: labels[i] } })
}
var SHAPE_CHOICES = _choices(["right-angle", "straight", "curved"], ["Right-Angle", "Straight", "Curved"])
var WEIGHT_CHOICES = _choices(WEIGHTS, WEIGHTS.map(function(x) { return (x / 10).toFixed(1) }))
var OUTLINE_CHOICES = _choices(OUTLINES, OUTLINE_LABELS)
var HEAD_CHOICES = _choices(HEADS, HEAD_LABELS)

// One default's value now (undefined when the editor does not say).
function defaultOf(w, key) {
    try {
        return (JSON.parse(String(w.editor.optionsJson || "{}")) || {})[key]
    } catch (e) {
        return undefined
    }
}
