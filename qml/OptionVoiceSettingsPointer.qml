// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

// Options › Actions › Text to Speech: the one line that points to Voice Settings
// (01 S202). The button shows that section: the Options window's revealSetting looks
// the row up by its on-screen name, scrolls to it and pulses it.
Item {
    id: _root

    implicitHeight: _row.implicitHeight
    implicitWidth: Style.dp(420)

    RowLayout {
        id: _row

        anchors.fill: parent
        spacing: Style.dp(8)

        Label {
            Layout.fillWidth: true
            text: "You'll find the voice settings in Voice Settings."
            wrapMode: Text.WordWrap
        }

        Button {
            objectName: "voiceOpenSettings"
            text: "Open Voice Settings"
            onClicked: () => {
                var window = _root.Window.window
                if (window && typeof window.revealSetting === "function")
                    window.revealSetting("Voice settings")
            }
        }
    }
}
