// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The Binding Flow Editor's labelled frames (16 S341-S345, D-16-FRAMES): their declared
// actions, which flow_actions.js list() puts in the window's one list (13 S161), and the
// drawing rules FlowFrames.qml and FlowFrame.qml read. Every rule of what a frame is and
// what a drag of it carries is Rust's (flow_editor_window/frames.rs); the chart JSON's
// `frames` give each frame's `id`, `label`, `rect {x, y, w, h}` (a world rectangle) and
// `inside` (the items a drag carries now). A frame is layout: its actions work while the
// profile is running, as a move does (16 S93, S343).
//
//   actions(w, answer): w is the window (its `editor`, the FlowEditor), answer is
//   flow_actions.js answer() (an invokable's text as a run's result).

// The frames of a chart (an empty list when it has none).
function framesOf(chart) {
    return chart && chart.frames ? chart.frames : []
}

// The selected frames' ids, from the editor's selectionJson ({boxes, connections, frames}).
function selectedOf(json) {
    try {
        var s = json ? JSON.parse(json) : {}
        return s.frames || []
    } catch (e) {
        return []
    }
}

// The rectangle between a drag's two corners, in any order (a drag up or left).
function dragRect(x0, y0, x1, y1) {
    return { x: Math.min(x0, x1), y: Math.min(y0, y1), w: Math.abs(x1 - x0), h: Math.abs(y1 - y0) }
}

// The eight handles of a selected frame (16 S342), clockwise from the top left: each its
// name and where it sits on the rectangle (0, 0.5 or 1 of the width and height).
var HANDLES = [
    { name: "topLeft", fx: 0, fy: 0 }, { name: "top", fx: 0.5, fy: 0 },
    { name: "topRight", fx: 1, fy: 0 }, { name: "right", fx: 1, fy: 0.5 },
    { name: "bottomRight", fx: 1, fy: 1 }, { name: "bottom", fx: 0.5, fy: 1 },
    { name: "bottomLeft", fx: 0, fy: 1 }, { name: "left", fx: 0, fy: 0.5 }
]

// The rectangle `r` with handle `name` dragged by (dx, dy): the edges the handle holds move,
// the others stay; never smaller than `min` ({w, h}, a box: the size Rust keeps).
function resized(r, name, dx, dy, min) {
    var h = null
    for (var i = 0; i < HANDLES.length; i++)
        if (HANDLES[i].name === name)
            h = HANDLES[i]
    if (!h)
        return r
    var left = r.x, top = r.y, right = r.x + r.w, bottom = r.y + r.h
    if (h.fx === 0)
        left = Math.min(left + dx, right - min.w)
    if (h.fx === 1)
        right = Math.max(right + dx, left + min.w)
    if (h.fy === 0)
        top = Math.min(top + dy, bottom - min.h)
    if (h.fy === 1)
        bottom = Math.max(bottom + dy, top + min.h)
    return { x: left, y: top, w: right - left, h: bottom - top }
}

// A frame drag (FlowFrames.qml's `drag`): {kind: "move", id, alone, dx, dy} or
// {kind: "resize", id, handle, dx, dy}. Where frame `f` of `frames` is drawn during it: the
// dragged frame moved or resized, a frame it carries (in its `inside`, 16 S342) moved with it.
function shownRect(drag, frames, f, min) {
    var r = f.rect
    if (!drag)
        return r
    if (drag.id !== f.id) {
        var p = movedPlace(drag, frames, f.id, r.x, r.y)
        return p ? { x: p.x, y: p.y, w: r.w, h: r.h } : r
    }
    if (drag.kind === "move")
        return { x: r.x + drag.dx, y: r.y + drag.dy, w: r.w, h: r.h }
    if (drag.kind === "resize")
        return resized(r, drag.handle, drag.dx, drag.dy, min)
    return r
}

// Where item `id` drawn at (x, y) is drawn during a frame's drag: moved with the frame when the
// drag carries it (not `alone`, the item in the frame's `inside`), else null (not carried).
function movedPlace(drag, frames, id, x, y) {
    if (!drag || drag.kind !== "move" || drag.alone || (!drag.dx && !drag.dy))
        return null
    for (var i = 0; i < frames.length; i++) {
        var f = frames[i]
        if (f.id === drag.id)
            return (f.inside || []).indexOf(id) >= 0 ? { x: x + drag.dx, y: y + drag.dy } : null
    }
    return null
}

// The declared actions of the frames (13 S161; 16 S345): one spec each, in the window's list.
function actions(w, answer) {
    function arg(name, type, required, about) {
        return { name: name, type: type, required: required, about: about }
    }
    function n(v) { return Math.round(Number(v)) }
    var frameArg = arg("frame", "string", true, "The frame's id, as the chart's frames give it.")
    var x = arg("x", "number", true, "Its left, a point on the chart's world plane.")
    var y = arg("y", "number", true, "Its top.")
    var width = arg("width", "number", true, "Its width (a box's at least).")
    var height = arg("height", "number", true, "Its height (a box's at least).")
    return [
        { id: "flowEditor.frame.add", text: "Insert Frame",
          run: function(args) {
              var label = args.label === undefined || args.label === null ? "" : String(args.label)
              return answer(w.editor.addFrame(n(args.x), n(args.y), n(args.width), n(args.height), label))
          },
          args: [ x, y, width, height,
                  arg("label", "string", false, "Its label; left out, \"Frame\" (or \"Frame 2\"… when taken).") ] },
        { id: "flowEditor.frame.select", text: "Select a Frame",
          run: function(args) { return answer(w.editor.selectFrame(String(args.frame), !!args.add)) },
          args: [ frameArg, arg("add", "bool", false, "Add it to the selected frames, or take it out.") ] },
        { id: "flowEditor.frame.move", text: "Move a Frame",
          run: function(args) {
              return answer(w.editor.moveFrame(String(args.frame), n(args.x), n(args.y), !!args.alone))
          },
          args: [ frameArg, x, y,
                  arg("alone", "bool", false, "Move the frame alone (Ctrl+drag); left out, what is fully inside it goes with it.") ] },
        { id: "flowEditor.frame.resize", text: "Resize a Frame",
          run: function(args) {
              return answer(w.editor.resizeFrame(String(args.frame), n(args.x), n(args.y), n(args.width), n(args.height)))
          },
          args: [ frameArg, x, y, width, height ] },
        { id: "flowEditor.frame.rename", text: "Rename a Frame",
          run: function(args) { return answer(w.editor.renameFrame(String(args.frame), String(args.label))) },
          args: [ frameArg, arg("label", "string", true, "The frame's new label.") ] },
        { id: "flowEditor.frame.delete", text: "Delete a Frame",
          run: function(args) { return answer(w.editor.deleteFrame(String(args.frame))) },
          args: [ frameArg ] }
    ]
}
