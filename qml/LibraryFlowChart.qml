// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style
import "flow_leaders.js" as Leaders
import "flow_hit.js" as Hit

// How it flows (16 S163, S165, S166; contract B 3.4, B-Q2 a): a flow's boxes and connections
// drawn with the Binding Flow Editor's own pieces (FlowBox, FlowConnection; a Wait box's loop
// back as the editor draws it), for looking only: nothing here takes a press, a drag or a key,
// so nothing can be moved, selected or connected. Every open end is a hollow circle with the
// words "open end" and its number badge; a box with a note has its number badge; the notes are
// the numbered list beside the chart. The chart is the details' `chart` JSON (every place in
// chart units, laid out by the editor's one layout rule in Rust); it is scaled down to the width
// it is given, never up, unless `fillWidth` is set: then it is scaled to fill that width in its
// own shape (the Action Library window's details, 16 S163; up to three times, so a one-box flow
// is not drawn huge). `plainBox` (a Plain action, S166) draws only that box with its points.
Item {
    id: _chart
    objectName: "libraryFlowChart"

    // The details' `chart` ({layout, size, boxes, connections, openEnds, notes}) or null.
    property var chart: null
    // The details' `plainBox` ({name, points}) or null: the box alone, no chart (S166).
    property var plainBox: null
    // True scales the drawing up as well as down, to fill the width (the details' How it flows).
    property bool fillWidth: false
    // The size of the notes' text.
    property int textPx: Style.dp(12)

    readonly property var shown: chart ? chart : _ofPlainBox(plainBox)
    readonly property var layout: shown && shown.layout ? shown.layout : { box: { w: 160, h: 56 } }
    readonly property var size: shown && shown.size ? shown.size : { w: 0, h: 0 }
    readonly property var boxes: shown ? (shown.boxes || []) : []
    readonly property var connections: shown ? (shown.connections || []) : []
    readonly property var openEnds: shown ? (shown.openEnds || []) : []
    readonly property var notes: shown ? (shown.notes || []) : []
    // Never drawn larger than the chart's own units, unless it fills the width.
    readonly property real fit: size.w > 0 ? Math.min(fillWidth ? 3 : 1, width / size.w) : 1

    implicitHeight: _flow.implicitHeight
    implicitWidth: size.w

    // A number badge: a small filled circle with its number.
    component LibraryChartBadge: Rectangle {
        property int number: 0
        objectName: "libraryChartBadge"
        width: Style.dp(16)
        height: width
        radius: width / 2
        color: Style.accent
        Label {
            anchors.centerIn: parent
            text: String(parent.number)
            font.pixelSize: Style.dp(10)
            font.bold: true
            color: Style.background
        }
    }

    function _ofPlainBox(b) {
        if (!b)
            return null
        var points = []
        var list = b.points || []
        for (var i = 0; i < list.length; i++)
            points.push({ name: String(list[i].name), label: String(list[i].label || ""),
                          number_shown: false })
        return { layout: { box: { w: 160, h: 56 } }, size: { w: 160, h: 56 },
                 boxes: [{ id: "plain", kind: "box", x: 0, y: 0,
                           box: { name: String(b.name), line: "", points: points } }],
                 connections: [], openEnds: [], notes: [] }
    }

    function _boxById(id) {
        for (var i = 0; i < boxes.length; i++) {
            if (boxes[i].id === id)
                return boxes[i]
        }
        return null
    }

    // The order number shown on a point with two or more connections (16 S81).
    function _number(c) {
        return c.number !== undefined && c.number !== null ? String(c.number) : ""
    }

    readonly property var _lines: {
        var out = []
        for (var i = 0; i < connections.length; i++) {
            var c = connections[i]
            var from = _boxById(c.from), to = _boxById(c.to)
            if (from && to)
                out.push({ c: c, pts: Leaders.pathOf(c, from, to, layout) })
        }
        return out
    }

    // An open end's circle sits in its start's place; its line runs into its box.
    readonly property real _r: layout.box.h / 4
    function _endCentre(end) {
        return { x: end.x + layout.box.w - _r, y: end.y + layout.box.h / 2 }
    }
    readonly property var _endLines: {
        var out = []
        for (var i = 0; i < openEnds.length; i++) {
            var to = _boxById(openEnds[i].to)
            if (!to)
                continue
            var p = _endCentre(openEnds[i])
            var q = Hit.inPoint(to, layout)
            var a = { x: p.x + _r, y: p.y }
            out.push({ id: "end" + openEnds[i].n,
                       pts: Math.abs(a.y - q.y) < 1 ? [a, q]
                            : [a, { x: (a.x + q.x) / 2, y: a.y }, { x: (a.x + q.x) / 2, y: q.y }, q] })
        }
        return out
    }

    Flow {
        id: _flow
        width: _chart.width
        spacing: Style.dp(12)

        // The drawing, scaled to the width given.
        Item {
            objectName: "libraryFlowChartDrawing"
            width: _chart.size.w * _chart.fit
            height: _chart.size.h * _chart.fit

            Item {
                id: _units
                width: _chart.size.w
                height: _chart.size.h
                scale: _chart.fit
                transformOrigin: Item.TopLeft

                Repeater {
                    model: _chart._lines
                    delegate: FlowConnection {
                        required property var modelData
                        connectionId: String(modelData.c.id)
                        pts: modelData.pts
                        loopBack: !!modelData.c.loop_back
                        number: _chart._number(modelData.c)
                    }
                }
                Repeater {
                    model: _chart._endLines
                    delegate: FlowConnection {
                        required property var modelData
                        connectionId: modelData.id
                        pts: modelData.pts
                    }
                }
                Repeater {
                    model: _chart.boxes
                    delegate: FlowBox {
                        required property var modelData
                        node: modelData
                        layout: _chart.layout
                        x: modelData.x
                        y: modelData.y
                        LibraryChartBadge {
                            visible: _chart.chart !== null && modelData.badge !== undefined
                            number: modelData.badge !== undefined ? modelData.badge : 0
                            x: -width / 3
                            y: -height / 3
                        }
                    }
                }
                Repeater {
                    model: _chart.openEnds
                    delegate: Item {
                        id: _end
                        required property var modelData
                        objectName: "libraryOpenEnd:" + modelData.n
                        readonly property var centre: _chart._endCentre(modelData)
                        x: modelData.x
                        y: modelData.y
                        width: _chart.layout.box.w
                        height: _chart.layout.box.h
                        Rectangle {
                            objectName: "libraryOpenEndCircle"
                            x: _end.centre.x - _end.x - _chart._r
                            y: _end.centre.y - _end.y - _chart._r
                            width: 2 * _chart._r
                            height: width
                            radius: width / 2
                            color: Style.clear
                            border.color: Style.lineStrong
                            border.width: 2
                            LibraryChartBadge {
                                visible: _end.modelData.badge !== undefined
                                number: _end.modelData.badge !== undefined ? _end.modelData.badge : 0
                                x: -width / 2
                                y: -height / 2
                            }
                        }
                        Label {
                            objectName: "libraryOpenEndWords"
                            anchors.right: parent.right
                            anchors.rightMargin: 2 * _chart._r + Style.dp(6)
                            anchors.verticalCenter: parent.verticalCenter
                            text: "open end"
                            font.pixelSize: Style.dp(11)
                            color: Style.fgMuted
                        }
                    }
                }
            }
        }

        // The badges explained, in order (16 S163).
        Column {
            objectName: "libraryFlowNotes"
            visible: _chart.notes.length > 0
            spacing: Style.dp(4)
            Repeater {
                model: _chart.notes
                delegate: Row {
                    required property var modelData
                    spacing: Style.dp(6)
                    LibraryChartBadge { number: modelData.badge }
                    Label {
                        objectName: "libraryFlowNote"
                        text: String(modelData.text)
                        wrapMode: Text.Wrap
                        width: Math.min(implicitWidth, Math.max(Style.dp(120), _chart.width - Style.dp(40)))
                        font.pixelSize: _chart.textPx
                        color: Style.fg
                    }
                }
            }
        }
    }
}
