// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// Copied from the Device Mapping Editor's world view (rig_coords.js,
// RigPointerArea.qml, RigGrid.qml) by the user's choice, 2026-12-24
// (D-16-WORLD-CANVAS): not shared, so the Flow Editor can change on its own.
//
// The Binding Flow Editor's world (16 S338): every item has a place on one plane
// of chart units, the view shows part of it at a zoom, and the canvas reaches
// past the outermost item by a margin so an item can be dragged into empty
// space (07 S159's 1.2x idea, as a margin). Pure: nothing here reads the canvas.

// Where the content starts on the world (16 S104: the canvas grows to wherever
// its items are): the bounds' top left, {x, y} in chart units. chart_json's
// `bounds` hold the origin and every item, so an item moved or dropped left of
// or above the origin grows the content left or up, with no clamp; a chart
// whose bounds miss the origin still starts at it.
function origin(bounds) {
    var b = bounds || { x: 0, y: 0 }
    return { x: Math.min(0, b.x || 0), y: Math.min(0, b.y || 0) }
}

// World <-> view, one way at a time: the one mapping every place the canvas
// reads or sends goes through (the pointer, a drop, the view's rectangle, a
// bring-into-view, the rulers). The view is a Flickable showing the content
// from (contentX, contentY); a content place is the world place less the
// content's start (`from`, origin()'s x or y) times the zoom.
function toWorld(contentPlace, from, zoom) {
    return contentPlace / Math.max(0.01, zoom) + from
}

function toContent(worldPlace, from, zoom) {
    return (worldPlace - from) * zoom
}

// The same in the view's own pixels (0 its top left edge), the view scrolled to `scroll` (its
// contentX or contentY): what is drawn over the view and the rulers (FlowGuides.qml).
function toView(worldPlace, from, zoom, scroll) {
    return toContent(worldPlace, from, zoom) - scroll
}

function fromView(viewPlace, from, zoom, scroll) {
    return toWorld(viewPlace + scroll, from, zoom)
}

// The room past the outermost item, chart units: a tenth of the extent drawn
// (07 S159: 1.2 times the map, 10% each side) and at least two boxes.
function margin(extent, unit) {
    return Math.max(extent * 0.1, unit * 2)
}

// The world's span one way, chart units: the items' extent (from the content's
// start, origin()) and the margin past it, and at least what the view shows at
// `zoom`.
function span(extent, unit, viewSize, zoom) {
    return Math.max(extent + margin(extent, unit), viewSize / Math.max(0.01, zoom))
}

// A content place kept inside the content (view pixels): from 0 to what the
// content holds past the view.
function clampPlace(place, contentSize, viewSize) {
    return Math.max(0, Math.min(Math.max(0, contentSize - viewSize), place))
}

// A pan: the content place when a drag that took hold at `grab` (the content
// place) with the pointer at `start` is now at `now` (all view pixels, one way).
function panned(grab, start, now, contentSize, viewSize) {
    return clampPlace(grab - (now - start), contentSize, viewSize)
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
