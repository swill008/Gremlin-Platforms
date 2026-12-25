// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The Binding Flow Editor's zoom (16 S101, S102): percents kept in chart_json's
// `layout.zoom` range (10-400) and the chip rule (`layout.chip_below`), with the
// Device Mapping Editor's steps (Zoom In x1.25, Zoom Out x0.8, as
// DeviceMapActionList.qml). Pure; copied from DeviceMapViewState.qml's clamp
// and fit, not imported.

function clamp(percent, layout) {
    var z = layout.zoom
    return Math.round(Math.max(z.min, Math.min(z.max, percent)))
}

// The next step in or out (sign > 0: in), at least one percent.
function step(percent, sign, layout) {
    var next = sign > 0 ? Math.max(percent + 1, percent * 1.25) : Math.min(percent - 1, percent * 0.8)
    return clamp(next, layout)
}

// Below `chip_below` a box is drawn as a chip with its title only (16 S102).
function isChip(percent, layout) {
    return percent / 100 < layout.chip_below
}

// The percent that shows a w x h chart in a viewW x viewH view.
function fit(w, h, viewW, viewH, layout) {
    if (!(w > 0) || !(h > 0) || !(viewW > 0) || !(viewH > 0))
        return clamp(100, layout)
    return clamp(Math.floor(Math.min(viewW / w, viewH / h) * 100), layout)
}

// The pan {x, y} (view pixels: where the world's (0, 0) is drawn, FlowCanvas.qml panX,
// panY) that keeps the world point under the view point (px, py) where it is when the
// scale goes from oldScale to newScale (the wheel, the Device Mapping Editor's zoomAt).
// Nothing is clamped here: the point stays put past the chart's edges too.
function around(oldScale, newScale, panX, panY, px, py) {
    var wx = (px - panX) / oldScale
    var wy = (py - panY) / oldScale
    return { x: px - wx * newScale, y: py - wy * newScale }
}

// The pan that puts the middle of `rect` (chart units) in the middle of a view
// viewW x viewH.
function centreOn(rect, scale, viewW, viewH) {
    return {
        x: viewW / 2 - (rect.x + rect.w / 2) * scale,
        y: viewH / 2 - (rect.y + rect.h / 2) * scale
    }
}

// The rectangle round every {x, y, w, h} given, or null.
function bounds(rects) {
    if (!rects.length)
        return null
    var x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity
    for (var i = 0; i < rects.length; i++) {
        var r = rects[i]
        x0 = Math.min(x0, r.x); y0 = Math.min(y0, r.y)
        x1 = Math.max(x1, r.x + r.w); y1 = Math.max(y1, r.y + r.h)
    }
    return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}
