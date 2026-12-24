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

// World <-> view. The view is a Flickable: a content place is the world place
// times the zoom, and the view shows the content from (contentX, contentY).
function toWorld(contentPlace, zoom) {
    return contentPlace / Math.max(0.01, zoom)
}

function toContent(worldPlace, zoom) {
    return worldPlace * zoom
}

// The room past the outermost item, chart units: a tenth of the extent drawn
// (07 S159: 1.2 times the map, 10% each side) and at least two boxes.
function margin(extent, unit) {
    return Math.max(extent * 0.1, unit * 2)
}

// The world's span one way, chart units: the items' extent and the margin past
// it, and at least what the view shows at `zoom`.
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

// A band (a mode's starting area) as a rectangle on the world, chart units: the
// chart's own `rect` when the band has one (each band's world rect), else the
// lane's top and height across `width`.
// WORLD-CORE's chart JSON gives each band its title and world rect: this is the
// one place that reads it.
function bandRect(lane, frame, width) {
    if (lane && lane.rect)
        return { x: lane.rect.x, y: lane.rect.y, w: lane.rect.w, h: lane.rect.h }
    return { x: 0, y: frame ? frame.top : 0, w: width, h: frame ? frame.height : 0 }
}
