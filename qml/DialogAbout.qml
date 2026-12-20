// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Menus
import Gremlin.Style

ApplicationWindow {
    id: _about

    EscapeCloses { host: _about }
    font.pixelSize: Style.fontSize
    minimumWidth: Style.fitWidth(Style.dp(500), Screen)
    minimumHeight: Style.fitHeight(Style.dp(300), Screen)

    color: Style.background
    U.Universal.theme: Style.theme

    title: qsTr("About")

    onClosing: _closeActions()

    // The window's declared actions (13 S119).
    property string _actions: ""
    function _closeActions() {
        if (_actions !== "") { Commands.closeWindow(_actions); _actions = "" }
    }
    Component.onDestruction: _closeActions()
    Component.onCompleted: {
        _actions = Commands.openWindow(_about, "about")
        Commands.defineActions(_actions, [
            { id: "about.openRepository", text: "github.com/swill008/Gremlin-Platforms",
              run: () => { Qt.openUrlExternally("https://github.com/swill008/Gremlin-Platforms") } },
            { id: "about.openUpstream", text: "Joystick Gremlin",
              run: () => { Qt.openUrlExternally("https://whitemagic.github.io/JoystickGremlin/") } }
        ])
    }

    ColumnLayout {
        anchors.fill: parent

        DisplayLabel {
            text: "<b>Gremlin-Platforms</b>"
            font.pixelSize: Style.dp(48)
        }

        DisplayLabel {
            // Version from version.json, so About always matches the build.
            // The release line (version.json's name, "R2") and the version.
            text: backend ? backend.releaseName + " " + backend.gremlinVersion : ""
            font.pixelSize: Style.dp(19)
        }

        DisplayLabel {
            text: "<html><a href='https://github.com/swill008/Gremlin-Platforms'>github.com/swill008/Gremlin-Platforms</a></html>"
            font.pixelSize: Style.dp(19)
            // The link is the about.openRepository action.
            onLinkActivated: Commands.runOwn(_about._actions, "about.openRepository")
        }

        DisplayLabel {
            text: "<html>Based on <a href='https://whitemagic.github.io/JoystickGremlin/'>Joystick Gremlin</a> R15.</html>"
            font.pixelSize: Style.dp(16)
            // The link is the about.openUpstream action.
            onLinkActivated: Commands.runOwn(_about._actions, "about.openUpstream")
        }
    }

    component DisplayLabel : Label {
        Layout.fillWidth: true
        Layout.alignment: Qt.AlignHCenter
        horizontalAlignment: Text.AlignHCenter
    }
}
