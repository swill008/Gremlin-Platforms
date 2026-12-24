// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import Gremlin.Style
import "flow_drag.js" as FlowDrag

// One mode's lane on the Binding Flow Editor's chart (16 S69, S74, S104): a
// lighter frame titled "Mode <name>" at its top left, its bindings' control
// boxes, gates and boxes, and a child mode's inherited chip. A lane taller than
// its frame scrolls on its own (user question 15 a); its title then says how
// many bindings are in view, in Rust's words (`laneTitle`). Only what the canvas
// culled is made (16 S103): `made` is flow_cull.js visible()'s part for this
// lane. Places inside are chart_json's; the lane's scroll moves them.
Item {
    id: _lane
    objectName: "flowLane:" + (frame ? frame.mode : "")

    // The FlowCanvas: state lookups (selection, lights, found, drag) and the
    // lane scroll setter.
    property var canvas: null
    property var frame: null
    property var lane: null
    // The lane's place in chart_json's `lanes` (the Repeater's index).
    required property int index
    property real scroll: 0
    property var made: ({ nodes: [], gates: [], connections: [] })
    property string title: ""
    property var layout: null
    property bool chips: false

    y: frame ? frame.screenTop : 0
    height: frame ? frame.drawnHeight : 0

    Rectangle {
        anchors.fill: parent
        color: Style.bgPage
        border.color: Style.line
        radius: 6
    }

    Item {
        anchors.fill: parent
        clip: true
        Item {
            id: _content
            objectName: "flowLaneContent"
            y: _lane.frame ? -_lane.scroll - _lane.frame.top : 0
            width: _lane.width

            FlowInheritedChip {
                visible: !!_lane.lane && !!_lane.lane.inherited
                inherited: _lane.lane ? (_lane.lane.inherited || null) : null
                chip: _lane.chips
                x: _lane.canvas ? _lane.canvas.leftEdge : 0
                y: _lane.lane && _lane.lane.inherited_top !== undefined ? _lane.lane.inherited_top : 0
                width: _lane.layout ? Math.min(_lane.width - x, _lane.layout.box.w * 3) : 0
                height: Math.max(implicitHeight, _lane.layout ? _lane.layout.box.h : 0)
            }

            Repeater {
                model: _lane.made.connections
                delegate: FlowConnection {
                    required property var modelData
                    connectionId: modelData.id
                    pts: modelData.pts
                    loopBack: !!modelData.c.loop_back
                    selected: _lane.canvas.isConnectionSelected(modelData.id)
                    lit: _lane.canvas.connectionLight(modelData.id).lit
                    value: _lane.canvas.connectionLight(modelData.id).value
                    number: _lane.canvas.numberOf(modelData.c)
                }
            }

            Repeater {
                model: _lane.made.gates
                delegate: FlowGate {
                    required property var modelData
                    gate: modelData
                    layout: _lane.layout
                    x: modelData.x
                    y: modelData.y + (modelData.gate === "folded" ? layout.box.h * 0.2 : 0)
                    lit: _lane.canvas.gateLit(modelData.start, modelData.gate)
                    note: _lane.canvas.gateNote(modelData.start, modelData.gate)
                    paused: !!modelData.pause
                }
            }

            Repeater {
                model: _lane.made.nodes
                delegate: FlowBox {
                    required property var modelData
                    node: modelData
                    layout: _lane.layout
                    chip: _lane.chips
                    paused: _lane.canvas.paused
                    readonly property var place: FlowDrag.movedPlace(_lane.canvas.drag, modelData.id,
                                                                     modelData.x, modelData.y)
                    x: place.x
                    y: place.y
                    selected: _lane.canvas.isBoxSelected(modelData.id)
                    light: _lane.canvas.boxLight(modelData.id)
                    note: _lane.canvas.boxNote(modelData.id)
                    found: _lane.canvas.isFound(modelData.id)
                    foundText: _lane.canvas.foundText
                    target: _lane.canvas.targetOf(modelData.id)
                }
            }
        }
    }

    Rectangle {
        objectName: "flowLaneTitleRow"
        x: 1
        y: 1
        width: _title.implicitWidth + 16
        height: _title.implicitHeight + 6
        radius: 5
        color: Style.bgPage
        Text {
            id: _title
            objectName: "flowLaneTitle"
            x: 8
            y: 3
            width: Math.min(implicitWidth, _lane.width - 24)
            text: _lane.title
            color: Style.fgSoft
            font.pixelSize: 12
            elide: Text.ElideRight
        }
    }

    // The lane's own scroll (16 S104).
    ScrollBar {
        objectName: "flowLaneScroll"
        orientation: Qt.Vertical
        visible: !!_lane.frame && _lane.frame.maxScroll > 0
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        size: _lane.frame && _lane.lane ? _lane.frame.drawnHeight / Math.max(1, _lane.lane.height) : 1
        position: _lane.frame && _lane.lane ? _lane.scroll / Math.max(1, _lane.lane.height) : 0
        onPositionChanged: {
            if (pressed && _lane.lane)
                _lane.canvas.setLaneScroll(_lane.index, position * _lane.lane.height)
        }
    }
}
