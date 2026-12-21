// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style

// Several items selected: a dashed box round them, one rotate handle
// above it to turn them together, and eight handles to resize them
// together (07 S153). Split out of VkbRigEditor.qml (to-do 224).
Item {
    id: _turnFrame
    property var ed: null
    z: 8
    visible: { ed.anyTick; return ed.showChrome && ed.canTurnTogether() && ed.dragKind !== "band" }
    readonly property var box: { ed.anyTick; return ed.selectionBounds() }
    x: box.x
    y: box.y
    width: box.w
    height: box.h
    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.color: ed.handleFill
        border.width: 1
        opacity: 0.5
    }
    Rectangle {
        x: parent.width / 2 - 0.5
        y: -ed.rotateHandleOffset + 4
        width: 1
        height: ed.rotateHandleOffset - 4
        color: ed.handleFill
    }
    Rectangle {
        x: parent.width / 2 - 6
        y: -ed.rotateHandleOffset - 6
        width: 12
        height: 12
        radius: 6
        color: ed.handleFill
        border.color: ed.handleInk
        border.width: 2
    }
    Repeater {
        model: { ed.anyTick; return ed.canGroupResize() ? ed.groupResizeHandles(_turnFrame.box) : [] }
        Rectangle {
            required property var modelData
            // Centred on the box's edge or corner (07 S155).
            x: modelData.x - _turnFrame.box.x - width / 2
            y: modelData.y - _turnFrame.box.y - height / 2
            width: ed.groupHandleSize
            height: ed.groupHandleSize
            radius: Style.dp(1)
            color: ed.handleFill
            border.color: ed.handleInk
        }
    }
}
