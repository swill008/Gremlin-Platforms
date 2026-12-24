// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style

// One gate on a path (16 S70-S72, S75, S102): read-only and drawn dashed, the
// Mode gate then the Claim gate after the control's box; below 60% zoom the two
// fold into one dashed "Mode · Claim" chip. The words are chart_json's
// (`gates`) and lights_json's ("not run: …", 16 S109). While the profile is
// paused (chart_json's `gates.pause`) a Pause gate is drawn under the last gate
// of the path (16 S75).
Item {
    id: _gate
    objectName: "flowGate:" + (gate ? gate.start + "/" + gate.gate : "")

    // flow_cull.js gatesOf(): {start, gate, text, state, x, y, w, claim?}.
    property var gate: null
    property var layout: null
    property bool lit: false
    property string note: ""
    // This gate carries the path's Pause gate under it.
    property bool paused: false

    readonly property bool folded: !!gate && gate.gate === "folded"
    readonly property string shownText: folded ? (gate.claim ? qsTr("Mode · Claim") : qsTr("Mode")) : (gate ? gate.text : "")

    width: gate ? gate.w : 0
    // Placed by the lane; a folded chip sits in the middle of the two gates' row.
    height: layout ? (folded ? layout.box.h * 0.6 : layout.box.h) : 0

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: 1
            strokeColor: _gate.note !== "" ? Style.danger : _gate.lit ? Style.okBright : Style.lineStrong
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

    Text {
        objectName: "flowGateText"
        x: 8
        width: parent.width - 16
        anchors.verticalCenter: parent.verticalCenter
        text: _gate.shownText
        color: _gate.gate && _gate.gate.state === "not active" ? Style.fgMuted : Style.fg
        font.pixelSize: 11
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        horizontalAlignment: _gate.folded ? Text.AlignHCenter : Text.AlignLeft
    }

    Text {
        objectName: "flowGateNote"
        visible: _gate.note !== ""
        y: parent.height + 2
        width: parent.width
        text: _gate.note
        color: Style.dangerText
        font.pixelSize: 10
        wrapMode: Text.WordWrap
    }

    // The Pause gate (16 S75): only while the profile is paused.
    Item {
        objectName: "flowGatePause"
        visible: _gate.paused
        y: parent.height + (_gate.note !== "" ? 16 : 4)
        width: parent.width
        height: 18
        Shape {
            anchors.fill: parent
            ShapePath {
                strokeWidth: 1
                strokeColor: Style.lineStrong
                strokeStyle: ShapePath.DashLine
                dashPattern: [4, 3]
                fillColor: Style.bgWell
                PathRectangle { x: 0.5; y: 0.5; width: _gate.width - 1; height: 17; radius: 4 }
            }
        }
        Text {
            anchors.centerIn: parent
            text: qsTr("Pause")
            color: Style.fg
            font.pixelSize: 10
        }
    }
}
