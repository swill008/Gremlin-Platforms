// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Device
import Gremlin.Profile
import Gremlin.Style
import Gremlin.UI

import Gremlin.Menus

Item {
    id: _modeBar

    // The main window: the mode list and the open page's bar.
    required property var mainWindow
    objectName: "modeBar"

    readonly property alias selector: _modeSelector
    readonly property alias manageModesButton: _manageModesButton

    readonly property int _modeListWidth: Style.dp(200)
    readonly property int _modeListMinWidth: Style.dp(120)
    // The Mode group (01 S58a): Mode, the mode list (narrowed to its minimum
    // when short of room), Manage Modes and the divider, each with its
    // margin. The page's own controls after it scroll when they don't fit, so
    // they don't count.
    function widthFor(fullList) {
        return Style.dp(12) * 2 + _modeBarRow.spacing * 4
            + _modeLabel.implicitWidth + Style.dp(10)
            + (fullList ? _modeListWidth : _modeListMinWidth) + Style.dp(10)
            + _manageModesButton.implicitWidth + Style.dp(10)
            + Style.dp(1) + Style.dp(10)
    }
    Layout.fillWidth: true
    implicitHeight: _modeBarRow.implicitHeight + Style.dp(12)

    RowLayout {
        id: _modeBarRow
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: Style.dp(12)
        anchors.rightMargin: Style.dp(12)
        anchors.verticalCenter: parent.verticalCenter
        spacing: Style.dp(8)

            Label {
                id: _modeLabel
                Layout.rightMargin: Style.dp(10)

                // One mode: the one you edit is the one that runs.
                text: "Mode"
            }

            TooltipComboBox {
                id: _modeSelector
                objectName: "modeSelector"

                // Narrows (down to its minimum) only when the toolbar is short of room.
                Layout.fillWidth: true
                Layout.preferredWidth: _modeListWidth
                Layout.maximumWidth: _modeListWidth
                Layout.minimumWidth: _modeListMinWidth
                Layout.rightMargin: Style.dp(10)

                model: mainWindow._modeList
                textRole: "name"
                valueRole: "name"

                background: Rectangle {
                    implicitWidth: Style.dp(120)
                    implicitHeight: Style.dp(32)
                    border.width: Style.dp(1)
                    border.color: _modeSelector.down || _modeSelector.hovered
                            ? _modeSelector.U.Universal.baseMediumColor
                            : _modeSelector.U.Universal.baseMediumLowColor
                    color: _modeSelector.down
                            ? _modeSelector.U.Universal.listMediumColor
                            : (Style.isDarkMode ? _modeSelector.U.Universal.altMediumLowColor : Style._light.item)
                }

                delegate: DropdownRow {
                    combo: _modeSelector
                    noAction: "Only picks a value of the drop-down list."
                }

                onActivated: () => {
                    if (backend)
                        backend.selectMode(currentText)
                    else if (uiState)
                        uiState.setCurrentMode(currentText)
                }

                Connections {
                    target: mainWindow._modeList
                    function onModelReset() {
                        // After the ComboBox's own reset, or it clears this again and the
                        // box shows blank (New Profile, Load, Save As).
                        Qt.callLater(function() {
                            if (!uiState)
                                return
                            var index = _modeSelector.find(uiState.currentMode)
                            _modeSelector.currentIndex = index >= 0 ? index : (_modeSelector.count > 0 ? 0 : -1)
                        })
                    }
                }

                Component.onCompleted: () => {
                    if (uiState) {
                        currentIndex = find(uiState.currentMode)
                    }
                }

                PointerTip {
                    text: qsTr("Mode: the one you edit is the one that runs.")
                }
            }

            Button {
                id: _manageModesButton
                actionId: "tools.manageModes"
                text: "Manage Modes"
                Layout.rightMargin: Style.dp(10)
                onClicked: () => { Commands.trigger("tools.manageModes") }
            }

            // The mode as 04 S102 shows it (header, "(held)", pill).
            ModeBadge {
                id: _modeBadge
                objectName: "mainModeBadge"
                Layout.rightMargin: Style.dp(10)
                Layout.alignment: Qt.AlignVCenter
            }

            Rectangle {
                id: _modeBarDivider
                objectName: "modeBarDivider"
                Layout.preferredWidth: Style.dp(1)
                Layout.fillHeight: true
                Layout.rightMargin: Style.dp(10)
                color: Style.line
            }

            // The page's own controls; they scroll sideways only
            // when even the narrowed mode list leaves too little room,
            // so the Mode group never moves.
            Flickable {
                id: _pageBarFlick
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                // Takes what the Mode group leaves; the mode list
                // narrows first only when there is none.
                Layout.preferredWidth: 0
                implicitHeight: _pageBarLoader.implicitHeight
                                + (_pageBarScroll.visible ? _pageBarScroll.height : 0)
                contentWidth: Math.max(width, _pageBarLoader.implicitWidth)
                contentHeight: height
                flickableDirection: Flickable.HorizontalFlick
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentWidth > width
                clip: true

                ScrollBar.horizontal: ScrollBar {
                    id: _pageBarScroll
                    visible: _pageBarFlick.contentWidth > _pageBarFlick.width
                    policy: ScrollBar.AlwaysOn
                }

                Loader {
                    id: _pageBarLoader
                    objectName: "pageBarLoader"
                    width: _pageBarFlick.contentWidth
                    sourceComponent: mainWindow.currentPageBar
                }
            }
        }
    }
