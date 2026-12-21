// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// Stick Position, beside the chart (S155): the
// output at 25 / 50 / 75 / 100 % of the stick, one
// row per curve; then the colour key.
ColumnLayout {
    required property var win
    readonly property var _model: win._model
    required property var graph
    id: _readouts
    objectName: "sensitivityReadouts"
    width: win._tableWidth
    spacing: Style.dp(10)

    Label {
        objectName: "sensitivityStickHeading"
        Layout.topMargin: Style.dp(24)
        text: "Stick Position"
        font.bold: true
        color: Style.fgStrong
    }
    GridLayout {
        id: _stickTable
        objectName: "sensitivityStickTable"
        columns: 5
        columnSpacing: win._tableColumnGap
        rowSpacing: Style.dp(10)

        Label {
            Layout.preferredWidth: win._tableNameWidth
            text: "Stick"
            color: Style.fgMuted
        }
        Repeater {
            model: ["25 %", "50 %", "75 %", "100 %"]
            Label {
                required property string modelData
                Layout.preferredWidth: win._tableValueWidth
                color: Style.fgMuted
                text: modelData
            }
        }
        Repeater {
            model: win._stickCells
            Label {
                required property var modelData
                objectName: modelData.name
                color: modelData.tint
                text: modelData.text
            }
        }
    }
    // The key: the curves' colours (Precision only
    // while it is on).
    Flow {
        id: _key
        objectName: "sensitivityGraphKey"
        Layout.fillWidth: true
        Layout.topMargin: Style.dp(10)
        spacing: Style.dp(16)
        HoverHandler { id: _keyHover }
        ToolTip.visible: _keyHover.hovered
        ToolTip.text: win._dotTip

        Row {
            spacing: Style.dp(6)
            Rectangle {
                width: Style.dp(18); height: Style.dp(2)
                anchors.verticalCenter: parent.verticalCenter
                color: graph.normalColor
            }
            Label { text: "Normal"; color: Style.fgSoft }
        }
        Row {
            objectName: "sensitivityKeyPrecision"
            visible: _model.precisionOn
            spacing: Style.dp(6)
            Rectangle {
                width: Style.dp(18); height: Style.dp(2)
                anchors.verticalCenter: parent.verticalCenter
                color: graph.precisionColor
            }
            Label { text: "Precision"; color: Style.fgSoft }
        }
        Row {
            spacing: Style.dp(6)
            Rectangle {
                width: Style.dp(18); height: Style.dp(1)
                anchors.verticalCenter: parent.verticalCenter
                color: Style.fgMuted
            }
            Label { text: "Unchanged"; color: Style.fgSoft }
        }
    }
}
