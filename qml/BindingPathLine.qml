// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style

// One binding's small path on a control row (16 S116-S119, S122): one tag per
// box, in order, with the output's chip as today for a plain binding. `path` is
// one SmallPath of the row's `paths` role:
//   { start, plain, plain_cant_send, tags: [{ box_id, kind, text, cant_send,
//     warning, fork: [{ point, tags }], joins, repeats }], folded }
// plain: a string when the binding is one plain output (its chip, S116);
// tags: the path otherwise, a fork shown as a split with each connection
// point named, a join as "joins", a loop as "repeats"; folded: how many tags
// follow the sixth ("… +N", S119). A tag that can't be sent is red with
// "⚠" and the reason as its tooltip (S122), nested ones included. The words
// come from Rust; this only lays them out. The chip's look is the row's
// Appearance › Bindings (the properties below).
Item {
    id: _line

    property var path: null
    property bool mono: true
    property int fontSize: 12
    property color textColor: Style.bindingText
    property color bgColor: Style.bindingBg
    property color borderColor: Style.bindingBorder
    property int borderWidth: 1
    property bool rounded: true
    property int radius: 5
    property int gap: 6
    property color mutedColor: Style.fgMuted

    readonly property bool isPlain: !!path && path.plain !== null && path.plain !== undefined
    readonly property var tags: (!!path && path.tags) ? path.tags : []
    readonly property int folded: (!!path && path.folded) ? path.folded : 0
    readonly property string family: mono ? Style.monoFont : Style.uiFont

    implicitWidth: _row.implicitWidth
    implicitHeight: _row.implicitHeight
    clip: true

    // One box's tag, or the plain chip.
    component Chip: Rectangle {
        id: _chip
        property string label: ""
        property string why: ""
        property bool warned: false
        readonly property bool cant: why.length > 0 && !warned
        // The red mark is drawn once (16 S122): a vJoy output's label arrives already marked
        // by the one label owner (core `usages::actions::vjoy_dest`); another kind of output's
        // does not, so the chip adds it only then.
        readonly property string shown: cant && label.indexOf("\u26a0") !== 0 ? "\u26a0 " + label : label
        implicitWidth: Math.min(_text.implicitWidth, Style.dp(320)) + Style.dp(12)
        implicitHeight: _text.implicitHeight + Style.dp(4)
        color: _line.bgColor
        border.color: cant ? Style.danger : (warned ? Style.warn : _line.borderColor)
        border.width: Style.dp(_line.borderWidth)
        radius: _line.rounded ? Style.dp(_line.radius) : 0
        Label {
            id: _text
            anchors.centerIn: parent
            text: _chip.shown
            color: _chip.cant ? Style.danger : _line.textColor
            font.family: _line.family
            font.pixelSize: Style.dp(_line.fontSize)
            font.bold: _chip.cant
            elide: Text.ElideRight
            width: Math.min(implicitWidth, Style.dp(320))
        }
        HoverHandler { id: _hover; enabled: _chip.why.length > 0 }
        ToolTip {
            objectName: "pathTagTip"
            visible: _hover.hovered && _chip.why.length > 0
            text: _chip.why
        }
    }

    Row {
        id: _row
        spacing: Style.dp(_line.gap)

        // A plain binding: its one output, as the chip shows it today.
        Chip {
            objectName: "bindingBox"
            visible: _line.isPlain
            label: _line.isPlain ? String(_line.path.plain) : ""
            why: (_line.isPlain && _line.path.plain_cant_send) ? String(_line.path.plain_cant_send) : ""
        }

        Repeater {
            model: _line.isPlain ? [] : _line.tags
            delegate: Row {
                id: _tagRow
                required property var modelData
                required property int index
                spacing: Style.dp(_line.gap)
                anchors.verticalCenter: parent ? parent.verticalCenter : undefined
                Label {
                    objectName: "pathArrow"
                    visible: _tagRow.index > 0
                    text: "›"
                    color: _line.mutedColor
                    font.pixelSize: Style.dp(_line.fontSize)
                    anchors.verticalCenter: parent.verticalCenter
                }
                Label {
                    objectName: "pathJoin"
                    visible: !!_tagRow.modelData.joins
                    text: "joins ▸"
                    color: _line.mutedColor
                    font.pixelSize: Style.dp(_line.fontSize - 1)
                    anchors.verticalCenter: parent.verticalCenter
                }
                Chip {
                    objectName: "pathTag"
                    label: String(_tagRow.modelData.text)
                    why: _tagRow.modelData.cant_send ? String(_tagRow.modelData.cant_send)
                         : (_tagRow.modelData.warning ? String(_tagRow.modelData.warning) : "")
                    warned: !_tagRow.modelData.cant_send && !!_tagRow.modelData.warning
                    anchors.verticalCenter: parent.verticalCenter
                }
                // A fork: each connection point named, its own tags after it.
                Column {
                    objectName: "pathFork"
                    visible: (_tagRow.modelData.fork || []).length > 0
                    spacing: Style.dp(2)
                    anchors.verticalCenter: parent.verticalCenter
                    Repeater {
                        model: _tagRow.modelData.fork || []
                        delegate: Row {
                            required property var modelData
                            spacing: Style.dp(4)
                            Label {
                                objectName: "pathPoint"
                                text: modelData.point + " ▸"
                                color: _line.mutedColor
                                font.pixelSize: Style.dp(_line.fontSize - 1)
                                elide: Text.ElideRight
                                width: Math.min(implicitWidth, Style.dp(120))
                                anchors.verticalCenter: parent.verticalCenter
                            }
                            Loader {
                                source: "BindingPathLine.qml"
                                anchors.verticalCenter: parent.verticalCenter
                                // The nested line takes this line's look as
                                // bindings (Qt.binding replaces its own
                                // Style defaults without an "Overwriting
                                // binding"), so it follows an Appearance change.
                                onLoaded: {
                                    item.mono = Qt.binding(function() { return _line.mono })
                                    item.fontSize = Qt.binding(function() { return _line.fontSize })
                                    item.textColor = Qt.binding(function() { return _line.textColor })
                                    item.bgColor = Qt.binding(function() { return _line.bgColor })
                                    item.borderColor = Qt.binding(function() { return _line.borderColor })
                                    item.borderWidth = Qt.binding(function() { return _line.borderWidth })
                                    item.rounded = Qt.binding(function() { return _line.rounded })
                                    item.radius = Qt.binding(function() { return _line.radius })
                                    item.gap = Qt.binding(function() { return _line.gap })
                                    item.mutedColor = Qt.binding(function() { return _line.mutedColor })
                                    item.path = { plain: null, tags: modelData.tags || [], folded: 0 }
                                }
                            }
                        }
                    }
                }
                Label {
                    objectName: "pathRepeats"
                    visible: !!_tagRow.modelData.repeats
                    text: "↩ repeats"
                    color: _line.mutedColor
                    font.pixelSize: Style.dp(_line.fontSize - 1)
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }

        Label {
            objectName: "pathFolded"
            visible: !_line.isPlain && _line.folded > 0
            text: "… +" + _line.folded
            color: _line.mutedColor
            font.pixelSize: Style.dp(_line.fontSize)
            anchors.verticalCenter: parent.verticalCenter
        }
    }

    // A strip that does not fit ends in "…" (05 S142); the hover picture
    // shows every target.
    Rectangle {
        objectName: "pathMore"
        visible: _line.width > 0 && _row.implicitWidth > _line.width + 1
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: _more.implicitWidth + Style.dp(4)
        height: _more.implicitHeight
        color: Style.bgRaised
        Label {
            id: _more
            anchors.centerIn: parent
            text: "…"
            color: _line.mutedColor
            font.pixelSize: Style.dp(_line.fontSize)
        }
    }
}
