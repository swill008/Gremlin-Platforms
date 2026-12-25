// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_text.js" as Sizes

// One line on the Binding Flow Editor's chart (16 S68, S79, S81, S110): a
// leader's line with its marks (FlowLeader.qml gives its look: `colour`,
// `weight`, `outline`), a row piece into the gates drawn once, and the Action
// Library's How it flows connections (LibraryFlowChart.qml), which keep the
// light line, green when lit and blue when selected. A Wait box's loop
// back is dashed and carries a loop mark and the note "loops through the Wait
// box" (16 S79; contract 3.14); the order number shows on a point with two or
// more connections (16 S81); a lit axis connection shows its value as a framed
// chip at the box it goes into (16 S110).
Item {
    id: _line
    objectName: "flowConnection:" + connectionId

    property string connectionId: ""
    // chart_json's `layout`: its `text` is Options › Text Size's sizes (G10, flow_text.js).
    property var layout: null
    // [{x, y}] in the parent's units.
    property var pts: []
    property bool loopBack: false
    property bool selected: false
    property bool lit: false
    // A leader's look (contract 2.4): its colour as drawn now (transparent: the
    // light line's state colours), weight in tenths (0: the light line's) and
    // outline "solid" | "dashed" | "dotted" ("": solid, a loop dashed).
    property color colour: "transparent"
    property int weight: 0
    property string outline: ""
    // The order number when its point has two or more connections, else "".
    property string number: ""
    property string value: ""
    // The name drawn beside the out point ("short"), or "": the number sits past
    // it (16 S68, S81).
    property string pointLabel: ""
    // Some of the line is in the window it is clipped to (flow_cull.js meets()):
    // a line wholly outside is not shown.
    property bool shown: true
    // Below 60% zoom only titles are drawn (16 S102): no loop note.
    property bool chip: false

    readonly property color ink: colour.a > 0 ? colour
                               : selected ? Style.accent
                               : lit ? Style.okBright
                               : Style.fgSoft
    readonly property bool _dashed: outline === "dashed" || outline === "dotted" || (outline !== "solid" && loopBack)
    readonly property var _mid: pts.length >= 2 ? _middle(pts) : { x: 0, y: 0 }
    // The in point: the line's last point, the middle of the target's left edge.
    readonly property var _in: pts.length >= 2 ? pts[pts.length - 1] : { x: 0, y: 0 }

    function _middle(list) {
        if (loopBack && list.length >= 4)
            return { x: (list[2].x + list[3].x) / 2, y: list[2].y }
        var a = list[Math.floor((list.length - 1) / 2)]
        var b = list[Math.floor(list.length / 2)]
        return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }
    }

    Shape {
        objectName: "flowConnectionShape"
        visible: _line.shown
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            // A leader's weight in tenths (8-40); the light line LINE_W, 3/4 of it unlit.
            strokeWidth: _line.weight > 0 ? _line.weight / 10
                         : _line.selected || _line.lit ? Cull.LINE_W : Cull.LINE_W * 0.75
            strokeColor: _line.ink
            fillColor: "transparent"
            strokeStyle: _line._dashed ? ShapePath.DashLine : ShapePath.SolidLine
            dashPattern: _line.outline === "dotted" ? [0.5, 2] : [5, 3]
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathPolyline {
                path: _line.pts.map(function(p) { return Qt.point(p.x, p.y) })
            }
        }
    }

    // The loop mark (16 S79), hanging under the line in the caption band
    // flow_cull.js keeps for it (CAPTION_DY, CAPTION_H), whatever the font: the
    // mark and the note shrink to fit it.
    Text {
        renderType: Text.QtRendering
        id: _mark
        objectName: "flowLoopMark"
        visible: _line.loopBack
        x: _line._mid.x - width / 2
        y: _line._mid.y + Cull.CAPTION_DY
        height: Cull.CAPTION_H
        horizontalAlignment: Text.AlignHCenter
        text: "↺"
        font.family: Style.symbolFont
        font.pixelSize: 12
        fontSizeMode: Text.VerticalFit
        minimumPixelSize: 6
        verticalAlignment: Text.AlignVCenter
        color: _line.ink
    }

    // The loop's note beside its mark (16 S79; contract 3.14).
    Text {
        renderType: Text.QtRendering
        objectName: "flowLoopNote"
        visible: _line.loopBack && !_line.chip
        x: _mark.x + (_mark.width + _mark.contentWidth) / 2 + 4
        y: _mark.y
        height: Cull.CAPTION_H
        text: qsTr("loops through the Wait box")
        color: _line.lit ? Style.okText : Style.fgMuted
        font.pixelSize: Sizes.size(_line.layout, "note")
        fontSizeMode: Text.VerticalFit
        minimumPixelSize: 6
        verticalAlignment: Text.AlignVCenter
    }

    // The point's name is drawn from 8 units right of the point (FlowBox.qml,
    // at the Point Labels size); the number starts past its end.
    TextMetrics {
        id: _labelSize
        text: _line.pointLabel
        font.pixelSize: Sizes.size(_line.layout, "label")
    }

    // The order number beside the out point (16 S81), past the point's name.
    Rectangle {
        objectName: "flowConnectionNumber"
        readonly property real clear: _line.pointLabel !== "" ? 8 + _labelSize.advanceWidth + 4 : 6
        visible: _line.number !== "" && _line.pts.length > 0
        x: _line.pts.length ? _line.pts[0].x + clear : 0
        y: _line.pts.length ? _line.pts[0].y - height - 1 : 0
        width: _num.implicitWidth + 6
        height: _num.implicitHeight + 2
        radius: height / 2
        color: Style.bgRaised
        border.color: _line.ink
        Text {
            renderType: Text.QtRendering
            id: _num
            anchors.centerIn: parent
            text: _line.number
            color: Style.fg
            font.pixelSize: Sizes.px(_line.layout, "label", 9)
        }
    }

    // A lit axis connection's value (16 S110): a framed chip on the line, just
    // left of the in point, as picture 05 draws it. Not in the middle: a
    // control's line runs under its Mode and Claim gates, drawn over it, so its
    // middle is between the two gates; the room before the in point is clear.
    Rectangle {
        objectName: "flowConnectionValue"
        readonly property string text: _line.value
        visible: _line.lit && _line.value !== "" && _line.pts.length >= 2
        // Clear of the in point's dot (4 units each side of it, FlowBox.qml).
        x: _line._in.x - width - 5
        y: _line._in.y - height / 2
        width: _value.implicitWidth + 6
        height: _value.implicitHeight + 2
        radius: height / 2
        color: Style.okFillDeep
        border.width: 1
        border.color: _line.ink
        Text {
            renderType: Text.QtRendering
            id: _value
            objectName: "flowConnectionValueText"
            anchors.centerIn: parent
            text: _line.value
            color: Style.okText
            font.pixelSize: Sizes.size(_line.layout, "note")
        }
    }
}
