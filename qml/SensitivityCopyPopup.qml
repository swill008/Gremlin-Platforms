// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

Popup {
    required property var win
    required property Item anchorItem
    id: _copyPopup
    objectName: "sensitivityCopyPopup"
    parent: anchorItem
    x: anchorItem.width - width
    y: anchorItem.height + Style.dp(6)
    width: Math.max(Style.dp(390), anchorItem.width)
    padding: Style.dp(14)
    background: Rectangle {
        color: Style.bgCard
        border.color: Style.accent
        border.width: 1
        radius: Style.dp(4)
    }

    contentItem: ColumnLayout {
        spacing: Style.dp(6)
        Label {
            objectName: "sensitivityCopyTitle"
            Layout.bottomMargin: Style.dp(4)
            // The axis name is the user's: never past the popup (09 S196, T26);
            // cut with "…", the whole title in the tool tip.
            Layout.fillWidth: true
            Layout.maximumWidth: _copyPopup.availableWidth
            elide: Text.ElideRight
            ToolTip.visible: _copyTitleHover.hovered && truncated
            ToolTip.text: text
            HoverHandler { id: _copyTitleHover }
            text: "Copy " + (win._axisName.length ? win._axisName : "this axis") + "'s settings to:"
            font.bold: true
            color: Style.fgStrong
        }
        Repeater {
            model: win._otherAxes
            RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: Style.dp(10)
                CheckBox {
                    actionId: "sensitivity.copyTo.select"
                    objectName: "sensitivityCopyTo_" + modelData.key
                    // The axis name is the user's: never past 160 dp (09 S196, T26);
                    // cut with "…", the whole name in the tool tip.
                    Layout.preferredWidth: Style.dp(160)
                    Layout.maximumWidth: Style.dp(160)
                    ToolTip.visible: hovered && contentItem.truncated
                    ToolTip.text: text
                    text: modelData.name
                    checked: !!win._copyTicks[modelData.key]
                    onToggled: win.act("copyTo.select", {row: modelData.name, on: checked})
                }
                Label {
                    objectName: "sensitivityCopyEdited_" + modelData.key
                    visible: !!modelData.edited
                    text: "edited"
                    color: Style.warn
                    font.pixelSize: Math.round(Style.fontSize * 0.9)
                }
                Item { Layout.fillWidth: true }
                Label {
                    objectName: "sensitivityCopyReplaced_" + modelData.key
                    visible: !!modelData.has
                    text: "● Its own settings will be replaced"
                    color: Style.fgMuted
                    font.pixelSize: Math.round(Style.fontSize * 0.85)
                }
            }
        }
        // What Copy does is its tooltip (D-SENS-TOOLTIPS); the frame reads
        // the hover while the button is grey.
        Item {
            objectName: "sensitivityCopyGoFrame"
            Layout.topMargin: Style.dp(8)
            Layout.alignment: Qt.AlignRight
            implicitWidth: _copyGo.implicitWidth
            implicitHeight: _copyGo.implicitHeight
            HoverHandler { id: _copyGoHover }
            ToolTip.visible: _copyGoHover.hovered
            ToolTip.text: "Axes you copy to count as edited until you choose Save."
            Button {
                actionId: "sensitivity.copyTo.go"
                id: _copyGo
                objectName: "sensitivityCopyGo"
                anchors.fill: parent
                leftPadding: Style.dp(20)
                rightPadding: Style.dp(20)
                text: "Copy"
                font.bold: true
                highlighted: true
                enabled: {
                    for (var k in win._copyTicks) {
                        if (win._copyTicks[k])
                            return win._canEdit
                    }
                    return false
                }
                onClicked: win.act("copyTo.go")
            }
        }
    }
}
