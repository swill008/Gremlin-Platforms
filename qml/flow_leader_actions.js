// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// The Binding Flow Editor's leader actions (16 S61, S78, S81; to-dos 272 and 271): every
// `flowEditor.leader.*`, `select.leader` and `option.leader*` id, written once, which
// flow_actions.js list() puts in the window's one list (13 S161). A leader is the drawn
// line; one with a free end is loose (layout only). Every rule of what a call does is
// Rust's (flow_editor_window/leaders.rs): each run only calls the editor's invokable by the
// contract's name and answers with what it gives (R3: "" is done, a sentence is a refusal).
// `ids` (left out: the selected leaders) is text: ids joined by commas ("c1,c2"), as the
// run's argument types take no list. Calls that add or remove a connection are greyed while
// the profile runs (16 S92); looks, spines and loose-only changes work then (16 S93).
//
//   actions(w, arg, edit, answer, withBox): w is the window (its `editor`, `canvas`); arg,
//   edit, answer and withBox are flow_actions.js's helpers.

var RUNNING = "The profile is running."
var NO_LEADER = "Select a leader first."
var NO_FORMAT = "Copy a leader's format first."

// The editor's selection: {boxes, leaders, spine: {leader, index} | null, frames}.
function selection(w) {
    try {
        return JSON.parse(String(w.editor.selectionJson || "{}")) || {}
    } catch (e) {
        return {}
    }
}

function selectedLeaders(w) {
    return selection(w).leaders || []
}

// The leaders a run works on: `ids` as text (commas, or a JSON list), else the selected ones.
function idsOf(w, args) {
    var t = args && args.ids !== undefined && args.ids !== null ? String(args.ids).trim() : ""
    if (!t.length)
        return selectedLeaders(w)
    if (t.charAt(0) === "[") {
        try {
            return JSON.parse(t).map(String)
        } catch (e) {
            return []
        }
    }
    return t.split(",").map(function(s) { return s.trim() }).filter(function(s) { return s.length > 0 })
}

// The chart's leader of that id ({id, loose, ...}, chart_json `leaders`), or null.
function leaderOf(w, id) {
    var list = w.canvas && w.canvas.chart ? w.canvas.chart.leaders || [] : []
    for (var i = 0; i < list.length; i++)
        if (String(list[i].id) === String(id))
            return list[i]
    return null
}

// Whether a leader of these ids is attached at both ends (a connection): adding or removing it
// is wiring, not layout.
function anyAttached(w, ids) {
    for (var i = 0; i < ids.length; i++) {
        var l = leaderOf(w, ids[i])
        if (l && !l.loose)
            return true
    }
    return false
}

// Whether a run on these args has a leader to work on.
function hasTarget(w, args) {
    return idsOf(w, args).length > 0
}

// Delete Leader works on the selected leaders; while the profile runs only loose ones.
function canDeleteLeaders(w, args) {
    var ids = idsOf(w, args)
    return ids.length > 0 && (!w.editor.running || !anyAttached(w, ids))
}
function whyDeleteLeaders(w, args) {
    return idsOf(w, args).length === 0 ? NO_LEADER : RUNNING
}

// Ctrl+Alt+C and Ctrl+Alt+V with no leader selected work on the selected boxes' size (LG17 79 a:
// a box's Copy Format and Paste Format, flow_clipboard_actions.js): the selected boxes, else none.
function boxesForFormat(w, args) {
    if ((args && (args.id !== undefined || args.ids !== undefined)) || selectedLeaders(w).length > 0)
        return []
    return selection(w).boxes || []
}
function boxFormatHeld(w) {
    try {
        return !!(JSON.parse(String(w.editor.clipboardJson || "{}")) || {}).format
    } catch (e) {
        return false
    }
}

// Paste Format: a leader is selected and a format is held (or boxes and a box's format).
function canPasteFormat(w, args) {
    if (boxesForFormat(w, args).length > 0)
        return boxFormatHeld(w)
    return hasTarget(w, args) && !!w.editor.leaderFormatHeld
}
function whyPasteFormat(w, args) {
    return hasTarget(w, args) ? NO_FORMAT : NO_LEADER
}

// The six default keys (16 S2.6): Options › Leader Defaults.
var DEFAULT_KEYS = ["flow-editor-leader-shape", "flow-editor-leader-weight", "flow-editor-leader-color",
                    "flow-editor-leader-outline", "flow-editor-leader-head-start", "flow-editor-leader-head-end"]

function actions(w, arg, edit, answer, withBox) {
    function a(id, text, run, o) {
        var s = { id: "flowEditor." + id, text: text, run: run }
        for (var k in (o || {}))
            s[k] = o[k]
        return s
    }
    function n(v) { return Math.round(Number(v)) }
    function opt(v) { return v === undefined || v === null ? "" : String(v) }
    // A place left out is NaN: reconnectLeaderEnd takes NaN as "no place" (a menu row, which
    // leaves a refused end where it was); a world place may be negative.
    function place(v) { return v === undefined || v === null ? NaN : n(v) }
    function needsTarget() {
        return { enabled: function(args) { return hasTarget(w, args) }, reason: function() { return NO_LEADER } }
    }
    var idArg = arg("id", "string", true, "The leader's id as chart_json's leaders give it.")
    var idsArg = arg("ids", "string", false, "Leader ids joined by commas (\"c1,c2\"); left out, the selected leaders.")
    var endArg = arg("end", "choice", true, "Which end: the output end or the input end.", ["output", "input"])
    var xArg = arg("x", "number", true, "Where, a world point (chart units).")
    var yArg = arg("y", "number", true, "Where, a world point (chart units).")
    var shapes = ["right-angle", "straight", "curved"]
    // A box argument left out is left out of the call; one named is asked of boxNamed first.
    function boxed(name, f) {
        return name === undefined || name === null ? f("") : withBox(w, name, f)
    }
    // The editor splits the commas itself (Addendum A 1).
    function ids(args) { return idsOf(w, args).join(",") }

    return [
        a("leader.draw", "Draw a Leader",
          function(args) {
              return boxed(args.from_box, function(from) {
                  return boxed(args.to_box, function(to) {
                      var o = {}
                      if (from.length) o.from_box = from
                      if (args.from_point !== undefined) o.from_point = String(args.from_point)
                      if (to.length) o.to_box = to
                      var keys = ["from_x", "from_y", "to_x", "to_y"]
                      for (var i = 0; i < keys.length; i++)
                          if (args[keys[i]] !== undefined && args[keys[i]] !== null)
                              o[keys[i]] = n(args[keys[i]])
                      return answer(w.editor.drawLeader(JSON.stringify(o)))
                  })
              })
          },
          edit({ args: [ arg("from_box", "string", false, "The box or binding start the leader leaves; left out, its output end is free."),
                         arg("from_point", "string", false, "Its out point; left out only when it has one."),
                         arg("to_box", "string", false, "The box it goes to; left out, its input end is free."),
                         arg("from_x", "number", false, "A free output end's place."),
                         arg("from_y", "number", false, "Its y."),
                         arg("to_x", "number", false, "A free input end's place."),
                         arg("to_y", "number", false, "Its y.") ] })),
        a("leader.detach", "Detach a Leader End",
          function(args) { return answer(w.editor.detachLeaderEnd(String(args.id), String(args.end))) },
          edit({ args: [ idArg, endArg ] })),
        a("leader.reconnect", "Reconnect a Leader End",
          function(args) {
              return withBox(w, args.box, function(box) {
                  return answer(w.editor.reconnectLeaderEnd(String(args.id), String(args.end), box, opt(args.point),
                                                            place(args.x), place(args.y)))
              })
          },
          edit({ args: [ idArg, endArg,
                         arg("box", "string", true, "The box to attach the end to."),
                         arg("point", "string", false, "Its out point (an output end); left out, the first that fits."),
                         arg("x", "number", false, "With y: where the end is left free when the box refuses it."),
                         arg("y", "number", false, "Its y.") ] })),
        a("leader.moveEnd", "Move a Leader End",
          function(args) { return answer(w.editor.moveLeaderEnd(String(args.id), String(args.end), n(args.x), n(args.y))) },
          { args: [ idArg, endArg, xArg, yArg ] }),
        a("leader.spine.add", "Add a Spine",
          function(args) {
              return answer(w.editor.addSpine(String(args.id), n(args.segment), String(args.shape), n(args.x), n(args.y)))
          },
          { args: [ idArg, arg("segment", "int", true, "The segment to split, from 0 (the one leaving the output end)."),
                    arg("shape", "choice", true, "Both halves' shape.", ["straight", "curved"]), xArg, yArg ] }),
        a("leader.spine.move", "Move a Spine",
          function(args) { return answer(w.editor.moveSpine(String(args.id), n(args.index), n(args.x), n(args.y))) },
          { args: [ idArg, arg("index", "int", true, "Which spine, from 0."), xArg, yArg ] }),
        a("leader.spine.delete", "Delete Spine",
          function(args) { return answer(w.editor.deleteSpine(String(args.id), n(args.index))) },
          { args: [ idArg, arg("index", "int", true, "Which spine, from 0.") ] }),
        a("leader.spine.clear", "Clear All Spines",
          function(args) { return answer(w.editor.clearSpines(ids(args))) },
          { args: [ idsArg ], enabled: needsTarget().enabled, reason: needsTarget().reason }),
        a("leader.segment", "Segment Shape",
          function(args) { return answer(w.editor.setLeaderShape(String(args.id), n(args.segment), String(args.shape))) },
          { args: [ idArg, arg("segment", "int", true, "Which segment, from 0; -1 for all."),
                    arg("shape", "choice", true, "Its shape.", shapes) ] }),
        a("leader.style", "Leader Style",
          function(args) {
              var o = {}
              var keys = ["weight", "color", "outline", "head_start", "head_end"]
              for (var i = 0; i < keys.length; i++)
                  if (args[keys[i]] !== undefined && args[keys[i]] !== null)
                      o[keys[i]] = keys[i] === "weight" ? n(args[keys[i]]) : String(args[keys[i]])
              return answer(w.editor.setLeaderStyle(ids(args), JSON.stringify(o)))
          },
          { args: [ idsArg,
                    arg("weight", "int", false, "Tenths: 8, 11, 15, 20, 25, 30 or 40."),
                    arg("color", "string", false, "\"#rrggbb\", or \"\" for the theme's line colour."),
                    arg("outline", "choice", false, "The line's outline.", ["solid", "dashed", "dotted"]),
                    arg("head_start", "choice", false, "The arrowhead at the output end.", ["none", "solid", "hollow"]),
                    arg("head_end", "choice", false, "The arrowhead at the input end.", ["none", "solid", "hollow"]) ],
            enabled: needsTarget().enabled, reason: needsTarget().reason }),
        a("leader.swapHeads", "Swap Heads",
          function(args) { return answer(w.editor.swapLeaderHeads(ids(args))) },
          { args: [ idsArg ], enabled: needsTarget().enabled, reason: needsTarget().reason }),
        a("leader.delete", "Delete Leader",
          function(args) { return answer(w.editor.deleteLeaders(ids(args))) },
          { args: [ idsArg ],
            enabled: function(args) { return canDeleteLeaders(w, args) },
            reason: function(args) { return whyDeleteLeaders(w, args) } }),
        a("select.leader", "Select a Leader",
          function(args) {
              return answer(w.editor.selectLeader(String(args.id), args.spine === undefined || args.spine === null ? -1 : n(args.spine)))
          },
          { args: [ idArg, arg("spine", "int", false, "A spine of it, from 0; left out, the leader.") ] }),
        a("leader.copyFormat", "Copy Format",
          function(args) {
              var boxes = boxesForFormat(w, args)
              if (boxes.length > 0)
                  return answer(w.editor.copyBoxFormat(boxes[0]))
              var id = args.id !== undefined && args.id !== null ? String(args.id) : (selectedLeaders(w)[0] || "")
              return answer(w.editor.copyLeaderFormat(id))
          },
          { shortcut: "Ctrl+Alt+C", args: [ arg("id", "string", false, "The leader; left out, the selected one (none selected: the first selected box's size).") ],
            enabled: function(args) { return (args && args.id !== undefined) || selectedLeaders(w).length > 0 || boxesForFormat(w, args).length > 0 },
            reason: function() { return NO_LEADER } }),
        a("leader.pasteFormat", "Paste Format",
          function(args) {
              var boxes = boxesForFormat(w, args)
              if (boxes.length > 0)
                  return answer(w.editor.pasteBoxFormat(boxes.join(",")))
              return answer(w.editor.pasteLeaderFormat(ids(args)))
          },
          { shortcut: "Ctrl+Alt+V", args: [ idsArg ],
            enabled: function(args) { return canPasteFormat(w, args) },
            reason: function(args) { return whyPasteFormat(w, args) } }),
        a("option.leaderDefault", "Set a Leader Default",
          function(args) { return answer(w.editor.setOption(String(args.key), JSON.stringify(args.value))) },
          { args: [ arg("key", "choice", true, "The setting.", DEFAULT_KEYS),
                    arg("value", "value", true, "Its value (the key's own kind).") ] }),
        a("option.resetLeaderDefaults", "Reset Leader Defaults",
          function() { return answer(w.editor.resetLeaderDefaults()) })
    ]
}
