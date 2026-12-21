// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 15 S11 (D-15-HELP-MARK): the program's one "?" mark. A small round "?" next to a heading or
// a row; its words show in the program's one tooltip, on hover and when the mark has the focus
// (Tab reaches it; Space or Enter keeps the tip open). This is the only file that draws a "?":
// a guard test fails on any other.
//
//   HelpMark { text: "What this section is for and what to do." }
//
// A mark whose help is more than a tip (a list built from the model, say) gives `richContent`:
// a click, Space or Enter then opens a popup with that content instead of the tip.
//
//   HelpMark { richContent: Component { Label { text: "..." } } }

import QtQuick
import QtQuick.Controls

import Gremlin.Style

Item {
    id: _root

    // One to three short sentences.
    property string text: ""
    // Why this has no action of its own (13 S127): a use sets it, e.g. noAction: "Only shows help".
    property string noAction: ""
    // A popup's content in place of the tip (see above), and its width.
    property Component richContent: null
    property real popupWidth: Style.dp(440)
    readonly property bool popupOpen: _rich.visible
    function closePopup() { _rich.close() }

    implicitWidth: Style.dp(18)
    implicitHeight: Style.dp(18)
    activeFocusOnTab: true
    visible: text.length > 0 || richContent !== null

    Accessible.role: Accessible.Button
    Accessible.name: "Help"
    Accessible.description: _root.text

    // Space or Enter pins the tip, so a keyboard user can read it without the pointer.
    property bool _pinned: false
    function _activate() {
        if (richContent !== null)
            _rich.visible ? _rich.close() : _rich.open()
        else
            _pinned = !_pinned
    }
    Keys.onSpacePressed: _activate()
    Keys.onReturnPressed: _activate()
    Keys.onEnterPressed: _activate()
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

    TapHandler {
        property string noAction: "Only shows the help tip, as hovering does."
        enabled: _root.richContent !== null
        onTapped: _root._activate()
    }

    Popup {
        id: _rich
        parent: _root
        y: _root.height + Style.dp(4)
        x: _root.width - width
        width: _root.popupWidth
        padding: Style.dp(12)
        // A press on the mark itself is its own toggle, not "outside".
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        background: Rectangle { color: Style.menuBg; border.color: Style.menuLine; radius: Style.dp(4) }
        contentItem: Loader {
            id: _content
            sourceComponent: _root.richContent
            // The content is as wide as the popup, so its labels wrap.
            onLoaded: item.width = Qt.binding(() => _content.width)
        }
    }

    ToolTip {
        visible: _root.text.length > 0 && (_hover.hovered || _root._pinned || _root.activeFocus)
        text: _root.text
        // The program's one ToolTip supplies the delay and the width.
    }
}
