// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_hit.js" as Hit

// The resize handles of a selected item (16 S-resize, G2; contract 2.8; each selected item has its
// own, LG10): eight squares on
// its edges and corners, about 7 px on screen at any zoom; an edge changes one side, a corner
// both (flow_drag.js resizeTo()). While a handle is dragged the new size is drawn as an outline
// and the handles follow it; the item itself changes once, at release (one `box.resize`, one
// Undo step, 31 a; with the selected items of its type, 60 a). Chart units, on the canvas's world
// layer.
Item {
    id: _handles
    objectName: "flowResizeHandles:" + itemId

    // The item's id (the canvas's `resizables`).
    property string itemId: ""
    // The selected item as drawn {x, y, w, h}, or null: no handles.
    property var rect: null
    // The size a handle drag gives it now {x, y, w, h}, or null while none is dragged.
    property var dragRect: null
    property real zoom: 1

    readonly property var shown: dragRect || rect
    readonly property real unit: 1 / Math.max(0.01, zoom)

    visible: !!shown

    Rectangle {
        objectName: "flowResizeOutline"
        visible: !!_handles.dragRect
        x: _handles.shown ? _handles.shown.x : 0
        y: _handles.shown ? _handles.shown.y : 0
        width: _handles.shown ? _handles.shown.w : 0
        height: _handles.shown ? _handles.shown.h : 0
        color: "transparent"
        border.color: Style.accent
        border.width: 1.5 * _handles.unit
    }

    Repeater {
        model: Hit.HANDLES
        delegate: Rectangle {
            required property string modelData
            readonly property var spot: _handles.shown ? Hit.handleSpot(_handles.shown, modelData) : ({ x: 0, y: 0 })
            objectName: "flowResizeHandle:" + modelData
            width: 7 * _handles.unit
            height: width
            x: spot.x - width / 2
            y: spot.y - height / 2
            color: Style.accent
            border.color: Style.bgWell
            border.width: _handles.unit
        }
    }
}
