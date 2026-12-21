// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick

// Preview of a line or arrow being drawn, over the whole editor so a flat
// line is not clipped to its own box. Split out of VkbRigEditor.qml
// (to-do 224).
Canvas {
    id: _linePreview
    property var ed: null
    anchors.fill: parent
    visible: ed.interactive && ed.dragKind === "drawnew" && ed.isLineTool(ed.drawTool)
    z: 7
    antialiasing: true
    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        if (!visible)
            return
        var w = Math.max(1, width)
        var h = Math.max(1, height)
        ed.paintDraw(ctx, {
            shape: "line",
            border: ed._drawStyle().border,
            stroke: 2,
            headEnd: ed.drawTool === "arrowline" ? "solid" : "none",
            ends: [ed.drawX0 / w, ed.drawY0 / h, ed.drawX1 / w, ed.drawY1 / h]
        }, w, h)
    }
    Connections {
        target: ed
        function onDrawX1Changed() { _linePreview.requestPaint() }
        function onDrawY1Changed() { _linePreview.requestPaint() }
    }
}
