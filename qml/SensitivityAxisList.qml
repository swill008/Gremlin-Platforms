// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// The device's axes (opened for the whole device, 05 S155): a dot
// on the ones with sensitivity, the name in italics and "edited"
// on unsaved ones (D-NF2-UNSAVED-MARK); a click shows that axis
// with its own kept edits (answer 3a).
ColumnLayout {
    required property var win
    readonly property var _model: win._model
    property bool pressOpen: false
    id: _axisList
    objectName: "sensitivityAxisList"
    visible: win.deviceWide
    Layout.fillHeight: true
    Layout.preferredWidth: win._axisListWidth
    Layout.maximumWidth: win._axisListWidth
    Layout.margins: win._margin
    Layout.rightMargin: Style.dp(12)
    spacing: Style.dp(10)

    Label {
        text: "AXES"
        font.bold: true
        font.pixelSize: Math.round(Style.fontSize * 0.85)
        color: Style.fgMuted
    }
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: Math.min(_axisView.contentHeight + 2 * Style.dp(6),
            _axisList.height - Style.dp(120))
        color: Style.bgCard
        border.color: Style.line
        border.width: 1
        radius: Style.dp(4)

        ListView {
            id: _axisView
            objectName: "sensitivityAxes"
            anchors.fill: parent
            anchors.margins: Style.dp(6)
            clip: true
            model: _model.axes
            ScrollBar.vertical: ScrollBar {}
            delegate: ItemDelegate {
                required property var modelData
                objectName: "sensitivityAxis_" + modelData.key
                actionId: "sensitivity.axis.pick"
                width: ListView.view.width
                highlighted: modelData.key === _model.inputKey
                enabled: !pressOpen
                onClicked: win.act("axis.pick", { row: modelData.key })
                contentItem: RowLayout {
                    spacing: Style.dp(10)
                    Label {
                        text: modelData.name
                        font.italic: !!modelData.edited
                        elide: Text.ElideRight
                        Layout.maximumWidth: Style.dp(130)
                    }
                    Label {
                        objectName: "sensitivityAxisEdited_" + modelData.key
                        visible: !!modelData.edited
                        text: "edited"
                        font.italic: true
                        color: Style.warn
                    }
                    Item { Layout.fillWidth: true }
                    Rectangle {
                        objectName: "sensitivityAxisDot_" + modelData.key
                        visible: !!modelData.has
                        implicitWidth: Style.dp(9)
                        implicitHeight: Style.dp(9)
                        radius: width / 2
                        color: Style.accent
                    }
                }
            }
        }
    }
    // The key to the marks.
    RowLayout {
        Layout.topMargin: Style.dp(6)
        spacing: Style.dp(8)
        Rectangle {
            implicitWidth: Style.dp(8)
            implicitHeight: Style.dp(8)
            radius: width / 2
            color: Style.accent
        }
        Label {
            objectName: "sensitivityAxisKey"
            text: "Has sensitivity settings"
            color: Style.fgMuted
        }
    }
    RowLayout {
        spacing: Style.dp(8)
        Label {
            text: "edited"
            font.italic: true
            color: Style.warn
        }
        Label {
            objectName: "sensitivityAxisEditedKey"
            text: "Not saved yet"
            color: Style.fgMuted
        }
    }
    Item { Layout.fillHeight: true }
}
