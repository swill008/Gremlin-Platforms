// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// Copied from the Device Mapping Editor's world view (VkbRigFace.qml, rig_coords.js,
// RigPointerArea.qml, RigGrid.qml) by the user's choice, 2026-12-24
// (D-16-WORLD-CANVAS): not shared, so the Flow Editor can change on its own.
//
// The Binding Flow Editor's world (16 S338): every item has a place on one plane
// of chart units, and the view shows part of it at a zoom, moved by a pan: the
// world's (0, 0) is drawn at the view's pixel `pan` (FlowCanvas.qml panX, panY).
// The view is not held inside the chart; it may go past every edge until only a
// fifth of it still shows the chart (clampPan). Pure: nothing here reads the canvas.

// World <-> view, one way at a time: the one mapping every place the canvas reads
// or sends goes through (the pointer, a drop, the view's rectangle, a bring-into-view,
// the rulers, the guides, a tip): a view place (view pixels, 0 the view's top or left
// edge) is the world place times the zoom plus the pan.
function toView(worldPlace, zoom, pan) {
    return worldPlace * zoom + pan
}

function fromView(viewPlace, zoom, pan) {
    return (viewPlace - pan) / Math.max(0.01, zoom)
}

// How much of the part of the view that is seen the chart keeps overlapping, however
// far the view is panned or zoomed (the Device Mapping Editor's clampPan: a fifth).
var KEEP = 0.2

// A pan one way (view pixels), kept so the chart's items from `start` for `size` (chart
// units) at `zoom` still overlap KEEP of the part of the view seen (from `seenFrom`, view
// pixels, for `seenSize`: the part not under a side panel). Inside that it is answered as
// it is: nothing is pulled toward the middle, a corner or the chart's start.
function clampPan(pan, start, size, zoom, seenFrom, seenSize) {
    var keep = seenSize * KEEP
    var most = seenFrom + seenSize - keep - start * zoom
    var least = seenFrom + keep - (start + size) * zoom
    return Math.min(Math.max(pan, least), Math.max(least, most))
}

// View › Show Only a Mode (D-16-MODE-DIM): an item of a mode not chosen is drawn whole at
// this opacity, faint but readable (its box, words, mode tag, gates, lines and live lights
// alike; frames, the grid and the rulers never). Which items are faint is Rust's: chart_json
// marks each with `dim` (chart::build_with); nothing here works it out.
var DIM_OPACITY = 0.35

// The opacity an item with chart_json's `dim` is drawn at.
function opacityOf(dim) {
    return dim ? DIM_OPACITY : 1
}
