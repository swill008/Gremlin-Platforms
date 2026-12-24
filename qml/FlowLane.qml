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
    property var made: ({ nodes: [], gates: [], connections: [] })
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
                // An item (D-16-MOVE-ANY): drawn at chart_json's place, moved by a drag.
                readonly property var item: _lane.lane && _lane.layout ? Cull.chipOf(_lane.lane, _lane.layout) : null
                readonly property var place: !item ? ({ x: 0, y: 0 })
                                             : _lane.canvas ? _lane.canvas.movedPlace(item.id, item.x, item.y)
                                                            : ({ x: item.x, y: item.y })
                visible: !!item && Cull.meets(_lane.window, { x: x, y: y, w: width, h: height })
                inherited: _lane.lane ? (_lane.lane.inherited || null) : null
                chip: _lane.chips
                selected: !!item && !!_lane.canvas && _lane.canvas.isBoxSelected(item.id)
                zoom: _lane.canvas ? _lane.canvas.zoom : 1
                x: place.x
                y: place.y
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
                    // A loop's uprights keep clear of the live words (flow_cull.js).
                    pts: modelData.c.loop_back
                         ? Cull.loopClearOf(modelData.pts, _lane.canvas.wordRects, _lane.made, _lane.index, _lane.layout)
                         : modelData.pts
                    loopBack: !!modelData.c.loop_back
                    selected: _lane.canvas.isConnectionSelected(modelData.id)
                    lit: _lane.canvas.connectionLight(modelData.id).lit
                    value: _lane.canvas.connectionLight(modelData.id).value
                    number: _lane.canvas.numberOf(modelData.c)
                    pointLabel: _lane.canvas.pointLabelOf(modelData.c)
                    shown: Cull.meets(_lane.window, Cull.lineBounds(modelData.pts))
                    chip: _lane.chips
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
                    // An item (D-16-MOVE-ANY): selected and moved by a drag like a box.
                    readonly property var place: _lane.canvas.movedPlace(modelData.id, modelData.x, modelData.y)
                    x: place.x
                    y: place.y + rowOffset
                    selected: modelData.ids.some(function(id) { return _lane.canvas.isBoxSelected(id) })
                    lit: _lane.canvas.gateLit(modelData.start, modelData.gate)
                    note: _lane.canvas.gateNote(modelData)
                    paused: !!modelData.pause
                    onWordsWidthChanged: _lane.canvas.setWords(modelData.start + "/" + modelData.gate, wordsWidth)
                    Component.onCompleted: _lane.canvas.setWords(modelData.start + "/" + modelData.gate, wordsWidth)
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
                    onWordsWidthChanged: _lane.canvas.setWords(modelData.id, wordsWidth)
                    Component.onCompleted: _lane.canvas.setWords(modelData.id, wordsWidth)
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
                        // About 2 px on screen; pathRect() counted it in the frame.
                        border.width: Cull.foundEdge(_lane.canvas.zoom)
                    }
                    // The words on the lane's own colour (PF7 F3a), clear of every
                    // other label (see the y below); the chart reaches past them
                    // (flow_cull.js chartRight(), foundWordsRight()).
                    Rectangle {
                        objectName: "flowBoxFoundBacking"
                        visible: _words.text !== ""
                        x: parent.width + Cull.FOUND_GAP * _found.unit
                        // Level with the start's row of boxes, not the frame's top
                        // edge: the band between rows holds a box's words and a
                        // loop's caption (flow_cull.js), the row's own right side
                        // holds nothing.
                        y: Cull.foundTop(_lane.canvas.zoom)
                           + (_lane.layout ? _lane.layout.box.h : 0) / 2 - height / 2
                        width: _words.implicitWidth + 2 * Cull.FOUND_PAD * _found.unit
                        height: _words.implicitHeight + 4 * _found.unit
                        radius: height / 2
                        color: Style.bgPage
                        Text {
                            id: _words
                            objectName: "flowBoxFound"
                            x: Cull.FOUND_PAD * _found.unit
                            y: 2 * _found.unit
                            text: _lane.canvas.foundText
                            color: Style.okText
                            // The canvas's: 11 px on screen at every zoom (picture 07).
                            font: _lane.canvas.foundFont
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
