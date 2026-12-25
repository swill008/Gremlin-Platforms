// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_text.js" as Sizes

// A gate that several paths pass, drawn once (16 S70-S73, S75, S102, S107,
// S109; the central box, D-6): one dashed box per Mode, Claim or Pause gate
// with a numbered point on each side for every path, nothing drawn inside and
// no line through it. On top its title, the state most paths have and how many
// paths have it (chart_json's words); a path that differs shows its own words
// ("4 · not active") in place of its number. A Mode or Claim central box is
// selected and moved like any box (16 S72, question 37 a): selected, its frame
// is drawn in the selection colour. Read-only: nothing inside it is edited and
// it takes no connection (16 S72). Lights: a lit path's points are green,
// the path that was stopped here shows red on its left point with the reason in
// place of its number and grey on its right one (16 S109); hover lights one
// path's points in the selection colour. Below 60% zoom only the title stays,
// in its place, with the points (16 S102).
Item {
    id: _gate
    // Named by its mode (chart_json's gate `mode`, an index into `modes`), kind and device.
    objectName: "flowCentralGate:" + (gate ? gate.mode + ":" + gate.kind + ":" + (gate.device || "") : "")

    // flow_central.js gatesOf(): chart_json's gate with x, y, w, h and rows.
    property var gate: null
    // chart_json's `layout`: its `text` is Options › Text Size's sizes (G10, flow_text.js).
    property var layout: null
    // The canvas zoom: the title keeps a readable size on screen below 60%.
    property real zoom: 1
    // Below 60% zoom (16 S102).
    property bool chip: false
    // The path the pointer is on (the control box, a point or a piece), or "".
    property string hoverStart: ""
    // Selected like a box (16 S72, question 37 a): the canvas's selection holds
    // "central/<id>".
    property bool selected: false
    // flow_lights.js gateLit / gateText for this gate's kind: function(start) -> bool
    // / string. Called inside a binding, so a new record redraws the points.
    property var lit: function(start) { return false }
    property var note: function(start) { return "" }
    // The part of the world in view: the frame, a Shape, is shown only where it
    // meets it (flow_cull.js meets(), 01 S223).
    property var window: undefined

    readonly property var rows: gate ? gate.rows : []
    readonly property bool _muted: !!gate && !!gate.state && gate.state.state === "not active"
    readonly property string kind: gate ? gate.kind : ""
    readonly property string shortTitle: kind === "mode" ? qsTr("Mode") : kind === "claim" ? qsTr("Claim")
                                       : kind === "pause" ? qsTr("Pause") : ""

    x: gate ? gate.x : 0
    y: gate ? gate.y : 0
    width: gate ? gate.w : 0
    height: gate ? gate.h : 0

    Shape {
        objectName: "flowCentralFrame"
        anchors.fill: parent
        visible: _gate.window === undefined || Cull.meets(_gate.window, { x: _gate.x, y: _gate.y, w: _gate.width, h: _gate.height })
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: _gate.selected ? 2 : 1
            strokeColor: _gate.selected ? Style.accent : Style.lineStrong
            strokeStyle: ShapePath.DashLine
            dashPattern: [4, 3]
            fillColor: Style.bgWell
            PathRectangle {
                x: 0.5; y: 0.5
                width: _gate.width - 1
                height: _gate.height - 1
                radius: 12
            }
        }
    }

    // The three lines on top (D-7): title, the state most paths have, the count.
    // Below 60% the title is laid out once at 10 px and its own scale draws it 10 px on screen
    // (L20), whole on one line however narrow the box is drawn (47 a: a chip is never cut).
    Text {
        id: _title
        objectName: "flowCentralTitle"
        readonly property real unzoom: _gate.chip ? Math.max(0.01, _gate.zoom) : 1
        x: 10
        y: 6
        width: _gate.chip ? implicitWidth : parent.width - 20
        scale: 1 / unzoom
        transformOrigin: Item.TopLeft
        text: _gate.chip ? _gate.shortTitle : (_gate.gate ? _gate.gate.title : "")
        color: _gate._muted ? Style.fgSoft : Style.fgStrong
        font.bold: true
        font.pixelSize: _gate.chip ? 10 : Sizes.size(_gate.layout, "title")
        renderType: Text.QtRendering
        elide: _gate.chip ? Text.ElideNone : Text.ElideRight
    }

    // The state ("claimed: VKBsim Gladiator EVO R") and the count are small notes (G10: the
    // Small Notes size, 11 at the default), each under the line before. The state wraps to the
    // box's drawn width on up to two rows (L24, 16 S371; the canvas tells the editor its rows as
    // `central/<id>`, chart_json's `head_rows`), a longer one ending in "…".
    Text {
        id: _state
        objectName: "flowCentralState"
        visible: !_gate.chip
        x: 10
        y: _title.y + Sizes.titleH(_gate.layout) + 1
        width: parent.width - 20
        text: _gate.gate && _gate.gate.state ? _gate.gate.state.text : ""
        color: _gate._muted ? Style.fgMuted : Style.fgSoft
        font.pixelSize: Sizes.px(_gate.layout, "note", 11)
        renderType: Text.QtRendering
        wrapMode: Text.Wrap
        maximumLineCount: 2
        elide: Text.ElideRight
    }

    Text {
        objectName: "flowCentralCount"
        visible: !_gate.chip
        x: 10
        y: _state.y + Math.ceil(Sizes.px(_gate.layout, "note", 14)) * Math.max(1, _state.lineCount) + 2
        width: parent.width - 20
        text: _gate.gate ? (_gate.gate.count || "") : ""
        color: Style.fgMuted
        font.pixelSize: Sizes.px(_gate.layout, "note", 11)
        renderType: Text.QtRendering
        elide: Text.ElideRight
    }

    Repeater {
        model: _gate.rows
        delegate: Item {
            id: _row
            required property var modelData
            readonly property string start: modelData.start
            readonly property string said: _gate.note(start)
            readonly property bool isLit: _gate.lit(start)
            readonly property bool hovered: _gate.hoverStart === start
            // The words beside the left point: the reason while lit (the path's
            // own words replace its number), else the path's words when it differs.
            readonly property string words: said !== "" ? modelData.number + " · " + said : (modelData.label || "")
            readonly property color leftInk: said !== "" ? Style.danger : isLit ? Style.okBright
                                           : hovered ? Style.accent : Style.lineStrong
            readonly property color rightInk: said !== "" ? Style.lineStrong : isLit ? Style.okBright
                                            : hovered ? Style.accent : Style.lineStrong
            // Each point where chart_json puts it (the row's `left` and `right`, from the box's
            // chart place): the lines start and end there, so a resized box's points, spread
            // along its new height by the layout, are drawn where its lines meet them (LG7); a
            // move drag carries them with the box.
            readonly property real leftX: modelData.left.x - _gate.gate.x
            readonly property real rightX: modelData.right ? modelData.right.x - _gate.gate.x : _gate.width
            x: 0
            y: modelData.left.y - _gate.gate.y
            width: _gate.width
            height: 0

            Rectangle {
                objectName: "flowCentralPoint:" + _row.start + ":" + _gate.kind + ":left"
                visible: !_gate.chip
                x: _row.leftX - 4; y: -4; width: 8; height: 8; radius: 4
                color: _row.leftInk
            }
            Rectangle {
                objectName: "flowCentralPoint:" + _row.start + ":" + _gate.kind + ":right"
                visible: !_gate.chip
                x: _row.rightX - 4; y: -4; width: 8; height: 8; radius: 4
                color: _row.rightInk
            }
            Text {
                objectName: "flowCentralNumber:" + _row.start + ":" + _gate.kind + ":left"
                visible: !_gate.chip && _row.words === ""
                x: 8
                y: -height / 2
                text: String(_row.modelData.number)
                color: _row.hovered ? Style.accent : Style.fgSoft
                font.pixelSize: Sizes.size(_gate.layout, "label")
                renderType: Text.QtRendering
            }
            Text {
                objectName: "flowCentralWords:" + _row.start + ":" + _gate.kind
                visible: !_gate.chip && _row.words !== ""
                x: 8
                y: -height / 2
                width: _gate.width - 16 - 14
                text: _row.words
                color: _row.said !== "" ? Style.dangerText : _gate._muted ? Style.fgMuted : Style.fg
                font.pixelSize: Sizes.size(_gate.layout, "label")
                renderType: Text.QtRendering
                elide: Text.ElideRight
            }
            Text {
                objectName: "flowCentralNumber:" + _row.start + ":" + _gate.kind + ":right"
                visible: !_gate.chip
                x: _row.rightX - 8 - implicitWidth
                y: -height / 2
                text: String(_row.modelData.number)
                color: _row.said !== "" ? Style.fgMuted : _row.hovered ? Style.accent : Style.fgSoft
                font.pixelSize: Sizes.size(_gate.layout, "label")
                renderType: Text.QtRendering
            }
        }
    }
}
