// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import Gremlin.Style

// The two tips at the pointer over the Binding Flow Editor's chart: the
// refusal sentence while a connection is dragged over a refused target
// (16 S79) and a lit connection's step time on hover (16 S111). Both texts are
// Rust's. Fills the FlowCanvas; `view` is its view (flowCanvasView).
Item {
    id: _tips

    // The FlowCanvas and its view.
    property var canvas: null
    property var view: null

    // Assigned by hover() and leave(), never bound.
    property string _hoverTip: ""
    property point _hoverAt

    // Over the chart at view point (vx, vy) with this tip ("" for none).
    function hover(tip, vx, vy) {
        _hoverTip = tip
        _hoverAt = Qt.point(vx, vy)
    }

    function leave() {
        _hoverTip = ""
    }

    Rectangle {
        objectName: "flowRefusalTip"
        readonly property var drag: _tips.canvas.drag
        // A drawn line or a dragged end over a target that does not fit (16 S79, L5).
        visible: (drag.kind === "draw" || drag.kind === "end") && drag.refused !== ""
        // The drag's world point in the view (the canvas's worldToView).
        readonly property var at: _tips.canvas.worldToView(drag.x || 0, drag.y || 0)
        x: _tips.view.x + at.x + 14
        y: _tips.view.y + at.y + 14
        width: Math.min(_refusal.implicitWidth + 12, Math.max(80, _tips.width / 2))
        height: _refusal.implicitHeight + 8
        radius: 4
        color: Style.bgRaised
        border.color: Style.danger
        Text {
            id: _refusal
            objectName: "flowRefusalText"
            x: 6
            y: 4
            width: parent.width - 12
            text: parent.drag.refused || ""
            color: Style.dangerText
            font.pixelSize: 12
            wrapMode: Text.WordWrap
        }
    }

    // Only the pointer closes it, so nothing writes over the `visible` binding.
    ToolTip {
        objectName: "flowHoverTip"
        closePolicy: Popup.NoAutoClose
        visible: _tips._hoverTip !== ""
        text: _tips._hoverTip
        x: _tips.view.x + _tips._hoverAt.x + 12
        y: _tips.view.y + _tips._hoverAt.y + 16
    }
}
