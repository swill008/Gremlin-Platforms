// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// What hovering a control row shows (16 S121, S118, S119): a small picture of
// each of the control's bindings' chart with its Mode and Claim gates, the
// whole path of each binding (the row folds long ones), the button **Edit in
// Flow Editor** and the line telling how else to open it. `hover` is the row's
// `hover` role, `{ bindings: [{ start, gates: { mode: {text, state}, claim?:
// {text, state}, pause }, boxes: [{ id, kind, name, place: {x, y} }],
// connections: [{ id, from, point, to, order }] }] }`, `paths` its `paths`
// role (`all` holds every path unfolded). Either may be the JSON text. The
// words are Rust's; this lays them out. The button emits editRequested (the
// tree runs the page's Edit in Flow Editor for the row); `hovered` is true
// while the pointer is over the picture, so the tree keeps it open.
Popup {
    id: _pic

    property var hover: null
    property var paths: null
    readonly property alias hovered: _over.hovered
    // The declared action the button runs (the page's <key>.row.editInFlow).
    property string editActionId: ""
    signal editRequested()

    // The chart's box size in chart units (core/flow_layout.rs BOX).
    readonly property real boxW: 160
    readonly property real boxH: 56
    readonly property real frameW: Style.dp(300)
    readonly property real frameH: Style.dp(86)

    function _obj(v) {
        if (v === null || v === undefined || v === "")
            return null
        return typeof v === "string" ? JSON.parse(v) : v
    }
    readonly property var bindings: (_obj(hover) || { bindings: [] }).bindings || []
    readonly property var allPaths: (_obj(paths) || { all: [] }).all || []

    parent: Overlay.overlay
    modal: false
    focus: false
    closePolicy: Popup.NoAutoClose
    padding: Style.dp(8)
    background: Rectangle {
        color: Style.bgRaised
        border.color: Style.line
        border.width: 1
        radius: Style.dp(4)
    }

    contentItem: ColumnLayout {
        spacing: Style.dp(6)
        HoverHandler { id: _over }

        // One chart picture per binding, with its gates under it.
        Repeater {
            model: _pic.bindings
            delegate: ColumnLayout {
                id: _one
                required property var modelData
                spacing: Style.dp(2)
                readonly property var boxes: modelData.boxes || []
                readonly property var places: {
                    var minX = 1e9, maxX = -1e9, minY = 1e9, maxY = -1e9
                    for (var i = 0; i < boxes.length; i++) {
                        minX = Math.min(minX, boxes[i].place.x)
                        maxX = Math.max(maxX, boxes[i].place.x)
                        minY = Math.min(minY, boxes[i].place.y)
                        maxY = Math.max(maxY, boxes[i].place.y)
                    }
                    var spanX = boxes.length ? maxX - minX + _pic.boxW : _pic.boxW
                    var spanY = boxes.length ? maxY - minY + _pic.boxH : _pic.boxH
                    var scale = Math.min(_pic.frameW / spanX, _pic.frameH / spanY, Style.dp(1) * 0.3)
                    var out = {}
                    for (var j = 0; j < boxes.length; j++)
                        out[boxes[j].id] = { x: (boxes[j].place.x - minX) * scale,
                                             y: (boxes[j].place.y - minY) * scale }
                    return { at: out, scale: scale }
                }
                Item {
                    objectName: "hoverChart"
                    Layout.preferredWidth: _pic.frameW
                    Layout.preferredHeight: _pic.frameH
                    clip: true
                    // The connections first, so the boxes sit over their ends.
                    Repeater {
                        model: _one.modelData.connections || []
                        delegate: Rectangle {
                            id: _wire
                            required property var modelData
                            readonly property var a: _one.places.at[modelData.from]
                            readonly property var b: _one.places.at[modelData.to]
                            readonly property real w: _pic.boxW * _one.places.scale
                            readonly property real h: _pic.boxH * _one.places.scale
                            visible: !!a && !!b
                            x: a ? a.x + w : 0
                            y: a ? a.y + h / 2 : 0
                            readonly property real dx: b ? b.x - x : 0
                            readonly property real dy: b ? b.y + h / 2 - y : 0
                            width: Math.sqrt(dx * dx + dy * dy)
                            height: 1
                            color: Style.fgMuted
                            transformOrigin: Item.Left
                            rotation: Math.atan2(dy, dx) * 180 / Math.PI
                        }
                    }
                    Repeater {
                        model: _one.boxes
                        delegate: Rectangle {
                            required property var modelData
                            objectName: "hoverBox"
                            x: _one.places.at[modelData.id].x
                            y: _one.places.at[modelData.id].y
                            width: _pic.boxW * _one.places.scale
                            height: _pic.boxH * _one.places.scale
                            color: Style.bindingBg
                            border.color: Style.bindingBorder
                            border.width: 1
                            radius: Style.dp(2)
                            Label {
                                x: Style.dp(1)
                                y: Style.dp(1)
                                width: parent.width - Style.dp(2)
                                height: parent.height - Style.dp(2)
                                text: modelData.name
                                color: Style.bindingText
                                font.pixelSize: Style.dp(8)
                                elide: Text.ElideRight
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                            }
                        }
                    }
                }
                // The gates: Mode always, Claim unless every output is an Xbox
                // output, Pause while the profile is paused.
                Row {
                    objectName: "hoverGates"
                    spacing: Style.dp(8)
                    Label {
                        objectName: "hoverModeGate"
                        text: _one.modelData.gates && _one.modelData.gates.mode ? _one.modelData.gates.mode.text : ""
                        color: _one.modelData.gates && _one.modelData.gates.mode
                               && _one.modelData.gates.mode.state === "not active" ? Style.fgMuted : Style.fg
                        font.pixelSize: Style.dp(11)
                        elide: Text.ElideRight
                        width: Math.min(implicitWidth, Style.dp(160))
                    }
                    Label {
                        objectName: "hoverClaimGate"
                        visible: !!(_one.modelData.gates && _one.modelData.gates.claim)
                        text: visible ? _one.modelData.gates.claim.text : ""
                        color: visible && _one.modelData.gates.claim.state === "not active" ? Style.fgMuted : Style.fg
                        font.pixelSize: Style.dp(11)
                        elide: Text.ElideRight
                        width: Math.min(implicitWidth, Style.dp(160))
                    }
                    Label {
                        objectName: "hoverPauseGate"
                        visible: !!(_one.modelData.gates && _one.modelData.gates.pause)
                        text: "Pause"
                        color: Style.warn
                        font.pixelSize: Style.dp(11)
                    }
                }
            }
        }

        // Every path of the control, whole (the row shows the first three,
        // each cut after the sixth tag).
        Repeater {
            model: _pic.allPaths
            delegate: BindingPathLine {
                required property var modelData
                objectName: "hoverPath"
                path: modelData
                fontSize: 11
                Layout.maximumWidth: _pic.frameW
            }
        }

        Button {
            objectName: "hoverEditButton"
            actionId: _pic.editActionId
            text: "Edit in Flow Editor"
            onClicked: _pic.editRequested()
        }
        Label {
            objectName: "hoverHint"
            text: "Double-click the row or press Enter to open it in the Binding Flow Editor."
            color: Style.fgMuted
            font.pixelSize: Style.dp(11)
            wrapMode: Text.WordWrap
            Layout.preferredWidth: _pic.frameW
        }
    }
}
