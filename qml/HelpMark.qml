// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 15 S11 (D-15-HELP-MARK): the program's one "?" mark. A small round "?" next to a heading or
// a row; its words show in the program's one tooltip, on hover and when the mark has the focus
// (Tab reaches it; Space or Enter keeps the tip open). This is the only file that draws a "?":
// a guard test fails on any other.
//
//   HelpMark { text: "What this section is for and what to do." }

import QtQuick
import QtQuick.Controls

import Gremlin.Style

Item {
    id: _root

    // One to three short sentences.
    property string text: ""

    implicitWidth: Style.dp(18)
    implicitHeight: Style.dp(18)
    activeFocusOnTab: true
    visible: text.length > 0

    Accessible.role: Accessible.Button
    Accessible.name: "Help"
    Accessible.description: _root.text

    // Space or Enter pins the tip, so a keyboard user can read it without the pointer.
    property bool _pinned: false
    Keys.onSpacePressed: _pinned = !_pinned
    Keys.onReturnPressed: _pinned = !_pinned
    Keys.onEnterPressed: _pinned = !_pinned
    onActiveFocusChanged: if (!activeFocus) _pinned = false

    Rectangle {
        anchors.fill: parent
        radius: width / 2
        color: Style.clear
        border.color: _root.activeFocus ? Style.fgStrong : Style.fgMuted
        border.width: _root.activeFocus ? 2 : 1

        Label {
            anchors.centerIn: parent
            text: "?"
            font.pixelSize: Style.dp(11)
            font.bold: true
            color: _hover.hovered || _root.activeFocus ? Style.fgStrong : Style.fgMuted
        }
    }

    HoverHandler {
        id: _hover
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
    }

    ToolTip {
        visible: _root.text.length > 0 && (_hover.hovered || _root._pinned || _root.activeFocus)
        text: _root.text
        // The program's one ToolTip supplies the delay and the width.
    }
}
