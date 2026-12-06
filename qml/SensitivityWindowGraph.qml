// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Sensitivity window's graph (05 S155): Normal (and Precision when on)
// against the dashed unchanged line, with a live dot where the stick is now.
// The values come from Python (one place for the maths, axis_shaping); this
// only scales them to the square.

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
    // The stick now (-1..1), NaN when unknown: no dot.
    property real liveValue: NaN
    // The dot follows the Precision curve while precision is on at Run.
    property bool dotOnPrecision: false
    property int size: Style.dp(240)

    readonly property color normalColor: Style.accent
    readonly property color precisionColor: Style.series[3]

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

    readonly property real _dotY: valueAt(
        dotOnPrecision && showPrecision ? precisionValues : normalValues, liveValue)

    Item {
        id: _square
        objectName: "sensitivityGraph"
        Layout.preferredWidth: _root.size
        Layout.preferredHeight: _root.size
        Layout.alignment: Qt.AlignHCenter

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

        // Where the stick is now.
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

    // The key under the graph.
    Flow {
        Layout.fillWidth: true
        Layout.maximumWidth: Math.max(_root.size, Style.dp(160))
        Layout.alignment: Qt.AlignHCenter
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
    }
}
