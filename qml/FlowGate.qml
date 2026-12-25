// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_text.js" as Sizes

// One gate on a path (16 S70-S72, S75, S102): read-only and drawn dashed, the
// Mode gate, then the Claim gate, then (while the profile is paused) the Pause
// gate after the control's box; below 60% zoom they fold into one dashed chip,
// "Mode · Claim · Pause" (the gates the path has). Each gate is titled like a
// box: "Mode: <name>" (the path's mode), "Claim" or "Pause" on top, and its line
// under it, chart_json's (`gates`: "active", "claimed: T.16000M", "paused";
// contract 3.14). The note is lights_json's ("not run: …", 16 S109), under the
// gate that held the path: one line in the band under the row that flow_cull.js
// keeps for live words (NOTE_TOP, NOTE_H), as long as its words (never cut). A gate that several paths pass is drawn once by
// FlowCentralGate.qml instead; this one is a path's own.
Item {
    id: _gate
    objectName: "flowGate:" + (gate ? gate.start + "/" + gate.gate : "")

    // flow_cull.js gatesOf(): {start, gate, mode, text, state, names?, x, y, w,
    // legX}.
    property var gate: null
    property var layout: null
    property bool lit: false
    // Selected (D-16-MOVE-ANY): a gate is selected and moved like a box, never edited.
    property bool selected: false
    property string note: ""
    // The canvas zoom: a chip's words keep a readable size on screen (16 S102).
    property real zoom: 1
    // The part of the world in view, in chart places (null: none). A dashed
    // frame wholly outside it is not shown (flow_cull.js meets()).
    property var window: undefined

    readonly property bool folded: !!gate && gate.gate === "folded"
    readonly property string title: !gate || folded ? ""
                                   : gate.gate === "mode" ? qsTr("Mode: %1").arg(gate.mode || "")
                                   : gate.gate === "pause" ? qsTr("Pause") : qsTr("Claim")
    // The folded chip names the gates the path has, in their order.
    readonly property string shownText: folded ? (gate.names || []).map(function(n) {
        return n === "claim" ? qsTr("Claim") : n === "pause" ? qsTr("Pause") : qsTr("Mode")
    }).join(" · ") : (gate ? gate.text : "")
    readonly property bool _muted: !!gate && gate.state === "not active"
    // How far below the row's top FlowItems.qml draws this gate: a folded chip sits
    // in the middle of the two gates' row.
    readonly property real rowOffset: folded && layout ? layout.box.h * 0.2 : 0
    // The row's band under the boxes, in this gate's places.
    readonly property real _bandTop: layout ? layout.box.h - rowOffset : 0
    // How wide the live words are drawn (0: none), chart units from the gate's
    // left edge: flow_cull.js keeps a found frame and a loop clear of them.
    readonly property real wordsWidth: note !== "" ? _noteText.x + _noteText.contentWidth : 0

    width: gate ? gate.w : 0
    // Placed by FlowItems.qml; a folded chip sits in the middle of the two gates' row.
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
        font.pixelSize: Sizes.size(_gate.layout, "title")
        elide: Text.ElideRight
    }

    // The gate's line under the title, smaller only to fit; the folded chip's
    // words alone, about 10 px on screen at any zoom (16 S102), smaller only to fit the
    // chip (down to 6 px). A gate is made folded or not (flow_cull.js gatesOf()) and stays
    // so. Folded, the words are laid out once at 10 px and their own scale draws them on
    // screen (L20): a zoom step changes the scale and the place only, and lays them out again
    // only while they don't fit the chip even at 6 px (then they end in "…").
    Text {
        renderType: Text.QtRendering
        objectName: "flowGateText"
        readonly property real unzoom: _gate.folded ? Math.max(0.01, _gate.zoom) : 1
        // Folded: the chip's room on screen, and the share of 10 px the words are drawn at.
        readonly property real roomW: (parent.width - 8) * unzoom
        readonly property real fit: !_gate.folded ? 1
            : Math.max(0.6, Math.min(1, roomW / Math.max(1, implicitWidth),
                                     parent.height * unzoom / Math.max(1, implicitHeight)))
        x: _gate.folded ? 4 + (parent.width - 8 - width * scale) / 2 : _title.x
        width: !_gate.folded ? parent.width - 2 * x : implicitWidth * fit <= roomW ? implicitWidth : roomW / fit
        y: _gate.folded ? (parent.height - height * scale) / 2 : _title.y + _title.height + 2
        // A small note ("claimed: ..."): the Small Notes size (G10; 11 at the default).
        height: _gate.folded ? implicitHeight : Math.ceil(Sizes.px(_gate.layout, "note", 16))
        scale: fit / unzoom
        transformOrigin: Item.TopLeft
        text: _gate.shownText
        color: _gate._muted ? Style.fgMuted : _gate.folded ? Style.fg : Style.fgSoft
        font.pixelSize: _gate.folded ? 10 : Sizes.px(_gate.layout, "note", 11)
        fontSizeMode: _gate.folded ? Text.FixedSize : Text.HorizontalFit
        minimumPixelSize: 9
        verticalAlignment: _gate.folded ? Text.AlignTop : Text.AlignVCenter
        elide: Text.ElideRight
    }

    // Why the binding didn't run (16 S109): one line in the row's band.
    Text {
        renderType: Text.QtRendering
        id: _noteText
        objectName: "flowGateNote"
        visible: _gate.note !== ""
        x: 0
        y: _gate._bandTop + Cull.NOTE_TOP + 1
        height: Cull.NOTE_H - 2
        text: _gate.note
        color: Style.dangerText
        font.pixelSize: Sizes.size(_gate.layout, "note")
        fontSizeMode: Text.VerticalFit
        minimumPixelSize: 6
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.NoWrap
    }
}
