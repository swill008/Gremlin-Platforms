// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style

// A child mode's inherited bindings as one dashed chip (16 S74): the controls
// it names and "they run <parent>'s paths above", both from chart_json's
// `inherited`. It stays one chip at every zoom (16 S102).
Item {
    id: _chip
    objectName: "flowInheritedChip"

    // chart_json lane `inherited`: {text, sub}.
    property var inherited: null
    property bool chip: false

    implicitHeight: _col.implicitHeight + 12

    Shape {
        anchors.fill: parent
        ShapePath {
            strokeWidth: 1
            strokeColor: Style.lineStrong
            strokeStyle: ShapePath.DashLine
            dashPattern: [4, 3]
            fillColor: Style.bgWell
            PathRectangle { x: 0.5; y: 0.5; width: _chip.width - 1; height: _chip.height - 1; radius: 8 }
        }
    }

    Column {
        id: _col
        x: 10
        y: 6
        width: parent.width - 20
        Text {
            objectName: "flowInheritedText"
            width: parent.width
            text: _chip.inherited ? _chip.inherited.text : ""
            color: Style.fg
            font.pixelSize: 12
            elide: Text.ElideRight
        }
        Text {
            objectName: "flowInheritedSub"
            visible: !_chip.chip && text !== ""
            width: parent.width
            text: _chip.inherited ? (_chip.inherited.sub || "") : ""
            color: Style.fgMuted
            font.pixelSize: 10
            elide: Text.ElideRight
        }
    }
}
