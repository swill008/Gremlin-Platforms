// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style
import "flow_leaders.js" as Leaders

// One leader on the Binding Flow Editor's chart (16 S68, S78-S81; to-do 272 L1-L5, L15): the
// line flow_leaders.js lineOf() draws, in its own look (chart_json's `style`, contract 2.4):
// weight, colour ("" = the theme's line colour), outline solid, dashed or dotted, and an
// arrowhead None, Solid or Hollow at each end. A loose leader (a free end) is drawn dashed and
// dimmer with an open ring at each free end and is never lit (L6, L7). Hover draws it brighter;
// selected it is green with a handle at each end and on each spine (the selected spine filled).
// The marks (the order number, a Wait box's loop mark and note, a lit axis value) are
// FlowConnection.qml's. Also the line a draw drag shows (`preview`), red over a refused target.
// Drawn faint for View › Show Only a Mode by FlowItems.qml (its opacity, D-16-MODE-DIM).
Item {
    id: _leader
    objectName: "flowLeader:" + leaderId

    // flow_leaders.js lineOf()'s answer: {id, l, a, b, spines, segs, pts, loose, faint, loopBack}.
    property var line: null
    readonly property string leaderId: line ? line.id : ""
    // chart_json's `layout` (FlowConnection's marks read its text sizes).
    property var layout: null
    property real zoom: 1
    // The drawn points; a loop's uprights moved clear of the live words (flow_cull.js).
    property var pts: line ? line.pts : []
    property bool selected: false
    // The selected spine's index on this leader, or -1.
    property int spine: -1
    property bool hover: false
    property bool lit: false
    property string value: ""
    property string number: ""
    property string pointLabel: ""
    property bool shown: true
    property bool chip: false
    property bool preview: false
    property bool refused: false

    readonly property var look: Leaders.styleOf(line ? line.l : null)
    readonly property bool loose: !!line && line.loose && !preview
    readonly property color _base: look.color !== "" ? look.color : Style.fgSoft
    readonly property color ink: refused ? Style.danger
                               : selected ? Style.ok
                               : lit && !loose ? Style.okBright
                               : preview ? Style.fg
                               : hover ? Qt.lighter(_base, 1.45)
                               : _base
    // About as wide on screen at any zoom: a handle and its reach (flow_leaders.js HANDLE_PX).
    readonly property real unit: 1 / Math.max(0.01, zoom)
    readonly property real _headSize: 4 + look.weight / 10 * 2

    // A loose leader is drawn dimmer (L7).
    Item {
        id: _body
        objectName: "flowLeaderBody"
        opacity: _leader.loose ? 0.6 : 1

        FlowConnection {
            id: _line
            objectName: "flowConnection:" + _leader.leaderId
            connectionId: _leader.leaderId
            layout: _leader.layout
            pts: _leader.pts
            loopBack: !!_leader.line && _leader.line.loopBack
            lit: _leader.lit && !_leader.loose
            number: _leader.number
            value: _leader.value
            pointLabel: _leader.pointLabel
            shown: _leader.shown
            chip: _leader.chip
            colour: _leader.ink
            weight: _leader.look.weight
            outline: _leader.loose && _leader.look.outline === "solid" ? "dashed" : _leader.look.outline
        }

        // The arrowheads (L4): Solid filled, Hollow drawn round, at the output end (start) and the
        // input end.
        Repeater {
            model: _leader.shown ? [{ at: "start", kind: _leader.look.head_start }, { at: "end", kind: _leader.look.head_end }] : []
            delegate: Shape {
                id: _head
                required property var modelData
                readonly property var tri: Leaders.headOf(_leader.pts, modelData.at === "start", _leader._headSize)
                objectName: "flowLeaderHead:" + modelData.at
                visible: modelData.kind !== "none" && tri.length === 3
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: _leader.ink
                    strokeWidth: Math.max(0.8, _leader.look.weight / 10)
                    fillColor: _head.modelData.kind === "solid" ? _leader.ink : "transparent"
                    joinStyle: ShapePath.MiterJoin
                    PathPolyline {
                        path: _head.tri.length === 3
                              ? [Qt.point(_head.tri[0].x, _head.tri[0].y), Qt.point(_head.tri[1].x, _head.tri[1].y),
                                 Qt.point(_head.tri[2].x, _head.tri[2].y), Qt.point(_head.tri[0].x, _head.tri[0].y)]
                              : []
                    }
                }
            }
        }

        // An open ring at each free end (L2, L7).
        Repeater {
            model: !_leader.line || _leader.preview ? []
                   : [{ end: "output", p: _leader.line.fromBox === "" ? _leader.line.a : null },
                      { end: "input", p: _leader.line.toBox === "" ? _leader.line.b : null }]
            delegate: Rectangle {
                required property var modelData
                objectName: "flowLeaderRing:" + modelData.end
                visible: !!modelData.p
                x: modelData.p ? modelData.p.x - width / 2 : 0
                y: modelData.p ? modelData.p.y - height / 2 : 0
                width: Leaders.RING_R * 2
                height: width
                radius: width / 2
                color: "transparent"
                border.color: _leader.ink
                border.width: Math.max(1, _leader.look.weight / 10)
            }
        }

        // A selected leader's handles (L15): its two ends and its spines, about 7 px on screen.
        Repeater {
            model: !_leader.selected || !_leader.line ? []
                   : [{ kind: "end", name: "output", p: _leader.line.a }, { kind: "end", name: "input", p: _leader.line.b }]
                     .concat(_leader.line.spines.map(function(s, i) { return { kind: "spine", name: String(i), p: s } }))
            delegate: Rectangle {
                required property var modelData
                readonly property bool chosen: modelData.kind === "spine" && Number(modelData.name) === _leader.spine
                objectName: "flowLeaderHandle:" + modelData.kind + ":" + modelData.name
                x: modelData.p.x - width / 2
                y: modelData.p.y - height / 2
                width: 7 * _leader.unit
                height: width
                radius: modelData.kind === "spine" ? width / 2 : 1 * _leader.unit
                color: modelData.kind === "end" || chosen ? Style.ok : Style.bgWell
                border.color: Style.ok
                border.width: 1.5 * _leader.unit
            }
        }
    }
}
