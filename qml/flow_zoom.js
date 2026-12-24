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

// The content place that keeps the chart point under the view point (px, py)
// where it is when the scale goes from oldScale to newScale (the wheel).
function around(oldScale, newScale, contentX, contentY, px, py) {
    var wx = (contentX + px) / oldScale
    var wy = (contentY + py) / oldScale
    return { x: Math.max(0, wx * newScale - px), y: Math.max(0, wy * newScale - py) }
}

// The content place that puts the middle of `rect` (chart units) in the middle
// of the view.
function centreOn(rect, scale, viewW, viewH) {
    return {
        x: Math.max(0, (rect.x + rect.w / 2) * scale - viewW / 2),
        y: Math.max(0, (rect.y + rect.h / 2) * scale - viewH / 2)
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
