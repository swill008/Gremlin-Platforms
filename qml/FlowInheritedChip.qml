// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style

// A child mode's inherited bindings as one dashed chip (16 S74): the controls
// it names and "they run <parent>'s paths above", both from chart_json's
// `inherited`. It stays one chip at every zoom (16 S102): below 60% its first
// line only, about 10 px on screen as a box's chip title is, smaller only to
// fit the one box's height FlowItems.qml gives it (PF7 F4). Above it the mode's
// tag when the profile has two or more modes (FlowModeTag.qml, D-16-NO-BANDS).
Item {
    id: _chip
    objectName: "flowInheritedChip"

    // chart_json mode `inherited`: {text, sub, id, place, tag}.
    property var inherited: null
    property bool chip: false
    // Selected (D-16-MOVE-ANY): the chip is selected and moved like a box.
    property bool selected: false
    // The canvas zoom: a chip's words keep a readable size on screen (16 S102).
    property real zoom: 1
    // A chip's words: 10 px on screen, or what a line in the chip's height holds.
    readonly property int _chipPx: Math.max(1, Math.floor(Math.min(10 / Math.max(0.01, zoom),
                                                                   (height - 12) * 100 / Math.max(1, _line.height))))

    // A chip takes the height FlowItems.qml gives it (one box); else its two lines.
    implicitHeight: chip ? 0 : _col.implicitHeight + 12
    // What its words need on one line: FlowItems.qml widens a chip to this.
    implicitWidth: Math.ceil(_measure.advanceWidth) + 24

    // A line's height for a 100 px font of the words' family.
    FontMetrics {
        id: _line
        font.family: _text.font.family
        font.pixelSize: 100
    }
    TextMetrics {
        id: _measure
        font: _text.font
        text: _text.text
    }

    Shape {
        anchors.fill: parent
        ShapePath {
            strokeWidth: _chip.selected ? 2 : 1
            strokeColor: _chip.selected ? Style.accent : Style.lineStrong
            strokeStyle: ShapePath.DashLine
            dashPattern: [4, 3]
            fillColor: Style.bgWell
            PathRectangle { x: 0.5; y: 0.5; width: _chip.width - 1; height: _chip.height - 1; radius: 8 }
        }
    }

    FlowModeTag {
        x: 10
        text: _chip.inherited ? (_chip.inherited.tag || "") : ""
    }

    Column {
        id: _col
        x: 10
        y: 6
        width: parent.width - 20
        Text {
            renderType: Text.QtRendering
            id: _text
            objectName: "flowInheritedText"
            width: parent.width
            height: _chip.chip ? _chip.height - 12 : implicitHeight
            text: _chip.inherited ? _chip.inherited.text : ""
            color: Style.fg
            font.pixelSize: _chip.chip ? _chip._chipPx : 12
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        Text {
            renderType: Text.QtRendering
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
