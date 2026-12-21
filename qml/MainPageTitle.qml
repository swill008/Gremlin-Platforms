// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Device
import Gremlin.Profile
import Gremlin.Style
import Gremlin.UI

import Gremlin.Menus

ColumnLayout {
    // The main window: the open device, its direction and the device list.
    required property var mainWindow

    readonly property alias configTitle: _configTitle
    readonly property alias deviceListArrow: _deviceListArrow
    readonly property alias deviceMenu: _deviceMenu
    readonly property alias destBound: _destBound

    Layout.fillWidth: true
    visible: uiState && uiState.currentRoom === "configuration"
    spacing: 0

    RowLayout {
        Layout.fillWidth: true
        Layout.leftMargin: Style.dp(16)
        Layout.rightMargin: Style.dp(12)
        Layout.topMargin: Style.dp(16)
        Layout.bottomMargin: Style.dp(14)
        spacing: Style.dp(12)

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Style.dp(2)
            RowLayout {
                Layout.fillWidth: true
                spacing: Style.dp(8)
                Label {
                    visible: mainWindow.configDirection === "dest"
                    text: "Output View"
                    font.pixelSize: Style.dp(22)
                    font.bold: true
                }
                Label {
                    visible: mainWindow.configDirection !== "dest" && mainWindow.configDirection !== "logical"
                    text: "Device Bindings"
                    font.pixelSize: Style.dp(22)
                    font.bold: true
                }
                Label {
                    visible: mainWindow.configDirection === "logical"
                    text: "Logical Device"
                    font.pixelSize: Style.dp(22)
                    font.bold: true
                    TapHandler {
                        property string actionId: "main.device.list"
                        enabled: mainWindow.deviceListOffered
                        onTapped: mainWindow.runOwnAction("main.device.list")
                    }
                }
                IconButton {
                    actionId: "main.module.previous"
                    text: "\uF284"
                    font.pixelSize: Style.dp(18)
                    visible: mainWindow.configDirection !== ""
                    enabled: (mainWindow.configDirection === "dest" ? mainWindow.destModuleCount : mainWindow.sourceModuleCount) > 1
                    opacity: enabled ? 1 : 0.35
                    onClicked: mainWindow.runOwnAction("main.module.previous")
                    PointerTip {
                        text: mainWindow.configDirection === "dest" ? "Previous output module" : "Previous input module"
                        show: true
                    }
                }
                IconButton {
                    actionId: "main.module.next"
                    text: "\uF285"
                    font.pixelSize: Style.dp(18)
                    visible: mainWindow.configDirection !== ""
                    enabled: (mainWindow.configDirection === "dest" ? mainWindow.destModuleCount : mainWindow.sourceModuleCount) > 1
                    opacity: enabled ? 1 : 0.35
                    onClicked: mainWindow.runOwnAction("main.module.next")
                    PointerTip {
                        text: mainWindow.configDirection === "dest" ? "Next output module" : "Next input module"
                        show: true
                    }
                }
                // A click on the device's name opens the list of the devices
                // (the ones < and > step through); the current one is marked.
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(4)
                    Label {
                        id: _configTitle
                        visible: mainWindow.configDirection !== "logical"
                        // The user's name for the device (10 S7).
                        text: mainWindow.configTitleName.length ? mainWindow.configTitleShown() : "device"
                        font.pixelSize: Style.dp(22)
                        font.bold: true
                        elide: Text.ElideRight
                        // Its own width, or what is left of the row: the arrow stays
                        // beside it.
                        Layout.fillWidth: true
                        Layout.maximumWidth: Math.ceil(implicitWidth)
                        TapHandler {
                            property string actionId: "main.device.list"
                            enabled: mainWindow.deviceListOffered
                            onTapped: mainWindow.runOwnAction("main.device.list")
                        }
                    }
                    IconButton {
                        id: _deviceListArrow
                        objectName: "deviceListArrow"
                        actionId: "main.device.list"
                        text: "\uF282"
                        font.pixelSize: Style.dp(14)
                        visible: mainWindow.deviceListOffered
                        onClicked: mainWindow.runOwnAction("main.device.list")
                    }
                    Item { Layout.fillWidth: true }
                    ThemedMenu {
                        id: _deviceMenu
                        objectName: "deviceListMenu"
                        Instantiator {
                            model: mainWindow._deviceChoices
                            delegate: ThemedMenuItem {
                                required property var modelData
                                actionId: "main.device.choose"
                                text: modelData.label
                                highlighted: String(modelData.slug) === mainWindow._deviceChoiceCurrent
                                onTriggered: () => { mainWindow.chooseDevice(modelData.card) }
                            }
                            onObjectAdded: (index, object) => _deviceMenu.insertItem(index, object)
                            onObjectRemoved: (index, object) => _deviceMenu.removeItem(object)
                        }
                    }
                }
            }
            Label {
                id: _destBound
                objectName: "destBound"
                visible: mainWindow.configDirection === "dest"
                text: "Driven by: [nothing]"
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            // OSC's full name under its title (D-09-OSC-CARD-LINE).
            Label {
                objectName: "oscFullName"
                visible: mainWindow.configDirection === "source" && !!uiState
                         && uiState.currentTab === "osc"
                text: "Open Sound Control (OSC)"
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                Layout.fillWidth: true
            }
        }
        // Not on the Xbox page: its list has its own Appearance
        // button on the page bar (XboxDevice.qml pageBar, 03 S139).
        Button {
            objectName: "outputAppearanceButton"
            actionId: "main.outputAppearance.toggle"
            visible: mainWindow.configDirection === "dest" && !(uiState && uiState.currentTab === "xbox")
            text: mainWindow.outputViewPanel ? "Hide Appearance" : "Appearance…"
            // Hiding goes through the panel's close, which asks about unsaved
            // display options and then hides it.
            onClicked: mainWindow.runOwnAction("main.outputAppearance.toggle")
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: Style.dp(1)
        color: Style.line
    }
}
