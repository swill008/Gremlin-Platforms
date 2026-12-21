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

import "helpers.js" as Helpers

ColumnLayout {
    id: _columnLayout

    // The main window: the open device, the tray state and the page calls.
    required property var mainWindow

    readonly property alias title: _pageTitle
    readonly property alias statusLoader: _statusLoader
    readonly property alias outputLoader: _outputLoader
    readonly property alias logicalLoader: _logicalLoader
    readonly property alias oscPageLoader: _oscPageLoader
    readonly property alias deviceBindingsPageLoader: _deviceBindingsPageLoader
    readonly property alias keyboardPageLoader: _keyboardPageLoader
    readonly property alias xboxLoader: _xboxLoader

    anchors.fill: parent

    property bool onStatus: !uiState || uiState.currentRoom === "status"

    Connections {
        target: mainWindow._moduleModel
        function onClaimsChanged() { mainWindow.refreshDestBound() }
        function onTargetsChanged() { mainWindow.refreshDestBound() }
        function onNamesChanged() { mainWindow.namesRev++ }
        function onPanesChanged() { mainWindow.refreshSourceModuleCount() }
        function onModelReset() { mainWindow.refreshSourceModuleCount() }
    }

    // Home stays loaded while the window shows; unloaded in the tray.
    PageLoader {
        id: _statusLoader
        traceName: "Home"
        Layout.fillWidth: true
        Layout.fillHeight: true
        active: !mainWindow.trayed
        visible: active && (!uiState || uiState.currentRoom === "status")
        sourceComponent: StatusPage {
            model: mainWindow._moduleModel
            onFocusSlug: function(slug) {
                mainWindow._moduleModel.setFocus(slug)
            }
            onOpenDeviceBindings: function(card) {
                mainWindow.openDeviceBindingsForCard(card)
            }
            onOpenDeviceMappingEditor: function(card) {
                mainWindow.openDeviceMappingEditorForCard(card)
            }
            onOpenOutputView: function(card) {
                mainWindow.openOutputViewForCard(card)
            }
            onConfigureModule: function(card) {
                // The Xbox card's item is Xbox Setup… (D-XBOX-PADS).
                if (card && (card.bus === "XInput" || card.tab === "xbox" || card.slug === "xbox"))
                    mainWindow.openXboxSetup()
                else
                    mainWindow.openConfigureModule(card.direction === "dest" ? "dest" : "source", card)
            }
            onClaimUnclaimedOutputs: function(card) {
                mainWindow.claimUnclaimedForCard(card)
            }
            onOpenAutoMappingTool: function(card) {
                Helpers.createComponent("DialogAutoMappingTool.qml", {
                    // The card's device folder (found by its id), as the
                    // window's list names it; card.slug is its card key.
                    "initialSlug": String(mainWindow._moduleModel.moduleFileFor(card.guid || "",
                            card.rawName || card.name || "") || card.slug || "")
                })
            }
            onOpenPairing: function(card) {
                mainWindow.pairingForCard(card)
            }
            onOpenCalibration: function(card) {
                Helpers.createComponent("DialogCalibration.qml", {
                    // The card's device folder (found by its id), as the
                    // window's list names it; card.slug is its card key.
                    "initialSlug": String(mainWindow._moduleModel.moduleFileFor(card.guid || "",
                            card.rawName || card.name || "") || card.slug || "")
                })
            }
            onOpenDeviceInformation: function(card) {
                Helpers.createComponent("DialogDeviceInformation.qml", {"initialGuid": card.guid || ""})
            }
            // The card menu's Save / Copy / Swap / Change vJoy Output (10 S2,
            // S75, 03 S88).
            onOpenDeviceLibrary: function(card, action) {
                // The window's function: here a bare openDeviceLibrary is this
                // page's own signal, which would fire itself.
                mainWindow.openDeviceLibrary(card ? String(card.rawName || card.name || "") : "",
                                  card ? String(card.guid || "") : "", action)
            }
            onIgnoreDevice: function(card) {
                mainWindow._moduleModel.ignoreSlug(card.slug)
            }
            onDeviceDeleted: function(card) {
                mainWindow.closeDeletedDevice(card)
            }
        }
    }

    MainPageTitle {
        id: _pageTitle
        mainWindow: _columnLayout.mainWindow
    }

    PageLoader {
        id: _outputLoader
        traceName: "Output View"

        Layout.fillHeight: true
        Layout.fillWidth: true
        active: uiState && uiState.currentRoom === "configuration"
                && mainWindow.configDirection === "dest"
                && uiState.currentTab !== "xbox"
                && mainWindow._configLive
        visible: active
        onLoaded: mainWindow.syncOutputView()
        sourceComponent: OutputModuleView {
            moduleModel: mainWindow._moduleModel
            showPanel: mainWindow.outputViewPanel
            onClosePanel: {
                mainWindow.outputViewPanel = false
                mainWindow.rememberDisplayPanel()
            }
            onLeaveResolved: mainWindow.continueDisplayLeave()
            onLeaveCancelled: mainWindow.cancelDisplayLeave()
        }
    }

    PageLoader {
        id: _logicalLoader
        traceName: "Logical Device"

        Layout.fillHeight: true
        Layout.fillWidth: true
        active: uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "logical"
                && mainWindow._configLive
        visible: active
        source: "LogicalPage.qml"
        onLoaded: {
            if (uiState)
                item.setMode(uiState.currentMode)
        }

        Connections {
            target: mainWindow._paneOf(_logicalLoader.item)
            ignoreUnknownSignals: true
            function onLeaveResolved() { mainWindow.continueDisplayLeave() }
            function onLeaveCancelled() { mainWindow.cancelDisplayLeave() }
        }
    }

    // The OSC page (09 S129): built like the Logical Device page.
    PageLoader {
        id: _oscPageLoader
        traceName: "OSC"

        Layout.fillHeight: true
        Layout.fillWidth: true
        active: uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "osc"
                && mainWindow.configDirection !== "dest"
                && mainWindow._configLive
        visible: active
        source: "OscPage.qml"
        onLoaded: {
            if (uiState)
                item.setMode(uiState.currentMode)
            if (mainWindow._oscMonitorWanted) {
                mainWindow._oscMonitorWanted = false
                item.showMonitor()
            }
        }

        Connections {
            target: mainWindow._paneOf(_oscPageLoader.item)
            ignoreUnknownSignals: true
            function onLeaveResolved() { mainWindow.continueDisplayLeave() }
            function onLeaveCancelled() { mainWindow.cancelDisplayLeave() }
        }
    }

    // The joystick Device Bindings page (05 S121-S131): built like the
    // Logical Device page.
    PageLoader {
        id: _deviceBindingsPageLoader
        traceName: "Device Bindings"

        Layout.fillHeight: true
        Layout.fillWidth: true
        active: uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "physical"
                && mainWindow.configDirection !== "dest"
                && mainWindow._configLive
        visible: active
        source: "DeviceBindingsPage.qml"
        onLoaded: mainWindow.syncDeviceBindingsPage()

        Connections {
            target: mainWindow._paneOf(_deviceBindingsPageLoader.item)
            ignoreUnknownSignals: true
            function onLeaveResolved() { mainWindow.continueDisplayLeave() }
            function onLeaveCancelled() { mainWindow.cancelDisplayLeave() }
        }
    }

    // The Keyboard page (CF-Q7): the same layout.
    PageLoader {
        id: _keyboardPageLoader
        traceName: "Keyboard"

        Layout.fillHeight: true
        Layout.fillWidth: true
        active: uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "keyboard"
                && mainWindow.configDirection !== "dest"
                && mainWindow._configLive
        visible: active
        source: "KeyboardPage.qml"

        Connections {
            target: mainWindow._paneOf(_keyboardPageLoader.item)
            ignoreUnknownSignals: true
            function onLeaveResolved() { mainWindow.continueDisplayLeave() }
            function onLeaveCancelled() { mainWindow.cancelDisplayLeave() }
        }
    }

    PageLoader {
        id: _xboxLoader
        traceName: "Xbox Output View"

        Layout.fillHeight: true
        Layout.fillWidth: true
        active: uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "xbox"
                && mainWindow._configLive
        visible: active
        sourceComponent: XboxDevice {}
    }
    // The Xbox Output View's "Open Xbox Setup" (D-XBOX-PADS).
    Connections {
        target: _xboxLoader.item
        function onXboxSetupRequested() { mainWindow.openXboxSetup() }
    }
}
