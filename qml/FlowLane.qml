// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_drag.js" as FlowDrag
import "flow_world.js" as Wld

// One mode's band on the Binding Flow Editor's chart (16 S69, S74, S338): a
// lighter titled rectangle ("Mode <name>" at its top left) behind its items,
// the mode's starting area on the world. Its bindings' control boxes, gates and
// boxes, and a child mode's inherited chip, are drawn in the world's own places
// over it and are not cut at its edge: an item can be moved anywhere. Only what
// the canvas culled is made (16 S103): `made` is flow_cull.js visible()'s part
// for this lane. A found control's path is outlined here, above the rest of the
// lane (16 S105).
Item {
    id: _lane
    objectName: "flowLane:" + (frame ? frame.mode : "")

    // The FlowCanvas: state lookups (selection, lights, found, drag).
    property var canvas: null
    property var frame: null
    property var lane: null
    // The lane's place in chart_json's `lanes` (the Repeater's index).
    required property int index
    property var made: ({ nodes: [], gates: [], connections: [], central: [], pieces: [] })
    property string title: ""
    property var layout: null
    property bool chips: false
    // The part of the world in view, in chart places: what is drawn with a Shape
    // shows only where it meets it (flow_cull.js meets()).
    property var window: null
    // A control's box line (picture 03): "<mode>'s own" in the lane of a mode
    // that inherits from another (chart_json's `parent`), else "your control".
    readonly property string ownLine: !lane ? ""
                                      : lane.parent ? qsTr("%1's own").arg(lane.mode) : qsTr("your control")

    // The band's rectangle on the world (flow_world.js bandRect()).
    readonly property var rect: Wld.bandRect(lane)
    x: rect.x
    y: rect.y
    width: rect.w
    height: rect.h

    Rectangle {
        anchors.fill: parent
        color: Style.bgPage
        border.color: Style.line
        radius: 6
    }

    Item {
        anchors.fill: parent
        Item {
            id: _content
            objectName: "flowLaneContent"
            x: -_lane.rect.x
            y: -_lane.rect.y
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
                    // A central box is an item (16 S72, question 37 a): selected and moved as a
                    // box is, by its id "central/<id>"; its Pause box follows its Claim box.
                    readonly property string itemId: "central/" + modelData.id
                    readonly property var place: _lane.canvas.movedPlace(itemId, modelData.x, modelData.y)
                    selected: modelData.kind !== "pause" && _lane.canvas.isBoxSelected(itemId)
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
                    // An item (D-16-MOVE-ANY): selected and moved by a drag like a box.
                    readonly property var place: _lane.canvas.movedPlace(modelData.id, modelData.x, modelData.y)
                    x: place.x
                    y: place.y + rowOffset
                    selected: modelData.ids.some(function(id) { return _lane.canvas.isBoxSelected(id) })
                    lit: _lane.canvas.gateLit(modelData.start, modelData.gate)
                    note: _lane.canvas.gateNote(modelData.start, modelData.gate)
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
                    pathHover: _lane.canvas.hoverStart === modelData.id
                    // Edit on the chart (16 S83): the values take a click while stopped.
                    editable: !!_lane.canvas.editor && !_lane.canvas.editor.running
                    valueOpen: _lane.canvas.valueOpen
                }
            }

            // The found control's path, outlined (16 S105), above everything else
            // in the lane.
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
            renderType: Text.QtRendering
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
}
