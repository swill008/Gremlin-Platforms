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

ToolBar {
    id: _toolbar

    // The main window: compact captions, Run and the plugin notices.
    required property var mainWindow
    Layout.fillWidth: true

    // The buttons, left to right (the window's width and Help's toolbar links).
    readonly property var buttons: [_homeButton, _toggleButton, _vjoyViewerButton, _inputTesterButton, _searchButton, _healthButton,
                                    _deviceMappingEditorButton, _flowEditorButton, _deviceLibraryButton, _logicalButton,
                                    _optionsButton]
    readonly property alias toggleButton: _toggleButton
    readonly property alias flick: _toolbarFlick

    // The toolbar's width with or without the captions. When the window is
    // narrower than the toolbar with captions, the buttons show their icons
    // only (the tooltips still name them). Worked out from the parts, not the
    // row, so it can't loop.
    function widthFor(withCaptions) {
        var w =_homeButton.rightPadding + _toolbarRow.spacing * buttons.length
        for (var i = 0; i < buttons.length; i++)
            w += withCaptions ? buttons[i].fullWidth : buttons[i].compactWidth
        return w + Math.max(0, (_toggleButton.fullWidth - _toggleButton.compactWidth) / 2) * (withCaptions ? 1 : 0)
    }

    // Scrolls sideways only when even the icons don't fit (a high UI
    // scale on a small screen), so every button stays reachable.
    Flickable {
        id: _toolbarFlick
        anchors.fill: parent
        implicitHeight: _toolbarRow.implicitHeight
                        + (_toolbarScroll.visible ? _toolbarScroll.height : 0)
        contentWidth: Math.max(width, Math.ceil(widthFor(false)))
        contentHeight: height
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentWidth > width
        clip: true

        ScrollBar.horizontal: ScrollBar {
            id: _toolbarScroll
            visible: _toolbarFlick.contentWidth > _toolbarFlick.width
            policy: ScrollBar.AlwaysOn
        }

        RowLayout {
            id: _toolbarRow
            x: _homeButton.rightPadding + spacing + _toggleButton.sideSlack
            // As wide as its buttons: they stay on the left with their
            // usual gap (a full-width row would spread them out).
            width: implicitWidth
            height: implicitHeight
            spacing: Style.dp(8)

            JGToolButton {
                id: _homeButton
                actionId: "view.home"
                compact: mainWindow.toolbarCompact
                text: "\uF425"
                caption: "Home"
                color: (!uiState || uiState.currentRoom === "status") ? Style.accent : Style.foreground
                tooltip: qsTr("Home screen")

                onClicked: () => { Commands.trigger("view.home") }
            }
            JGToolButton {
                id: _toggleButton
                actionId: "main.toggleRun"
                compact: mainWindow.toolbarCompact
                text: "\uF448"
                // Glossary: Run / Stop.
                caption: backend && backend.gremlinActive ? "Stop" : "Run"
                color: backend && backend.gremlinActive ? Style.accent : Style.foreground
                tooltip: backend && backend.gremlinActive ? qsTr("Stop the profile") : qsTr("Run the profile")

                onClicked: () => { mainWindow.runOwnAction("main.toggleRun") }
            }

            JGToolButton {
                id: _vjoyViewerButton
                actionId: "main.vjoyViewer.toggle"
                compact: mainWindow.toolbarCompact
                text: "\uF788"
                tooltip: qsTr("Show or hide the vJoy Viewer")
                caption: "vJoy Viewer"

                onClicked: () => { mainWindow.runOwnAction("main.vjoyViewer.toggle") }
            }

            // 01 S58 (D-01-INPUT-TESTER-BUTTON): starts the separate
            // Input Tester, as Tools › Viewers › Input Tester… does.
            JGToolButton {
                id: _inputTesterButton
                actionId: "tools.inputTester"
                compact: mainWindow.toolbarCompact
                text: ""
                tooltip: qsTr("Input Tester: see what other programs see through HidHide")
                caption: "Input Tester"

                onClicked: () => { Commands.trigger("tools.inputTester") }
            }

            // 01 S58 (D-01-SEARCH): every use of an input, output,
            // mode or action type, as Tools › Mapping › Search… does.
            JGToolButton {
                id: _searchButton
                actionId: "tools.search"
                compact: mainWindow.toolbarCompact
                text: ""
                tooltip: qsTr("Search every profile: keys, actions, names and outputs")
                caption: "Search"

                onClicked: () => { Commands.trigger("tools.search") }
            }

            // 01 S197 (D-01-HEALTH): bindings whose output isn't found
            // in the open profile; opens Tools › Health.
            JGToolButton {
                id: _healthButton
                actionId: "tools.health"
                objectName: "healthToolbarButton"
                readonly property int brokenCount: (backend ? backend.healthBrokenCount : 0)
                    + (mainWindow.pluginNoticesInRedNumber ? mainWindow.pluginNotices.length : 0)
                compact: mainWindow.toolbarCompact
                text: ""
                caption: "Health"
                color: brokenCount > 0 ? Style.danger : Style.fgMuted
                tooltip: brokenCount > 0
                         ? (brokenCount === 1 ? qsTr("1 binding output not found in this profile") : qsTr("%1 binding outputs not found in this profile").arg(brokenCount))
                         : qsTr("No problems found")

                onClicked: () => { Commands.trigger("tools.health") }

                // The number, in red at the icon's top right (none at 0);
                // shown with or without the caption.
                Label {
                    objectName: "healthCount"
                    visible: _healthButton.brokenCount > 0
                    text: _healthButton.brokenCount
                    color: Style.danger
                    font.bold: true
                    font.pixelSize: Style.dp(16)
                    x: (_healthButton.width + _healthButton.compactWidth) / 2
                       - _healthButton.rightPadding - implicitWidth / 2
                    y: _healthButton.topPadding
                }
            }

            JGToolButton {
                id: _deviceMappingEditorButton
                actionId: "tools.deviceMappingEditor"
                compact: mainWindow.toolbarCompact
                text: "\uF47F"
                tooltip: qsTr("Device Mapping Editor: Open a blank device map")
                caption: "Mapping Editor"

                onClicked: () => { Commands.trigger("tools.deviceMappingEditor") }
            }

            // The one Binding Flow Editor window (16 S139, S255); the icon is Bootstrap Icons' diagram-3.
            JGToolButton {
                id: _flowEditorButton
                actionId: "tools.bindingFlowEditor"
                compact: mainWindow.toolbarCompact
                text: "\uF2EE"
                tooltip: qsTr("Binding Flow Editor: build bindings as boxes and connections, and watch them work")
                caption: "Flow Editor"

                onClicked: () => { Commands.trigger("tools.bindingFlowEditor") }
            }

            // Every page (01 S58, 10 S2): the window on no device.
            JGToolButton {
                id: _deviceLibraryButton
                actionId: "tools.deviceLibrary"
                compact: mainWindow.toolbarCompact
                text: "\uF447"
                tooltip: qsTr("Every device and its configurations")
                caption: "Device Library"

                onClicked: () => { Commands.trigger("tools.deviceLibrary") }
            }

            JGToolButton {
                id: _logicalButton
                actionId: "tools.logical"
                compact: mainWindow.toolbarCompact
                text: "\uF2D6"
                caption: "Logical Device"
                color: (uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "logical") ? Style.accent : Style.foreground
                tooltip: qsTr("Open the Logical Device page")

                onClicked: () => { Commands.trigger("tools.logical") }
            }

            JGToolButton {
                id: _optionsButton
                actionId: "tools.options"
                compact: mainWindow.toolbarCompact
                text: "\uF3E5"
                // The program's settings and, under This profile, the open
                // profile's own and its scripts (04 S96).
                caption: "Options"
                tooltip: qsTr("Options: settings for the whole program")

                onClicked: () => { Commands.trigger("tools.options") }
            }
        }
    }
}
