// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick

// The box of a shape being drawn, over the whole editor. Split out of
// VkbRigEditor.qml (to-do 224).
Canvas {
    property var ed: null
    visible: ed.interactive && ed.dragKind === "drawnew" && !ed.isLineTool(ed.drawTool)
    // Alt draws from the centre (07 S146): the box comes from rig_draw.js.
    readonly property var box: {
        ed.drawX0; ed.drawY0; ed.drawX1; ed.drawY1; ed.altHeld; ed.drawTool
        return ed.drawNewBox()
    }
    x: box.x
    y: box.y
    width: Math.max(1, box.w)
    height: Math.max(1, box.h)
    z: 7
    antialiasing: true
    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        ed.paintDraw(ctx, { shape: ed.drawTool || "rect", fill: "hollow", color: "#14532D", border: "#22C55E", stroke: 2 }, width, height)
    }
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()
}
