// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style

// One ruler beside the Binding Flow Editor's chart (16 S57): along the top a
// number every 50 chart units, down the left every 100, each written as tenths
// (5, 10, 15 … and 10, 20, 30 …), as the approved look draws them. It follows
// the chart's scroll (`offset`, view pixels) and zoom (`zoom`, 1 = 100%; not
// Item's `scale`, which would scale the ruler itself).
Item {
    id: _ruler
    objectName: vertical ? "flowRulerLeft" : "flowRulerTop"

    property bool vertical: false
    property real offset: 0
    property real zoom: 1

    readonly property real unit: vertical ? 100 : 50
    readonly property real length: vertical ? height : width
    readonly property var ticks: {
        var out = []
        if (!(zoom > 0) || !(length > 0))
            return out
        // At small zooms every second (or fourth) number only, so they never run together.
        var step = unit
        while (step * zoom < 36)
            step *= 2
        var first = Math.floor(offset / zoom / step) * step
        for (var v = first; v * zoom <= offset + length; v += step)
            out.push(v)
        return out
    }

    clip: true

    Rectangle {
        anchors.fill: parent
        color: Style.bgWell
    }
    Rectangle {
        color: Style.line
        width: _ruler.vertical ? 1 : parent.width
        height: _ruler.vertical ? parent.height : 1
        x: _ruler.vertical ? parent.width - 1 : 0
        y: _ruler.vertical ? 0 : parent.height - 1
    }

    Repeater {
        model: _ruler.ticks
        delegate: Item {
            required property var modelData
            readonly property real at: modelData * _ruler.zoom - _ruler.offset
            x: _ruler.vertical ? 0 : at
            y: _ruler.vertical ? at : 0
            Rectangle {
                color: Style.lineStrong
                width: _ruler.vertical ? 5 : 1
                height: _ruler.vertical ? 1 : 5
                x: _ruler.vertical ? _ruler.width - 5 : 0
                y: _ruler.vertical ? 0 : _ruler.height - 5
            }
            Text {
                x: _ruler.vertical ? 2 : 2
                y: _ruler.vertical ? 1 : 0
                text: String(Math.round(parent.modelData / 10))
                color: Style.fgMuted
                font.pixelSize: 9
            }
        }
    }
}
