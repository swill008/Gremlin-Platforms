// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_drag.js" as FlowDrag

// One mode's lane on the Binding Flow Editor's chart (16 S69, S74, S104): a
// lighter frame titled "Mode <name>" at its top left, its bindings' control
// boxes, gates and boxes, and a child mode's inherited chip. A lane taller than
// its frame scrolls on its own (user question 15 a); its title then says how
// many bindings are in view, in Rust's words (`laneTitle`). Only what the canvas
// culled is made (16 S103): `made` is flow_cull.js visible()'s part for this
// lane. Places inside are chart_json's; the lane's scroll moves them. A found
// control's path is outlined here, "found: you pressed it" beside it on its own
// backing, above the rest of the lane (16 S105).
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
    property var made: ({ nodes: [], gates: [], connections: [], central: [], pieces: [] })
    property string title: ""
    property var layout: null
    property bool chips: false
    // The part of the lane in view, in its chart places (flow_cull.js
    // windows()), or null: what is drawn with a Shape shows only where it meets
    // it (flow_cull.js meets()).
    property var window: null
    // A control's box line (picture 03): "<mode>'s own" in the lane of a mode
    // that inherits from another (chart_json's `parent`), else "your control".
    readonly property string ownLine: !lane ? ""
                                      : lane.parent ? qsTr("%1's own").arg(lane.mode) : qsTr("your control")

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
                         && Cull.meets(_lane.window, { x: x, y: y, w: width, h: height })
                inherited: _lane.lane ? (_lane.lane.inherited || null) : null
                chip: _lane.chips
                zoom: _lane.canvas ? _lane.canvas.zoom : 1
                x: _lane.canvas ? _lane.canvas.leftEdge : 0
                y: _lane.lane && _lane.lane.inherited_top !== undefined ? _lane.lane.inherited_top : 0
                // Three boxes wide; below 60% as wide as its words need, its row
                // holds nothing else (PF7 F4).
                width: !_lane.layout ? 0
                       : Math.min(_lane.width - x, _lane.chips ? Math.max(_lane.layout.box.w * 3, implicitWidth)
                                                               : _lane.layout.box.w * 3)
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
                    shown: Cull.meets(_lane.window, Cull.lineBounds(modelData.pts))
                    chip: _lane.chips
                }
            }

            Repeater {
                model: _lane.made.pieces
                delegate: FlowConnection {
                    required property var modelData
                    objectName: "flowRowLine:" + modelData.start + ":" + modelData.index
                    pts: modelData.pts
                    selected: _lane.canvas.hoverStart === modelData.start
                    lit: modelData.prev === "" ? _lane.canvas.boxLight(modelData.start) !== ""
                                               : _lane.canvas.centralLit(modelData.start, modelData.prev)
                    shown: Cull.meets(_lane.window, Cull.lineBounds(modelData.pts))
                    chip: _lane.chips
                }
            }

            Repeater {
                model: _lane.made.central
                delegate: FlowCentralGate {
                    required property var modelData
                    gate: modelData
                    // A central box being moved is drawn where the pointer takes it (16 S70).
                    readonly property var place: FlowDrag.movedPlace(_lane.canvas.drag, "central:" + modelData.id,
                                                                     modelData.x, modelData.y)
                    x: place.x
                    y: place.y
                    laneIndex: _lane.index
                    chip: _lane.chips
                    zoom: _lane.canvas.zoom
                    window: _lane.window
                    hoverStart: _lane.canvas.hoverStart
                    lit: function(start) { return _lane.canvas.centralLit(start, modelData.kind) }
                    note: function(start) { return _lane.canvas.centralNote(start, modelData.kind) }
                }
            }

            Repeater {
                model: _lane.made.gates
                delegate: FlowGate {
                    required property var modelData
                    gate: modelData
                    layout: _lane.layout
                    zoom: _lane.canvas.zoom
                    window: _lane.window
                    x: modelData.x
                    y: modelData.y + (modelData.gate === "folded" ? layout.box.h * 0.2 : 0)
                    lit: _lane.canvas.gateLit(modelData.start, modelData.gate)
                    note: _lane.canvas.gateNote(modelData.start, modelData.gate)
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
                    target: _lane.canvas.targetOf(modelData.id)
                    zoom: _lane.canvas.zoom
                    ownLine: _lane.ownLine
                    pathHover: _lane.canvas.hoverStart === modelData.id
                    // Edit on the chart (16 S83): the values take a click while stopped.
                    editable: !!_lane.canvas.editor && !_lane.canvas.editor.running
                    valueOpen: _lane.canvas.valueOpen
                }
            }

            // The found control's path, outlined, and the words beside it (16 S105),
            // above everything else in the lane.
            Repeater {
                model: _lane.canvas.foundPaths.filter(function(p) { return p.lane === _lane.index })
                delegate: Item {
                    id: _found
                    required property var modelData
                    readonly property real unit: 1 / Math.max(0.01, _lane.canvas.zoom)
                    objectName: "flowFoundPath:" + modelData.start
                    z: 1
                    x: modelData.x
                    y: modelData.y
                    width: modelData.w
                    height: modelData.h
                    Rectangle {
                        objectName: "flowFoundOutline"
                        anchors.fill: parent
                        radius: Math.min(height / 2, 12 * _found.unit)
                        color: "transparent"
                        border.color: Style.okBright
                        // About 2 px on screen at any zoom.
                        border.width: Math.max(1, 2 * _found.unit)
                    }
                    // The words on the lane's own colour: another binding's loop
                    // note or a box's live words can run in the same band (PF7
                    // F3a), and these stay readable over them.
                    Rectangle {
                        objectName: "flowBoxFoundBacking"
                        visible: _words.text !== ""
                        x: parent.width + 2 * _found.unit
                        y: -2 * _found.unit
                        width: _words.implicitWidth + 8 * _found.unit
                        height: _words.implicitHeight + 4 * _found.unit
                        radius: height / 2
                        color: Style.bgPage
                        Text {
                            id: _words
                            objectName: "flowBoxFound"
                            x: 4 * _found.unit
                            y: 2 * _found.unit
                            text: _lane.canvas.foundText
                            color: Style.okText
                            // 11 px on screen: readable at every zoom (picture 07).
                            font.pixelSize: 11 * _found.unit
                            font.bold: true
                        }
                    }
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
            // Readable below 60% zoom too (16 S102), inside the lane's head.
            font.pixelSize: _lane.canvas ? _lane.canvas.titlePx : 12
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
