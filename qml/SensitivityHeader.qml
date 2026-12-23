// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// The axis name, a one-line summary and Copy to other axes….
ColumnLayout {
    required property var win
    readonly property var _model: win._model
    property alias copyButton: _copyButton
    id: _header
    Layout.fillWidth: true
    spacing: Style.dp(10)
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(28)
        Label {
            objectName: "sensitivityAxisName"
            // The name is the user's: never more than half the row (09 S196, T26);
            // cut with "…", the whole name in the tool tip.
            Layout.maximumWidth: Math.max(Style.dp(160), _header.width * 0.5)
            elide: Text.ElideRight
            ToolTip.visible: _axisNameHover.hovered && truncated
            ToolTip.text: text
            HoverHandler { id: _axisNameHover }
            text: win._axisName
            font.bold: true
            font.pixelSize: Math.round(Style.fontSize * 1.75)
            color: Style.fgStrong
        }
        Label {
            objectName: "sensitivitySummary"
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignBaseline
            elide: Text.ElideRight
            text: win._summary
            color: Style.fgMuted
        }
        // Greyed, with its reason as the tooltip, when the
        // device has no other axis (a grey button takes no
        // hover, so its frame reads it).
        Item {
            objectName: "sensitivityCopyFrame"
            implicitWidth: _copyButton.implicitWidth
            implicitHeight: _copyButton.implicitHeight
            HoverHandler { id: _copyHover }
            ToolTip.visible: _copyHover.hovered && win._otherAxes.length === 0
            ToolTip.text: "No other axes"
            Button {
                actionId: "sensitivity.copyTo.open"
                id: _copyButton
                objectName: "sensitivityCopyButton"
                anchors.fill: parent
                leftPadding: Style.dp(14)
                rightPadding: Style.dp(14)
                text: "Copy to other axes…  ▾"
                enabled: win._canEdit && win._otherAxes.length > 0
                onClicked: win.act("copyTo.open")
            }
        }
    }
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 1
        color: Style.line
    }
}
