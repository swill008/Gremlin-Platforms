// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style
import "flow_cull.js" as Cull

// One gate on a path (16 S70-S72, S75, S102): read-only and drawn dashed, the
// Mode gate then the Claim gate after the control's box; below 60% zoom the two
// fold into one dashed "Mode · Claim" chip. Each gate is titled like a box:
// "Mode: <name>" (the path's mode) or "Claim" on top, and its line under it,
// chart_json's (`gates`: "active", "claimed: T.16000M"; contract 3.14). The
// note is lights_json's ("not run: …", 16 S109), on the gate flow_cull.js
// gatesOf() gives it to (`words`). While the profile is paused (chart_json's
// `gates.pause`) a Pause gate is drawn under the last gate of the path (16
// S75), and that gate carries the note. The Pause gate and the note are one
// line in the band under the row that flow_cull.js keeps for live words
// (NOTE_TOP, NOTE_H), the note after the Pause gate, as long as its words
// (never cut).
Item {
    id: _gate
    objectName: "flowGate:" + (gate ? gate.start + "/" + gate.gate : "")

    // flow_cull.js gatesOf(): {start, gate, mode, text, state, pause, words, x,
    // y, w, claim?}.
    property var gate: null
    property var layout: null
    property bool lit: false
    // Selected (D-16-MOVE-ANY): a gate is selected and moved like a box, never edited.
    property bool selected: false
    property string note: ""
    // This gate carries the path's Pause gate under it.
    property bool paused: false
    // The canvas zoom: a chip's words keep a readable size on screen (16 S102).
    property real zoom: 1
    // The lane's window this gate is clipped to (flow_cull.js windows(), in the
    // lane's chart places; null: none of the lane is in view). A dashed frame
    // wholly outside it is not shown (flow_cull.js meets()).
    property var window: undefined

    readonly property bool folded: !!gate && gate.gate === "folded"
    readonly property string title: !gate || folded ? ""
                                   : gate.gate === "mode" ? qsTr("Mode: %1").arg(gate.mode || "") : qsTr("Claim")
    readonly property string shownText: folded ? (gate.claim ? qsTr("Mode · Claim") : qsTr("Mode")) : (gate ? gate.text : "")
    readonly property bool _muted: !!gate && gate.state === "not active"
    // How far below the row's top the lane draws this gate: a folded chip sits
    // in the middle of the two gates' row.
    readonly property real rowOffset: folded && layout ? layout.box.h * 0.2 : 0
    // The row's band under the boxes, in this gate's places.
    readonly property real _bandTop: layout ? layout.box.h - rowOffset : 0
    // How wide the live words are drawn (0: none), chart units from the gate's
    // left edge: flow_cull.js keeps a found frame and a loop clear of them.
    readonly property real wordsWidth: note !== "" ? _noteText.x + _noteText.contentWidth : paused ? _pause.width : 0

    width: gate ? gate.w : 0
    // Placed by the lane; a folded chip sits in the middle of the two gates' row.
    height: layout ? (folded ? layout.box.h * 0.6 : layout.box.h) : 0

    function _inView(dy, h) {
        return window === undefined || Cull.meets(window, { x: x, y: y + dy, w: width, h: h })
    }

    // The short line into the gate from the control's box or the gate before
    // it (flow_cull.js gatesOf() `legX`), so the gate is on a line whatever
    // the first box's place is (16 S68, S70, S71). Under the frame, as a
    // connection passes under it.
    Rectangle {
        objectName: "flowGateLeg"
        visible: !!_gate.gate && _gate.gate.legX !== undefined && _gate.gate.legX < _gate.gate.x
        x: !!_gate.gate && _gate.gate.legX !== undefined ? _gate.gate.legX - _gate.gate.x : 0
        width: -x
        height: Cull.LINE_W * 0.75
        y: _gate.height / 2 - height / 2
        color: _gate.lit ? Style.okBright : Style.fgSoft
    }

    Shape {
        objectName: "flowGateFrame"
        anchors.fill: parent
        visible: _gate._inView(0, _gate.height)
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: _gate.selected ? 2 : 1
            strokeColor: _gate.note !== "" ? Style.danger : _gate.selected ? Style.accent
                         : _gate.lit ? Style.okBright : Style.lineStrong
            strokeStyle: ShapePath.DashLine
            dashPattern: [4, 3]
            fillColor: _gate.lit ? Style.okFill : Style.bgWell
            PathRectangle {
                x: 0.5; y: 0.5
                width: _gate.width - 1
                height: _gate.height - 1
                radius: _gate.height / 4
            }
        }
    }

    // The title on top, as a box's name (16 S67, S70, S71).
    Text {
        renderType: Text.QtRendering
        id: _title
        objectName: "flowGateTitle"
        visible: !_gate.folded
        x: 10
        width: parent.width - 20
        y: parent.height * 0.18
        text: _gate.title
        color: _gate._muted ? Style.fgSoft : Style.fgStrong
        font.bold: true
        font.pixelSize: 13
        elide: Text.ElideRight
    }

    // The gate's line under the title, smaller only to fit; the folded chip's
    // words alone, about 10 px on screen at any zoom (16 S102). A gate is made
    // folded or not (flow_cull.js gatesOf()) and stays so.
    Text {
        renderType: Text.QtRendering
        objectName: "flowGateText"
        x: _gate.folded ? 4 : _title.x
        width: parent.width - 2 * x
        y: _gate.folded ? 0 : _title.y + _title.height + 2
        height: _gate.folded ? parent.height : 16
        text: _gate.shownText
        color: _gate._muted ? Style.fgMuted : _gate.folded ? Style.fg : Style.fgSoft
        font.pixelSize: _gate.folded ? 10 / Math.max(0.01, _gate.zoom) : 11
        fontSizeMode: _gate.folded ? Text.Fit : Text.HorizontalFit
        minimumPixelSize: _gate.folded ? 6 / Math.max(0.01, _gate.zoom) : 9
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        horizontalAlignment: _gate.folded ? Text.AlignHCenter : Text.AlignLeft
    }

    // The Pause gate (16 S75): only while the profile is paused, as wide as
    // its word.
    Item {
        id: _pause
        objectName: "flowGatePause"
        visible: _gate.paused
        y: _gate._bandTop + Cull.NOTE_TOP
        width: _pauseText.contentWidth + 12
        height: Cull.NOTE_H
        Shape {
            anchors.fill: parent
            visible: _gate._inView(parent.y, parent.height)
            ShapePath {
                strokeWidth: 1
                strokeColor: Style.lineStrong
                strokeStyle: ShapePath.DashLine
                dashPattern: [4, 3]
                fillColor: Style.bgWell
                PathRectangle { x: 0.5; y: 0.5; width: _pause.width - 1; height: _pause.height - 1; radius: 4 }
            }
        }
        Text {
            renderType: Text.QtRendering
            id: _pauseText
            objectName: "flowGatePauseText"
            x: 6
            y: 1
            height: parent.height - 2
            text: qsTr("Pause")
            color: Style.fg
            font.pixelSize: 10
            fontSizeMode: Text.VerticalFit
            minimumPixelSize: 6
            verticalAlignment: Text.AlignVCenter
        }
    }

    // Why the binding didn't run (16 S109): one line, after the Pause gate.
    Text {
        renderType: Text.QtRendering
        id: _noteText
        objectName: "flowGateNote"
        visible: _gate.note !== ""
        x: _gate.paused ? _pause.width + 4 : 0
        y: _gate._bandTop + Cull.NOTE_TOP + 1
        height: Cull.NOTE_H - 2
        text: _gate.note
        color: Style.dangerText
        font.pixelSize: 10
        fontSizeMode: Text.VerticalFit
        minimumPixelSize: 6
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.NoWrap
    }
}
