// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_world.js" as World
import "flow_values.js" as Values

// Every item of the Binding Flow Editor's chart, on one blank world plane with
// no mode bands (16 S69, S74, S338; D-16-NO-BANDS): one layer at the world's
// origin that draws each binding's control box, gates and boxes, the gates
// drawn once, each child mode's inherited chip and the leaders at their
// world points; an item can be moved anywhere. A control box names its mode
// with a tag when the profile has two or more modes (FlowModeTag.qml). Only
// what the canvas culled is made (16 S103): `made` is flow_cull.js visible()'s
// answer. A found control's path is outlined here (16 S105), over the lines,
// under the boxes and their mode tags. Every item is drawn at the canvas's
// movedPlace, so a drag (its own or a labelled frame's, 16 S342) draws it moved.
// With View › Show Only a Mode another mode's items are drawn faint, each whole
// (flow_world.js DIM_OPACITY), as the entry's `dim` says (D-16-MODE-DIM; Rust
// decides it, flow_cull.js hitAt() gives them no hits); the found outlines are
// not items and stay as they are. A frame takes no `dim` (FlowFrames.qml).
Item {
    id: _items
    objectName: "flowItems"

    // The FlowCanvas: state lookups (selection, lights, found, drag).
    property var canvas: null
    // chart_json's `modes`: a control box's line names its own mode's parent.
    property var modes: []
    property var made: Cull.nothingMade()
    property var layout: null
    property bool chips: false
    // The part of the world in view, in chart places: what is drawn with a Shape
    // shows only where it meets it (flow_cull.js meets()).
    property var window: null

    // A control's box words after its device (picture 03): "<mode>'s own" for a control box of
    // a mode that inherits from another (chart_json's `parent`); none in a top-level mode (L22).
    function ownLineOf(node) {
        return Values.ownWords(node, modes, qsTr("%1's own"))
    }

    Repeater {
        model: _items.made.chips
        delegate: FlowInheritedChip {
            // An item (D-16-MOVE-ANY): drawn at chart_json's place, moved by a drag.
            required property var modelData
            readonly property var place: _items.canvas ? _items.canvas.movedPlace(modelData.id, modelData.x, modelData.y)
                                                       : ({ x: modelData.x, y: modelData.y })
            visible: Cull.meets(_items.window, { x: x, y: y - Cull.TAG_ROOM, w: width, h: height + Cull.TAG_ROOM })
            opacity: World.opacityOf(modelData.dim)
            inherited: modelData.inherited
            chip: _items.chips
            selected: !!_items.canvas && _items.canvas.isBoxSelected(modelData.id)
            zoom: _items.canvas ? _items.canvas.zoom : 1
            x: place.x
            y: place.y
            // Three boxes wide; below 60% as wide as its words need, its row
            // holds nothing else (PF7 F4).
            width: !_items.layout ? 0
                   : _items.chips ? Math.max(_items.layout.box.w * 3, implicitWidth) : _items.layout.box.w * 3
            height: Math.max(implicitHeight, _items.layout ? _items.layout.box.h : 0)
        }
    }

    // The leaders (L1-L5, L15): each drawn where its boxes are drawn now, so a box a drag moves
    // takes its leaders with it (the canvas's lineOf(), flow_leaders.js).
    Repeater {
        model: _items.made.leaders
        delegate: FlowLeader {
            required property var modelData
            line: _items.canvas.lineOf(modelData)
            visible: line !== null
            opacity: World.opacityOf(modelData.dim)
            layout: _items.layout
            zoom: _items.canvas.zoom
            // A loop's uprights keep clear of the live words (flow_cull.js).
            pts: !line ? []
                 : line.loopBack ? Cull.loopClearOf(line.pts, _items.canvas.wordRects, _items.made, _items.canvas.lineLayout)
                 : line.pts
            selected: _items.canvas.isLeaderSelected(modelData.id)
            spine: _items.canvas.selectedSpine(modelData.id)
            hover: _items.canvas.hoverLeader === modelData.id
            lit: !loose && _items.canvas.connectionLight(modelData.id).lit
            value: loose ? "" : _items.canvas.connectionLight(modelData.id).value
            number: _items.canvas.numberOf(modelData)
            pointLabel: _items.canvas.pointLabelOf(modelData)
            shown: pts.length > 1 && Cull.meets(_items.window, Cull.lineBounds(pts))
            chip: _items.chips
        }
    }

    Repeater {
        model: _items.made.pieces
        delegate: FlowConnection {
            required property var modelData
            objectName: "flowRowLine:" + modelData.start + ":" + modelData.index
            layout: _items.layout
            opacity: World.opacityOf(modelData.dim)
            pts: _items.canvas.piecePts(modelData)
            // A piece into a gate the path is cut at is drawn as a loose leader (G3, 2.8).
            outline: modelData.cut ? "dashed" : ""
            selected: _items.canvas.hoverStart === modelData.start
            lit: modelData.prev === "" ? _items.canvas.boxLight(modelData.start) !== ""
                                       : _items.canvas.centralLit(modelData.start, modelData.prev)
            shown: Cull.meets(_items.window, Cull.lineBounds(pts))
            chip: _items.chips
        }
    }

    // The gates drawn once, every mode's (chart_json's one `central` list).
    Repeater {
        model: _items.made.central
        delegate: FlowCentralGate {
            required property var modelData
            gate: modelData
            layout: _items.layout
            opacity: World.opacityOf(modelData.dim)
            // A central box is an item (16 S72, question 37 a): selected and moved as a box is,
            // by its id "central/<id>"; its Pause box follows its Claim box. Drawn where the
            // pointer takes it by the canvas's movedPlace, as every item here (FRAMES hook,
            // pf9/frames, 16 S342), so a frame's drag would carry it on screen if Rust's `inside`
            // listed it.
            readonly property string itemId: "central/" + modelData.id
            readonly property var place: _items.canvas.movedPlace(itemId, modelData.x, modelData.y)
            selected: modelData.kind !== "pause" && _items.canvas.isBoxSelected(itemId)
            x: place.x
            y: place.y
            chip: _items.chips
            zoom: _items.canvas.zoom
            window: _items.window
            hoverStart: _items.canvas.hoverStart
            lit: function(start) { return _items.canvas.centralLit(start, modelData.kind) }
            note: function(start) { return _items.canvas.centralNote(start, modelData.kind) }
        }
    }

    // The found control's paths, outlined (16 S105): over the lines and the
    // gates drawn once, under the paths' own gates and boxes (which the frame
    // goes round), so a control box's mode tag is drawn over the frame's top
    // edge (flow_cull.js TAG_ROOM).
    Repeater {
        model: _items.canvas ? _items.canvas.foundPaths : []
        delegate: Item {
            id: _found
            required property var modelData
            readonly property real unit: 1 / Math.max(0.01, _items.canvas.zoom)
            objectName: "flowFoundPath:" + modelData.start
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
                border.width: Cull.foundEdge(_items.canvas.zoom)
            }
        }
    }

    Repeater {
        model: _items.made.gates
        delegate: FlowGate {
            required property var modelData
            gate: modelData
            opacity: World.opacityOf(modelData.dim)
            layout: _items.layout
            zoom: _items.canvas.zoom
            window: _items.window
            // An item (D-16-MOVE-ANY): selected and moved by a drag like a box.
            readonly property var place: _items.canvas.movedPlace(modelData.id, modelData.x, modelData.y)
            x: place.x
            y: place.y + rowOffset
            selected: modelData.ids.some(function(id) { return _items.canvas.isBoxSelected(id) })
            lit: _items.canvas.gateLit(modelData.start, modelData.gate)
            note: _items.canvas.gateNote(modelData.start, modelData.gate)
            // A chip's width, the canvas's: its lines end at its edges (LG6).
            chipWidth: _items.canvas.gateChipWidthOf(modelData)
            onWordsWidthChanged: _items.canvas.setWords(modelData.start + "/" + modelData.gate, wordsWidth)
            Component.onCompleted: _items.canvas.setWords(modelData.start + "/" + modelData.gate, wordsWidth)
        }
    }

    Repeater {
        model: _items.made.nodes
        delegate: FlowBox {
            required property var modelData
            node: modelData
            // A control box, a free or pending one, or a box (D-16-MODE-DIM).
            opacity: World.opacityOf(modelData.dim)
            layout: _items.layout
            // The drawn leaders: a point's name keeps off the line leaving it (G6).
            connections: _items.canvas.leaderLines
            chip: _items.chips
            // A chip's width, the canvas's: its lines end at its edges (LG6).
            chipWidth: _items.canvas.chipWidthOf(modelData)
            paused: _items.canvas.paused
            // FRAMES hook (pf9/frames, 16 S342): the canvas's movedPlace, so a frame's drag
            // carries the box on screen too, as it does the gates and the chips.
            readonly property var place: _items.canvas.movedPlace(modelData.id, modelData.x, modelData.y)
            x: place.x
            y: place.y
            selected: _items.canvas.isBoxSelected(modelData.id)
            light: _items.canvas.boxLight(modelData.id)
            note: _items.canvas.boxNote(modelData.id)
            found: _items.canvas.isFound(modelData.id)
            target: _items.canvas.targetOf(modelData.id)
            zoom: _items.canvas.zoom
            ownLine: _items.ownLineOf(modelData)
            onWordsWidthChanged: _items.canvas.setWords(modelData.id, wordsWidth)
            Component.onCompleted: _items.canvas.setWords(modelData.id, wordsWidth)
            pathHover: _items.canvas.hoverStart === modelData.id
            // Edit on the chart (16 S83): the values take a click while stopped.
            editable: !!_items.canvas.editor && !_items.canvas.editor.running
            valueOpen: _items.canvas.valueOpen
        }
    }
}
