// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_snap.js" as Snap

// Copied from the Device Mapping Editor's RigGrid.qml by the user's choice, 2026-12-24
// (D-16-NO-BANDS): not shared, so the Flow Editor can change on its own.
//
// The snap grid behind the Binding Flow Editor's items (View › Grid › Show Grid, 16 S59): minor
// lines every Size chart units, every 4th a major one, drawn first inside the canvas's scaled
// world (behind the items) over the view's window only (`viewRect`, 16 S103), with no border
// (the chart has no map box). It draws in view pixels (its own scale undoes the world's), so a
// line stays one pixel at every zoom; at most ~80 lines cross the view (the step doubles). Visual
// only: it takes no input.
Canvas {
    id: _grid
    objectName: "flowGrid"
    // The FlowCanvas: gridOn, gridSize, zoom, viewRect.
    property var canvas: null
    readonly property var win: canvas ? canvas.viewRect : ({ x: 0, y: 0, w: 0, h: 0 })
    readonly property real zoom: canvas ? canvas.zoom : 1
    // The step drawn (chart units).
    readonly property int step: Snap.gridStep(canvas ? canvas.gridSize : Snap.DEFAULT_SIZE,
                                              Math.max(win.w, win.h), 80)
    x: win.x
    y: win.y
    width: Math.max(1, Math.ceil(win.w * zoom))
    height: Math.max(1, Math.ceil(win.h * zoom))
    scale: 1 / Math.max(0.01, zoom)
    transformOrigin: Item.TopLeft
    visible: !!canvas && canvas.gridOn
    onWinChanged: if (visible) requestPaint()
    onStepChanged: if (visible) requestPaint()
    onVisibleChanged: if (visible) requestPaint()
    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        var s = step
        var major = s * 4
        // On whole steps from the world's origin, so the lines carry on as the view moves.
        var x0 = Math.floor(win.x / s) * s
        var y0 = Math.floor(win.y / s) * s
        var x1 = win.x + win.w
        var y1 = win.y + win.h
        ctx.lineWidth = 1
        for (var pass = 0; pass < 2; pass++) {
            var wantMajor = pass === 1
            ctx.strokeStyle = String(Qt.alpha(Style.onColor, wantMajor ? 0x28 / 255 : 0x14 / 255))
            ctx.beginPath()
            var w
            for (w = x0; w <= x1; w += s) {
                if ((Math.round(w) % major === 0) !== wantMajor)
                    continue
                var px = Math.round((w - win.x) * zoom) + 0.5
                ctx.moveTo(px, 0)
                ctx.lineTo(px, height)
            }
            for (w = y0; w <= y1; w += s) {
                if ((Math.round(w) % major === 0) !== wantMajor)
                    continue
                var py = Math.round((w - win.y) * zoom) + 0.5
                ctx.moveTo(0, py)
                ctx.lineTo(width, py)
            }
            ctx.stroke()
        }
    }
}
