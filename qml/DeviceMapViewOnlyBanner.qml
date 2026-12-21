// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's view-only banner under the menu bar (D-FIXLIST-B1,
// D-TESTLIST-1). Part of DialogDeviceMappingEditor.qml; names it uses are the editor's.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

Rectangle {
    id: _viewOnlyBanner
    objectName: "dmeViewOnlyBanner"
    visible: !_editorWin.editing
    Layout.fillWidth: true
    Layout.leftMargin: Style.dp(10)
    Layout.rightMargin: Style.dp(10)
    Layout.topMargin: Style.dp(4)
    Layout.preferredHeight: _viewOnlyRow.implicitHeight + Style.dp(4)
    radius: Style.dp(4)
    color: Style.infoFillDeep
    border.color: Style.info
    readonly property bool hasDevice: _editorWin.targetName.length > 0
    RowLayout {
        id: _viewOnlyRow
        anchors.centerIn: parent
        spacing: 0
        Label {
            objectName: "dmeViewOnlyText"
            text: _viewOnlyBanner.hasDevice
                  ? "View only. To edit this device map, choose File › "
                  : "No device chosen. Choose one from "
            color: Style.fgStrong
            font.pixelSize: Style.dp(11)
        }
        Label {
            id: _viewOnlyDevice
            objectName: "dmeViewOnlyDevice"
            text: "File › Device"
            visible: !_viewOnlyBanner.hasDevice
            color: Style.info
            font.pixelSize: Style.dp(11)
            font.underline: true
            Accessible.role: Accessible.Link
            Accessible.name: text
            Accessible.onPressAction: activate()
            function activate() {
                _editorWin.openDeviceMenu()
            }
            MouseArea {
                property string actionId: "deviceMap.device.menu"
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: _viewOnlyDevice.activate()
            }
        }
        Label {
            id: _viewOnlyEdit
            objectName: "dmeViewOnlyEdit"
            visible: _viewOnlyBanner.hasDevice
            text: "Edit Mapping"
            enabled: _editorWin.canEnterEdit
            color: enabled ? Style.info : Style.fg
            opacity: enabled ? 1 : 0.6
            font.pixelSize: Style.dp(11)
            font.underline: enabled
            Accessible.role: Accessible.Link
            Accessible.name: text
            Accessible.onPressAction: activate()
            function activate() {
                _editorWin.enterEdit()
            }
            MouseArea {
                property string actionId: "deviceMap.mapping.edit"
                anchors.fill: parent
                enabled: parent.enabled
                cursorShape: Qt.PointingHandCursor
                onClicked: _viewOnlyEdit.activate()
            }
        }
        Label {
            text: _viewOnlyBanner.hasDevice
                  ? "."
                  : ", then File › Edit Mapping to edit its device map."
            color: Style.fgStrong
            font.pixelSize: Style.dp(11)
        }
    }
}
