// SPDX-License-Identifier: GPL-3.0-only

import QtQuick

import Gremlin.Style

// The one line a window shows while its device isn't plugged in (03 S150): Device Bindings,
// Module Setup, Sensitivity and the Device Mapping Editor. It takes no room while hidden.
Rectangle {
    id: _note

    // The window's device has a module and isn't plugged in.
    property bool shown: false

    objectName: "notConnectedNote"
    visible: shown
    implicitHeight: shown ? _text.implicitHeight + Style.dp(12) : 0
    implicitWidth: _text.implicitWidth + Style.dp(24)
    radius: Style.dp(4)
    color: Style.bgRaised
    border.color: Style.warn

    JGText {
        id: _text
        objectName: "notConnectedNoteText"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: Style.dp(12)
        anchors.rightMargin: Style.dp(12)
        anchors.verticalCenter: parent.verticalCenter
        wrapMode: Text.WordWrap
        text: "This device isn't connected. You can edit it, and your changes will take effect when it's reconnected."
    }
}
