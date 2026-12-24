// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick

import Gremlin.Style

// ControlTree's details line (05, batch L): a row's or a group's details, the pieces
// ControlTree's rowPieces and groupPieces give, with " · " between, wrapped onto more lines
// or kept to one cut with "…" and every piece on hover. It was ControlTree.qml's inline
// component DetailLine, moved here as it was (the tree's size limit).
Item {
    id: _dl
    property var pieces: []
    property bool wrap: false
    property string pieceName: ""
    property string fontFamily: ""
    property int fontSize: 12
    property color textColor: Style.fg
    readonly property bool overflow: !wrap && _flow.implicitWidth > width + 1
    clip: true
    implicitWidth: Math.ceil(_metrics.advanceWidth) + Style.dp(2) * pieces.length
    implicitHeight: _flow.implicitHeight
    TextMetrics {
        id: _metrics
        font.family: _dl.fontFamily
        font.pixelSize: _dl.fontSize
        text: _dl.pieces.map(function(p) { return p.text }).join(" · ")
    }
    Item {
        clip: true
        width: _dl.overflow ? Math.max(0, _dl.width - _dots.implicitWidth - Style.dp(4)) : _dl.width
        height: _dl.height
        Flow {
            id: _flow
            width: _dl.wrap ? _dl.width : 100000
            Repeater {
                model: _dl.pieces
                delegate: Row {
                    id: _bit
                    required property var modelData
                    required property int index
                    Text {
                        visible: _bit.index > 0
                        text: " · "
                        color: _dl.textColor
                        font.family: _dl.fontFamily
                        font.pixelSize: _dl.fontSize
                    }
                    Text {
                        objectName: _dl.pieceName
                        text: _bit.modelData.text
                        color: _bit.modelData.warn ? Style.warn : _dl.textColor
                        font.family: _dl.fontFamily
                        font.pixelSize: _dl.fontSize
                    }
                }
            }
        }
    }
    Text {
        id: _dots
        objectName: _dl.objectName + "More"
        visible: _dl.overflow
        text: "…"
        color: _dl.textColor
        font.family: _dl.fontFamily
        font.pixelSize: _dl.fontSize
        anchors.right: parent.right
        anchors.top: parent.top
    }
    PointerTip {
        objectName: _dl.objectName + "Tip"
        text: _dl.pieces.map(function(p) { return p.text }).join("\n")
        show: _dl.overflow
    }
}
