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

import "helpers.js" as Helpers

Rectangle {
    id: _footer

    // The main window: its run state, last save and plugin notices.
    required property var mainWindow

    height: Style.dp(30)
    color: (Style.isDarkMode ? U.Universal.chromeMediumColor : Style._light.bar)

    RowLayout {
        anchors.fill: parent

        RowLayout {
            Layout.preferredWidth: Math.max(Style.dp(200), implicitWidth)
            spacing: 0

            Label {
                padding: Style.dp(5)

                color: backend && backend.gremlinActive ? Style.foreground : Style.fgMuted
                text: "<B>Status: </B>" +
                    // Starting: Run was asked of the input thread and it
                    // hasn't confirmed yet (06 S102).
                    (backend && backend.gremlinStarting ? "Starting"
                        : Helpers.selectText(
                            backend && backend.gremlinActive, "Running", "Stopped"
                        ))
            }

            // A yellow tag beside Running, only while paused (06 S2, 109).
            Rectangle {
                id: _pausedTag
                objectName: "pausedTag"
                visible: !!(backend && backend.gremlinActive && backend.gremlinPaused)
                Layout.preferredWidth: _pausedText.implicitWidth + Style.dp(16)
                Layout.preferredHeight: _pausedText.implicitHeight + Style.dp(4)
                Layout.alignment: Qt.AlignVCenter
                radius: Style.dp(4)
                color: Style.gold

                Label {
                    id: _pausedText
                    anchors.centerIn: parent
                    text: "Paused"
                    font.bold: true
                    color: Style.onGold
                }
            }

            Label {
                padding: Style.dp(5)
                color: backend && backend.gremlinActive ? Style.foreground : Style.fgMuted
                // Started with edits that are not saved yet: they run too.
                text: Helpers.selectText(
                    backend && backend.gremlinActive && mainWindow.profileDirty, " (unsaved changes)", ""
                )
                visible: text.length > 0
            }
        }

        Label {
            id: _savedLine
            Layout.fillWidth: true
            padding: Style.dp(5)
            color: Style.fg
            elide: Text.ElideMiddle
            text: mainWindow.lastSaveText
            HoverHandler {
                id: _savedHover
            }
            PointerTip {
                text: _savedLine.text
                show: _savedLine.text.length > 0
            }
        }

        // The newest plugin notice, with the plugin's name; a click opens Health, where
        // the Plugins part lists every notice with Dismiss. Plain text: a plugin's text
        // is untrusted.
        Label {
            id: _noticeLine
            objectName: "pluginNoticeLine"
            visible: mainWindow.newestPluginNotice !== null
            Layout.maximumWidth: Math.round(_footer.width * 0.5)
            padding: Style.dp(5)
            color: mainWindow.newestPluginNotice && mainWindow.newestPluginNotice.level === "warning"
                   ? Style.gold : Style.fg
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: mainWindow.newestPluginNotice
                  ? mainWindow.newestPluginNotice.plugin + ": " + mainWindow.newestPluginNotice.text : ""
            TapHandler {
                property string actionId: "tools.health"
                onTapped: Commands.trigger("tools.health")
            }
            HoverHandler {
                cursorShape: Qt.PointingHandCursor
            }
            PointerTip {
                text: _noticeLine.text
                show: _noticeLine.visible
            }
        }

        // The QML debug server is on (01 S241): at the right end, in the warning colour. It
        // ends with the program; a plain restart starts without it.
        Label {
            id: _qmlDebugLine
            objectName: "qmlDebugLine"
            visible: !!(backend && backend.qmlDebugOn)
            padding: Style.dp(5)
            color: Style.gold
            text: "QML debug server on"
        }
    }
}
