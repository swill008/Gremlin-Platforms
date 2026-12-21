// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Sensitivity window's chart row (05 S155): the chart square, then the
// Stick and Output bars (S162) on its right, as tall as the square (round 6,
// item 1). Basic: the edited curve bold,
// the other one faint, the dashed unchanged line, a filled dot on the curve
// in use and a hollow one on the other. Advanced: the square shows only the
// two dots (the window lays the Response Curve editor's own grid under
// them), so the chart never moves between Basic and Advanced; the bars sit right next to the
// square in both (round 8). The values come from Rust (one
// place for the maths, actions math.rs); this only scales them. The bars' frames
// always show; they fill once there is a live value. A click on the faint
// curve (Basic, two curves) asks for it to be edited (round 4, item 3).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes

import Gremlin.Style

Item {
    id: _root

    // Output at x = -1..1, evenly spaced (101 values each).
    property var normalValues: []
    property var precisionValues: []
    property bool showPrecision: false
    // The curve being edited ("normal" or "precision"): drawn bold.
    property string editing: "normal"
    // False in Advanced: the editor draws the chart (the dots still show);
    // the square keeps its place.
    property bool chartShown: true
    // The stick now (-1..1), NaN when unknown: no dot, no bars.
    property real liveValue: NaN
    // The output now through the curve in use (-1..1), NaN when unknown.
    property real outputValue: NaN
    // The filled dot (and the Output bar's colour) follow the Precision
    // curve while precision is on (Run, or the window's preview).
    property bool dotOnPrecision: false
    // "center": bars fill from the middle; "one-end": from the bottom.
    property string shape: "center"
    property int size: Style.dp(240)
    // Narrow: the bars go under the chart (at stackedBarsY, below what the
    // window puts under the chart), not right of it.
    property bool stacked: false
    property real stackedBarsY: size + Style.dp(12)
    // Tooltips (S136): on the Stick bar, the Output bar (what the output
    // now is, round 6 item 3) and the dots.
    property string barsTip: ""
    property string outputTip: ""
    property string dotTip: ""

    // A click on a curve: "normal" or "precision".
    signal curveClicked(string which)

    readonly property color normalColor: Style.accent
    readonly property color precisionColor: Style.series[3]
    // Each bar's column; the gap between the square and the bars; where the
    // bars start and their width together.
    readonly property real barWidth: Style.dp(60)
    readonly property real barsGap: Style.dp(16)
    readonly property real barsX: stacked ? 0 : size + barsGap
    readonly property real barsWidth: 2 * barWidth
    // The square sits at the left (the bars no longer push it right).
    readonly property real chartX: 0
    readonly property real _trackHeight: stacked ? Style.dp(80) : size
    implicitWidth: stacked ? Math.max(size, barsWidth) : barsX + barsWidth
    implicitHeight: stacked ? _bars.y + _bars.implicitHeight : Math.max(size, _bars.implicitHeight)

    // Output for an input of x, read off the curve between its points.
    function valueAt(values, x) {
        const n = values ? values.length : 0
        if (n < 2 || isNaN(x))
            return NaN
        const t = Math.max(0, Math.min(1, (x + 1) / 2)) * (n - 1)
        const i = Math.min(n - 2, Math.floor(t))
        const f = t - i
        return values[i] * (1 - f) + values[i + 1] * f
    }

    function _points(values) {
        let pts = []
        const n = values ? values.length : 0
        for (let i = 0; i < n; ++i) {
            const x = n > 1 ? i / (n - 1) : 0
            const y = (1 - values[i]) / 2
            pts.push(Qt.point(x * size, y * size))
        }
        return pts
    }

    // The curve a click at (px, py) in the square lands on, or "": the
    // nearer curve, within a few pixels. Only with two curves.
    function curveAt(px, py) {
        if (!showPrecision || !chartShown || size <= 0)
            return ""
        const x = px / size * 2 - 1
        const y = 1 - py / size * 2
        const dn = Math.abs(valueAt(normalValues, x) - y)
        const dp = Math.abs(valueAt(precisionValues, x) - y)
        // Within 8 px of a curve (values run 2 over the square's size).
        const near = 2 * Style.dp(8) / size
        if (isNaN(dn) && isNaN(dp))
            return ""
        if (isNaN(dp) || dn <= dp)
            return dn <= near ? "normal" : ""
        return dp <= near ? "precision" : ""
    }

    // A bar's percent: signed from the middle (Center), 0..100 from the
    // rest end (One end).
    function percent(v) {
        if (isNaN(v))
            return ""
        const clamped = Math.max(-1, Math.min(1, v))
        const p = shape === "one-end" ? (clamped + 1) / 2 : clamped
        return Math.round(p * 100) + " %"
    }

    readonly property bool _onPrecision: dotOnPrecision && showPrecision
    readonly property real _dotY: valueAt(
        _onPrecision ? precisionValues : normalValues, liveValue)
    readonly property real _otherDotY: valueAt(
        _onPrecision ? normalValues : precisionValues, liveValue)
    readonly property real _dotX: (Math.max(-1, Math.min(1, isNaN(liveValue) ? 0 : liveValue)) + 1) / 2 * size

    // One vertical bar: from the middle (Center) or the bottom (One end).
    component Bar: ColumnLayout {
        id: _bar
        property real value: NaN
        property color tint: Style.live
        property string label: ""
        property string tip: ""
        Layout.preferredWidth: _root.barWidth
        spacing: Style.dp(2)
        HoverHandler { id: _barHover }
        ToolTip.visible: _barHover.hovered && tip.length > 0
        ToolTip.text: tip

        Rectangle {
            objectName: _bar.objectName + "Track"
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: Style.dp(26)
            Layout.preferredHeight: _root._trackHeight
            color: Style.bgWell
            border.color: Style.lineStrong
            border.width: Style.dp(1)

            readonly property real _v: isNaN(_bar.value) ? 0 : Math.max(-1, Math.min(1, _bar.value))
            readonly property bool _fromBottom: _root.shape === "one-end"
            // Fill top and bottom (0 = top of the track).
            readonly property real _a: _fromBottom ? (1 - (_v + 1) / 2) : (_v >= 0 ? 0.5 - _v / 2 : 0.5)
            readonly property real _b: _fromBottom ? 1 : (_v >= 0 ? 0.5 : 0.5 - _v / 2)

            Rectangle {
                objectName: _bar.objectName + "Fill"
                visible: !isNaN(_bar.value)
                x: Style.dp(2)
                width: parent.width - Style.dp(4)
                y: parent._a * parent.height
                height: Math.max(0, (parent._b - parent._a) * parent.height)
                color: _bar.tint
            }
            // The middle line (Center).
            Rectangle {
                visible: !parent._fromBottom
                width: parent.width
                height: 1
                y: parent.height / 2
                color: Style.line
            }
        }
        Label {
            Layout.alignment: Qt.AlignHCenter
            color: Style.fgSoft
            text: _bar.label
        }
        Label {
            objectName: _bar.objectName + "Text"
            Layout.alignment: Qt.AlignHCenter
            color: Style.fgSoft
            text: _root.percent(_bar.value)
        }
    }

    // S162: the stick and the output now, right of the chart. Their frames
    // always show; with no live value they stay empty. Each bar has its own
    // tooltip: the Output bar's says what the Output now line said.
    RowLayout {
        id: _bars
        objectName: "sensitivityBars"
        x: _root.barsX
        y: _root.stacked ? _root.stackedBarsY : 0
        spacing: 0

        Bar {
            objectName: "sensitivityStickBar"
            label: "Stick"
            tint: Style.gold
            value: _root.liveValue
            tip: _root.barsTip
        }
        Bar {
            objectName: "sensitivityOutputBar"
            label: "Output"
            tint: _root._onPrecision ? _root.precisionColor : _root.normalColor
            value: _root.outputValue
            tip: _root.outputTip.length ? _root.outputTip : _root.barsTip
        }
    }

    Item {
        id: _square
        objectName: "sensitivityGraph"
        x: _root.chartX
        y: 0
        width: _root.size
        height: _root.size

        Item {
            objectName: "sensitivityGraphChart"
            anchors.fill: parent
            visible: _root.chartShown

            Rectangle {
                anchors.fill: parent
                color: Style.bgWell
                border.color: Style.lineStrong
                border.width: Style.dp(1)
            }

            TapHandler {
                property string actionId: "sensitivity.editing.set"
                objectName: "sensitivityGraphTap"
                onTapped: function(point) {
                    const which = _root.curveAt(point.position.x, point.position.y)
                    if (which.length && which !== _root.editing)
                        _root.curveClicked(which)
                }
            }

            // Quarter lines.
            Repeater {
                model: 3
                Rectangle {
                    required property int index
                    x: (index + 1) * _root.size / 4
                    width: 1
                    height: _root.size
                    color: Style.line
                }
            }
            Repeater {
                model: 3
                Rectangle {
                    required property int index
                    y: (index + 1) * _root.size / 4
                    height: 1
                    width: _root.size
                    color: Style.line
                }
            }

            // The unchanged line.
            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: Style.fgMuted
                    strokeWidth: Style.dp(1)
                    strokeStyle: ShapePath.DashLine
                    dashPattern: [4, 4]
                    fillColor: "transparent"
                    startX: 0
                    startY: _root.size
                    PathLine { x: _root.size; y: 0 }
                }
            }

            // Normal: bold while edited, faint while Precision is.
            Shape {
                objectName: "sensitivityGraphNormal"
                anchors.fill: parent
                z: _root.editing === "normal" ? 2 : 1
                opacity: _root.editing === "normal" ? 1 : 0.45
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: _root.normalColor
                    strokeWidth: _root.editing === "normal" ? Style.dp(3) : Style.dp(2)
                    fillColor: "transparent"
                    PathPolyline { path: _root._points(_root.normalValues) }
                }
            }

            Shape {
                objectName: "sensitivityGraphPrecision"
                anchors.fill: parent
                visible: _root.showPrecision
                z: _root.editing === "precision" ? 2 : 1
                opacity: _root.editing === "precision" ? 1 : 0.45
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: _root.precisionColor
                    strokeWidth: _root.editing === "precision" ? Style.dp(3) : Style.dp(2)
                    fillColor: "transparent"
                    PathPolyline { path: _root._points(_root.precisionValues) }
                }
            }
        }

        // The live dots, over the Advanced editor's grid too (the window lays
        // this chart over it): the curve in use filled gold, the other hollow.
        Item {
            objectName: "sensitivityLiveDots"
            anchors.fill: parent

            // Hollow: where the stick is on the other curve.
            Rectangle {
                objectName: "sensitivityLiveDotOther"
                property string tip: _root.dotTip
                HoverHandler { id: _sensitivityLiveDotOtherHover }
                ToolTip.visible: _sensitivityLiveDotOtherHover.hovered && tip.length > 0
                ToolTip.text: tip
                z: 3
                visible: _root.showPrecision && !isNaN(_root.liveValue) && !isNaN(_root._otherDotY)
                width: Style.dp(12)
                height: width
                radius: width / 2
                color: "transparent"
                border.color: Style.fgMuted
                border.width: Style.dp(2)
                x: _root._dotX - width / 2
                y: (1 - (isNaN(_root._otherDotY) ? 0 : _root._otherDotY)) / 2 * _root.size - height / 2
            }

            // Filled: where the stick is now, on the curve in use.
            Rectangle {
                objectName: "sensitivityLiveDot"
                property string tip: _root.dotTip
                HoverHandler { id: _sensitivityLiveDotHover }
                ToolTip.visible: _sensitivityLiveDotHover.hovered && tip.length > 0
                ToolTip.text: tip
                z: 4
                visible: !isNaN(_root.liveValue) && !isNaN(_root._dotY)
                width: Style.dp(12)
                height: width
                radius: width / 2
                color: Style.gold
                border.color: Style.onColor
                border.width: Style.dp(1)
                x: _root._dotX - width / 2
                y: (1 - (isNaN(_root._dotY) ? 0 : _root._dotY)) / 2 * _root.size - height / 2
            }
        }
    }
}
