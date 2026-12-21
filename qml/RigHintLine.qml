// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style

// The hint line at the bottom left of the device map: a find or pack
// message, or what the tool in use asks of the next click or drag.
// Split out of VkbRigEditor.qml (to-do 224).
Text {
    property var ed: null
    anchors.left: parent.left
    anchors.bottom: parent.bottom
    anchors.margins: Style.dp(6)
    z: 9
    visible: ed.showChrome && text.length
    color: "#A1A1AA"
    font.pixelSize: Style.dp(10)
    text: {
        if (ed.findMsg.length)
            return ed.findMsg
        if (ed.packWarn.length)
            return ed.packWarn
        if (ed.dragKind === "tablecell")
            return "You're dragging a free cell. The handles still resize the table."
        if (ed.textPaintOn)
            return "Format painter: click a text box. Press Esc to cancel."
        if (ed.drawTool === "text")
            return "Drag a box to draw text. Double-click to edit it. Press Esc to cancel."
        if (ed.drawTool === "table")
            return "Drag a box to draw a table. It starts as 1×2. Press Esc to cancel."
        if (ed.drawTool === "path")
            return "Click each point to draw a path. Click the first point to close it. To finish, double-click, press Enter or right-click. Hold Shift for angle steps, or press Esc to cancel."
        if (ed.drawTool === "pen")
            return "Draw with the button held down. Press Esc to stop."
        if (ed.drawTool === "callout")
            return "Drag a box, then drag the pointer's tip. Press Esc to cancel."
        if (ed.drawTool.length)
            return "Drag on an empty spot to draw " + ed.drawTool + ". Press Esc to cancel."
        if (ed.groupEditId.length) {
            var n = ed.nodeAt(ed.groupEditId)
            var mem = ed.targetMember()
            var who = mem ? (ed.roleWord(ed.fiveWayRole(mem)) || "cell") : "group"
            return "Editing group " + ed.groupEditId + " · " + who + ". Drag a cell to nudge it, and press Esc when you're done."
        }
        return ""
    }
}
