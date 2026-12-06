// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Sensitivity window's graph (05 S155): Normal (and Precision when on)
// against the dashed unchanged line, with a live dot where the stick is now,
// and beside it the Stick and Output bars (S160). The values come from
// Python (one place for the maths, axis_shaping); this only scales them.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes

import Gremlin.Style

ColumnLayout {
    id: _root

    // Output at x = -1..1, evenly spaced (101 values each).
    property var normalValues: []
    property var precisionValues: []
    property bool showPrecision: false
    // The stick now (-1..1), NaN when unknown: no dot, no bars.
    property real liveValue: NaN
    // The output now through the curve in use (-1..1), NaN when unknown.
    property real outputValue: NaN
    // The dot (and the Output bar's colour) follow the Precision curve
    // while precision is on (Run, or the window's preview).
    property bool dotOnPrecision: false
    // "center": bars fill from the middle; "one-end": from the bottom.
    property string shape: "center"
    property int size: Style.dp(240)
    // Narrow: the bars go under the graph, not beside it.
    property bool stacked: false

    readonly property color normalColor: Style.accent
    readonly property color precisionColor: Style.series[3]
    // Room the bars take beside the graph (none when stacked).
    readonly property real barsWidth: stacked ? 0 : _bars.implicitWidth + Style.dp(12)

    spacing: Style.dp(6)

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

    // One vertical bar: from the middle (Center) or the bottom (One end).
    component Bar: ColumnLayout {
        id: _bar
        property real value: NaN
        property color tint: Style.live
        property string label: ""
        spacing: Style.dp(2)

        Rectangle {
            objectName: _bar.objectName + "Track"
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: Style.dp(26)
            Layout.preferredHeight: _root.size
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

    GridLayout {
        Layout.alignment: Qt.AlignLeft
        columns: _root.stacked ? 1 : 2
        columnSpacing: Style.dp(12)
        rowSpacing: Style.dp(8)

        Item {
            id: _square
            objectName: "sensitivityGraph"
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: _root.size
            Layout.preferredHeight: _root.size

            Rectangle {
                anchors.fill: parent
                color: Style.bgWell
                border.color: Style.lineStrong
                border.width: Style.dp(1)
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

            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer

                // The unchanged line.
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

                ShapePath {
                    strokeColor: _root.normalColor
                    strokeWidth: Style.dp(2)
                    fillColor: "transparent"
                    PathPolyline { path: _root._points(_root.normalValues) }
                }
            }

            Shape {
                objectName: "sensitivityGraphPrecision"
                anchors.fill: parent
                visible: _root.showPrecision
                preferredRendererType: Shape.CurveRenderer

                ShapePath {
                    strokeColor: _root.precisionColor
                    strokeWidth: Style.dp(2)
                    fillColor: "transparent"
                    PathPolyline { path: _root._points(_root.precisionValues) }
                }
            }

            // Where the stick is now, on the curve in use.
            Rectangle {
                objectName: "sensitivityLiveDot"
                visible: !isNaN(_root.liveValue) && !isNaN(_root._dotY)
                width: Style.dp(10)
                height: width
                radius: width / 2
                color: Style.live
                border.color: Style.onColor
                border.width: Style.dp(1)
                x: (Math.max(-1, Math.min(1, _root.liveValue)) + 1) / 2 * _root.size - width / 2
                y: (1 - (isNaN(_root._dotY) ? 0 : _root._dotY)) / 2 * _root.size - height / 2
            }
        }

        // S160: the stick and the output now, beside the graph.
        RowLayout {
            id: _bars
            objectName: "sensitivityBars"
            Layout.alignment: Qt.AlignTop
            visible: !isNaN(_root.liveValue)
            spacing: Style.dp(8)

            Bar {
                objectName: "sensitivityStickBar"
                label: "Stick"
                tint: Style.live
                value: _root.liveValue
            }
            Bar {
                objectName: "sensitivityOutputBar"
                label: "Output"
                tint: _root._onPrecision ? _root.precisionColor : _root.normalColor
                value: _root.outputValue
            }
        }
    }

    // The key under the graph.
    Flow {
        objectName: "sensitivityGraphKey"
        Layout.fillWidth: true
        Layout.maximumWidth: Math.max(_root.size, Style.dp(160))
        spacing: Style.dp(14)

        Row {
            spacing: Style.dp(6)
            Rectangle {
                width: Style.dp(18); height: Style.dp(2)
                anchors.verticalCenter: parent.verticalCenter
                color: _root.normalColor
            }
            Label { text: "Normal"; color: Style.fgSoft }
        }
        Row {
            visible: _root.showPrecision
            spacing: Style.dp(6)
            Rectangle {
                width: Style.dp(18); height: Style.dp(2)
                anchors.verticalCenter: parent.verticalCenter
                color: _root.precisionColor
            }
            Label { text: "Precision"; color: Style.fgSoft }
        }
        Row {
            spacing: Style.dp(6)
            Rectangle {
                width: Style.dp(18); height: Style.dp(1)
                anchors.verticalCenter: parent.verticalCenter
                color: Style.fgMuted
            }
            Label { text: "Unchanged"; color: Style.fgSoft }
        }
    }
}
