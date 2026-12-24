// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_hit.js" as Hit

// One box on the Binding Flow Editor's chart (16 S67, S68): a control's box (a
// start, or a picked control with no binding yet, 16 S63) or an action box.
// Drawn like the Device Mapping Editor's chips: dark, fully rounded, a light
// outline, the name on top and the settings line under it; below 60% zoom a
// chip with the title only, inside the same footprint, its words kept readable
// on screen (16 S102). Green, red and blue only for state: lit, stopped,
// selected (16 S68, S107, S109); a lit control's box and a lit output box are
// solid bright green with dark text, so the two ends of the path stand out,
// and a lit box between them is green (D-16-LIGHTS-PER-CONTROL). The words
// come from chart_json and lights_json, but a control's box line, which the
// lane gives ("your control", "Combat's own"; picture 03); the place is set by
// the lane, which also draws the found outline round the path (16 S105).
Item {
    id: _box
    objectName: "flowBox:" + (node ? node.id : "")

    property var node: null
    property var layout: null
    property bool chip: false
    // The profile is paused: a box that keeps running then carries its mark (16 S75).
    property bool paused: false
    property bool selected: false
    // "", "lit", "output" or "stop" (flow_lights.js boxState).
    property string light: ""
    property string note: ""
    property bool found: false
    // "", "ok" or "refused": a drag over this box (16 S79, S200).
    property string target: ""
    // The canvas zoom: a chip's title keeps a readable size on screen (16 S102).
    property real zoom: 1
    // A control's box line when it has no "as" tag (16 S67; picture 03).
    property string ownLine: ""

    readonly property bool isBox: !!node && node.kind === "box"
    readonly property var control: node && !isBox ? node.binding.control : null
    readonly property string title: isBox ? node.box.name : (control ? control.device_name + " · " + control.label : "")
    readonly property string line: isBox ? (node.box.line || "") : ownLine
    readonly property string tag: control && control.treat_as ? control.treat_as : ""
    readonly property bool _lit: light === "lit" || light === "output"
    // An end of a lit path: the control's own box or an output box (D-16-LIGHTS-PER-CONTROL).
    readonly property bool bright: light === "output" || (light === "lit" && !isBox)
    // The note says where a press stopped (16 S109): drawn in its red frame.
    readonly property bool _stopNote: note !== "" && light === "stop"
    // How wide the live words are drawn (0: none), chart units from the box's
    // left edge: flow_cull.js keeps a found frame and a loop clear of them.
    readonly property real wordsWidth: note === "" ? 0 : _stopNote ? _noteFrame.width : _note.contentWidth
    readonly property var points: {
        var pts = Hit.outPoints(node, layout)
        for (var i = 0; i < pts.length; i++) {
            pts[i].x -= node.x
            pts[i].y -= node.y
        }
        return pts
    }

    width: layout ? layout.box.w : 0
    height: layout ? layout.box.h : 0

    Rectangle {
        id: _body
        objectName: "flowBoxBody"
        x: 0
        width: parent.width
        height: parent.height
        y: 0
        radius: height / 2
        antialiasing: true
        color: _box.light === "stop" ? Style.dangerFill
             : _box.bright ? Style.okBright
             : _box._lit ? Style.okFill
             : _box.isBox ? Style.bgCard : Style.bgRaised
        border.width: _box.selected || _box.found || _box.target !== "" ? 2 : 1
        border.color: _box.target === "refused" ? Style.danger
                    : _box.target === "ok" ? Style.accent
                    : _box.selected ? Style.accent
                    : _box.found ? Style.okBright
                    : _box.light === "stop" ? Style.danger
                    : _box._lit ? Style.okBright
                    : Style.lineStrong
    }

    Text {
        renderType: Text.QtRendering
        id: _title
        objectName: "flowBoxTitle"
        visible: !_box.chip
        x: _body.radius * 0.6
        width: parent.width - 2 * x
        y: parent.height * 0.18
        text: _box.title
        color: _box.bright ? Style.okBrightText : Style.fgStrong
        font.bold: true
        font.pixelSize: 13
        elide: Text.ElideRight
    }

    // A chip's title (16 S102): about 10 px on screen at any zoom, on two lines
    // when it needs them, smaller only to fit the chip.
    Text {
        renderType: Text.QtRendering
        objectName: "flowBoxChipTitle"
        visible: _box.chip
        x: _title.x
        width: _title.width
        height: parent.height
        text: _box.title
        color: _box.bright ? Style.okBrightText : Style.fgStrong
        font.bold: true
        font.pixelSize: 10 / Math.max(0.01, _box.zoom)
        fontSizeMode: Text.Fit
        minimumPixelSize: 6 / Math.max(0.01, _box.zoom)
        wrapMode: Text.Wrap
        maximumLineCount: 2
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
        elide: Text.ElideRight
    }

    Text {
        renderType: Text.QtRendering
        objectName: "flowBoxLine"
        visible: !_box.chip && (_box.line !== "" || _box.tag !== "")
        x: _title.x
        width: _title.width
        y: _title.y + _title.height + 2
        text: _box.tag !== "" ? _box.tag : _box.line
        color: _box.bright ? Style.okBrightText : Style.fgSoft
        font.pixelSize: 11
        elide: Text.ElideRight
    }

    // The way in: the middle of the left edge (a control's box takes none).
    Rectangle {
        visible: _box.isBox
        width: 8; height: 8; radius: 4
        x: -4; y: parent.height / 2 - 4
        color: Style.fgMuted
        border.color: Style.lineStrong
    }

    Repeater {
        model: _box.points
        delegate: Item {
            id: _pt
            required property var modelData
            required property int index
            x: modelData.x
            y: modelData.y
            Rectangle {
                objectName: "flowPoint:" + _pt.modelData.name
                width: 8; height: 8; radius: 4
                x: -4; y: -4
                color: Style.fgMuted
                border.color: Style.lineStrong
            }
            // Named beside the point only on a box with two or more (16 S68).
            Text {
                renderType: Text.QtRendering
                objectName: "flowPointLabel:" + _pt.modelData.name
                visible: !_box.chip && Hit.pointLabelShown(_box.points, _pt.index)
                x: 8; y: -height / 2
                text: _pt.modelData.label
                color: Style.fgMuted
                font.pixelSize: 10
            }
        }
    }

    // The box's mark (warning or error) and the shared mark (16 S69, Rust's
    // word "shared").
    Text {
        renderType: Text.QtRendering
        id: _mark
        objectName: "flowBoxMark"
        readonly property var mark: _box.isBox ? (_box.node.box.mark || null) : null
        visible: !_box.chip && !!mark
        anchors.right: parent.right
        anchors.rightMargin: _body.radius * 0.5
        y: parent.height * 0.12
        text: "⚠"
        font.family: Style.symbolFont
        font.pixelSize: 12
        color: mark && mark.kind === "error" ? Style.danger : Style.warn
    }
    // While paused, the mark of a box that keeps running (16 S75): a sign
    // only, as the spec and glossary give it no words.
    Text {
        renderType: Text.QtRendering
        objectName: "flowBoxRunsPaused"
        visible: !_box.chip && _box.paused && _box.isBox && !!_box.node.box.keeps_running_while_paused
        anchors.right: _mark.visible ? _mark.left : parent.right
        anchors.rightMargin: _mark.visible ? 4 : _body.radius * 0.5
        y: parent.height * 0.12
        text: "▶"
        font.family: Style.symbolFont
        font.pixelSize: 11
        color: _box.bright ? Style.okBrightText : Style.fgStrong
    }
    Text {
        renderType: Text.QtRendering
        objectName: "flowBoxShared"
        readonly property string shared: _box.isBox ? (_box.node.box.shared || "") : ""
        visible: !_box.chip && shared !== ""
        anchors.right: parent.right
        anchors.rightMargin: _body.radius * 0.5
        anchors.bottom: parent.bottom
        anchors.bottomMargin: parent.height * 0.12
        width: Math.min(implicitWidth, parent.width / 2)
        text: shared
        color: _box.bright ? Style.okBrightText : Style.fgMuted
        font.pixelSize: 9
        elide: Text.ElideRight
    }

    // The live words under the box: count, where it stopped (16 S108, S109). One
    // line in the band flow_cull.js keeps for them (NOTE_TOP, NOTE_H), whatever
    // the font: the words shrink to fit it, never cut. Where a press stopped
    // they sit in a red frame as long as the words (picture 05).
    Rectangle {
        id: _noteFrame
        objectName: "flowBoxNoteFrame"
        visible: _box._stopNote
        y: parent.height + Cull.NOTE_TOP
        width: _note.contentWidth + 2 * _note.x
        height: Cull.NOTE_H
        radius: height / 2
        color: Style.dangerFill
        border.color: Style.danger
    }
    Text {
        renderType: Text.QtRendering
        id: _note
        objectName: "flowBoxNote"
        visible: _box.note !== ""
        x: _box._stopNote ? 7 : 0
        y: parent.height + Cull.NOTE_TOP + 1
        height: Cull.NOTE_H - 2
        text: _box.note
        color: _box._stopNote ? Style.fgStrong : Style.okText
        font.pixelSize: 10
        fontSizeMode: Text.VerticalFit
        minimumPixelSize: 6
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.NoWrap
    }
}
