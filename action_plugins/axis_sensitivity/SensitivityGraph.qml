// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Read-only graph of Axis Sensitivity's output against the unchanged line
// (05 S151). The values come from Rust (one place for the maths, actions math.rs); this
// only scales them to the square.

import QtQuick
import QtQuick.Shapes

import Gremlin.Style

Item {
    id: _root

    // Output at x = -1..1, evenly spaced.
    property var values: []
    property int size: Style.dp(160)

    implicitWidth: size
    implicitHeight: size

    function _points() {
        let pts = []
        const n = values.length
        for (let i = 0; i < n; ++i) {
            const x = n > 1 ? i / (n - 1) : 0
            const y = (1 - values[i]) / 2
            pts.push(Qt.point(x * size, y * size))
        }
        return pts
    }

    Image {
        anchors.fill: parent
        source: Style.isDarkMode
            ? "../response_curve/grid_dark.svg"
            : "../response_curve/grid.svg"
        sourceSize.width: _root.size
        sourceSize.height: _root.size
    }

    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.color: Style.foreground
        border.width: Style.dp(1)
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

        // The result.
        ShapePath {
            strokeColor: Style.accent
            strokeWidth: Style.dp(2)
            fillColor: "transparent"
            PathPolyline { path: _root._points() }
        }
    }
}
