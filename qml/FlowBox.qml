// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_hit.js" as Hit

// One box on the Binding Flow Editor's chart (16 S67, S68): a control's box (a
// start, or a picked control with no binding yet, 16 S63) or an action box.
// Drawn like the Device Mapping Editor's chips: dark, fully rounded, a light
// outline, the name on top and the settings line under it; below 60% zoom a
// chip with the title only, inside the same footprint (16 S102). Green, red
// and blue only for state: lit, stopped, selected (16 S68, S107, S109). Every
// word comes from chart_json and lights_json; the place is set by the lane.
Item {
    id: _box
    objectName: "flowBox:" + (node ? node.id : "")

    property var node: null
    property var layout: null
    property bool chip: false
    // The profile is paused: a box that keeps running then carries its mark (16 S75).
    property bool paused: false
    property bool selected: false
    // "", "lit" or "stop" (flow_lights.js boxState).
    property string light: ""
    property string note: ""
    property bool found: false
    property string foundText: ""
    // "", "ok" or "refused": a drag over this box (16 S79, S200).
    property string target: ""

    readonly property bool isBox: !!node && node.kind === "box"
    readonly property var control: node && !isBox ? node.binding.control : null
    readonly property string title: isBox ? node.box.name : (control ? control.device_name + " · " + control.label : "")
    readonly property string line: isBox ? (node.box.line || "") : ""
    readonly property string tag: control && control.treat_as ? control.treat_as : ""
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
        height: _box.chip ? parent.height * 0.6 : parent.height
        y: (parent.height - height) / 2
        radius: height / 2
        antialiasing: true
        color: _box.light === "stop" ? Style.dangerFill
             : _box.light === "lit" ? Style.okFillDeep
             : _box.isBox ? Style.bgCard : Style.bgRaised
        border.width: _box.selected || _box.found || _box.target !== "" ? 2 : 1
        border.color: _box.target === "refused" ? Style.danger
                    : _box.target === "ok" ? Style.accent
                    : _box.selected ? Style.accent
                    : _box.found ? Style.okBright
                    : _box.light === "stop" ? Style.danger
                    : _box.light === "lit" ? Style.okBright
                    : Style.lineStrong
    }

    Text {
        id: _title
        objectName: "flowBoxTitle"
        x: _body.radius * 0.6
        width: parent.width - 2 * x
        y: _box.chip ? (parent.height - height) / 2 : parent.height * 0.18
        text: _box.title
        color: Style.fgStrong
        font.bold: true
        font.pixelSize: 13
        elide: Text.ElideRight
        horizontalAlignment: _box.chip ? Text.AlignHCenter : Text.AlignLeft
    }

    Text {
        objectName: "flowBoxLine"
        visible: !_box.chip && (_box.line !== "" || _box.tag !== "")
        x: _title.x
        width: _title.width
        y: _title.y + _title.height + 2
        text: _box.tag !== "" ? _box.tag : _box.line
        color: Style.fgSoft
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
        objectName: "flowBoxRunsPaused"
        visible: !_box.chip && _box.paused && _box.isBox && !!_box.node.box.keeps_running_while_paused
        anchors.right: _mark.visible ? _mark.left : parent.right
        anchors.rightMargin: _mark.visible ? 4 : _body.radius * 0.5
        y: parent.height * 0.12
        text: "▶"
        font.family: Style.symbolFont
        font.pixelSize: 11
        color: Style.fgStrong
    }
    Text {
        objectName: "flowBoxShared"
        readonly property string shared: _box.isBox ? (_box.node.box.shared || "") : ""
        visible: !_box.chip && shared !== ""
        anchors.right: parent.right
        anchors.rightMargin: _body.radius * 0.5
        anchors.bottom: parent.bottom
        anchors.bottomMargin: parent.height * 0.12
        width: Math.min(implicitWidth, parent.width / 2)
        text: shared
        color: Style.fgMuted
        font.pixelSize: 9
        elide: Text.ElideRight
    }

    // The live words under the box: count, values, where it stopped.
    Text {
        objectName: "flowBoxNote"
        visible: _box.note !== ""
        y: parent.height + 2
        width: parent.width * 1.5
        text: _box.note
        color: _box.light === "stop" ? Style.dangerText : Style.okText
        font.pixelSize: 10
        wrapMode: Text.WordWrap
    }

    // "found: you pressed it" beside the found control's box (16 S105).
    Text {
        objectName: "flowBoxFound"
        visible: _box.found && _box.foundText !== ""
        x: parent.width + 6
        y: -height - 2
        text: _box.foundText
        color: Style.okText
        font.pixelSize: 11
        font.bold: true
    }
}
