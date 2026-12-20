// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style
import Gremlin.Menus

// Options › Actions › Text to Speech: the one line that points to Voice Settings
// (01 S202). The button shows that section: the Options window's revealSetting looks
// the row up by its on-screen name, scrolls to it and pulses it.
Item {
    id: _root


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionVoicePointer" : ""
    readonly property var _runs: ({
        "options.voice.open": function(a) {
            var window = _root.Window.window
            if (window && typeof window.revealSetting === "function")
                window.revealSetting("Voice settings")
        }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    function _act(id, args) {
        if (_own !== "")
            Commands.runOwn(_own, id, args || {})
        else
            _runs[id](args || {})
    }
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "options.voice.open", text: "Open Voice Settings",
                  run: _runs["options.voice.open"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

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
            actionId: "options.voice.open"
            text: "Open Voice Settings"
            onClicked: _root._act("options.voice.open")
        }
    }
}
