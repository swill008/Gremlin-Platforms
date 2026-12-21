// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// The Export tab of Export / Import Device: the device, its picture, size, modes,
// author and note, and the Export button. `_win` is the window (DialogDevicePack.qml).

ColumnLayout {
    required property var _win
    property alias exportDevice: _exportDevice
    property alias author: _author
    property alias note: _note
    id: _exportPage
    spacing: Style.dp(10)
    ComboBox {
        id: _exportDevice
        objectName: "packExportDevice"
        Layout.fillWidth: true
        model: _win.deviceModel
        // The name, marked "(file damaged)" when its module file
        // can't be read (08 S106).
        textRole: "label"
        property string actionId: "devicePack.export.device"
        onActivated: _win.act(actionId, { value: currentText })
        onCurrentIndexChanged: {
            if (!_win._reloading)
                _win.refreshExport()
        }
    }
    RowLayout {
        id: _exportRow
        Layout.fillWidth: true
        Layout.fillHeight: true
        spacing: Style.dp(28)
        Rectangle {
            Layout.fillHeight: true
            // From the page, not the row: the row's height follows
            // its contents, this width included (a layout loop).
            Layout.preferredWidth: Math.max(0, Math.min(
                _exportPage.height - _exportDevice.height - _exportPage.spacing,
                Style.dp(560)))
            Layout.maximumWidth: Style.dp(560)
            // Narrower in a small window, so the page beside it is never cut off.
            Layout.fillWidth: true
            Layout.minimumWidth: Style.dp(160)
            color: Style.bgCard
            border.color: Style.line
            radius: Style.dp(6)
            // Decoded in the background at preview size: a large
            // photo froze the window at each device change (08 S107).
            Image {
                objectName: "packExportPhoto"
                anchors.fill: parent
                anchors.margins: Style.dp(16)
                source: _win.exportPhoto
                asynchronous: true
                sourceSize.width: Style.dp(560)
                sourceSize.height: Style.dp(560)
                fillMode: Image.PreserveAspectFit
                visible: _win.exportPhoto.length > 0
            }
            Label {
                anchors.centerIn: parent
                visible: _win.exportPhoto.length === 0
                text: "No image"
                color: Style.fgMuted
                font.pixelSize: Style.dp(22)
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: Style.dp(300)
            Layout.minimumWidth: Style.dp(280)
            spacing: Style.dp(16)
            Item { Layout.fillHeight: true; Layout.maximumHeight: Style.dp(40) }
            Label {
                text: _win.exportName.length ? exportName : "No device"
                color: Style.foreground
                font.pixelSize: Style.dp(36)
                font.bold: true
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Label {
                text: _win.exportSize.length ? ("File size: " + _win.exportSize) : ""
                color: Style.fg
                font.pixelSize: Style.dp(24)
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            // The modes whose wires go in the pack.
            Label {
                visible: _win.exportModes.length > 0
                text: "Actions in these modes"
                color: Style.fg
            }
            // Many modes scroll in a box of their own, so Export stays in view.
            Rectangle {
                objectName: "packModeBox"
                readonly property bool scrolls: _modeFlow.implicitHeight > _modeScroll.height + 1
                visible: _win.exportModes.length > 0
                color: "transparent"
                border.width: scrolls ? 1 : 0
                border.color: Style.line
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: Style.dp(44)
                Layout.preferredHeight: _modeFlow.implicitHeight + Style.dp(4)
                Layout.maximumHeight: _modeFlow.implicitHeight + Style.dp(4)
                Flickable {
                    id: _modeScroll
                    objectName: "packModeScroll"
                    anchors.fill: parent
                    anchors.margins: Style.dp(2)
                    contentWidth: width
                    contentHeight: _modeFlow.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar {
                        policy: _modeScroll.contentHeight > _modeScroll.height + 1
                                ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
                    }
                    Flow {
                        id: _modeFlow
                        width: _modeScroll.width - Style.dp(14)
                        spacing: Style.dp(8)
                        Repeater {
                            model: _win.exportModes
                            delegate: CheckBox {
                                actionId: "devicePack.export.mode"
                                required property var modelData
                                objectName: "exportMode:" + modelData.name
                                text: modelData.name + " (" + modelData.count + ")"
                                checked: {
                                    var rev = _win.exportRev
                                    return _win.exportTicks[modelData.name] === true
                                }
                                onToggled: _win.act(actionId, { row: String(modelData.name), checked: checked })
                            }
                        }
                    }
                }
            }
            // Shown at the top of the import screen.
            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: Style.dp(8)
                Label { text: "Made by"; color: Style.fg }
                TextField {
                    id: _author
                    objectName: "packAuthor"
                    Layout.fillWidth: true
                    placeholderText: "Your name (optional)"
                }
                Label { text: "Note"; color: Style.fg }
                TextField {
                    id: _note
                    objectName: "packNote"
                    Layout.fillWidth: true
                    placeholderText: "For whoever imports it (optional)"
                }
            }
            Button {
                id: _exportButton
                objectName: "packExportButton"
                actionId: "devicePack.export"
                text: "Export…"
                font.pixelSize: Style.dp(18)
                implicitHeight: Style.dp(44)
                implicitWidth: Style.dp(160)
                // One at a time (08 S107).
                enabled: _win.exportReason().length === 0
                onClicked: _win.act(actionId)
            }
            DisabledReason { target: _exportButton; reason: _win.exportReason() }
            Label {
                objectName: "packExportBusy"
                visible: _win._hw.packExporting
                text: "Exporting…"
                color: Style.fgMuted
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Button {
                objectName: "packShowFolder"
                actionId: "devicePack.showFolder"
                text: "Show Folder"
                visible: _win.exportFolder.length > 0
                onClicked: _win.act(actionId)
            }
            Item { Layout.fillHeight: true }
        }
    }
}
