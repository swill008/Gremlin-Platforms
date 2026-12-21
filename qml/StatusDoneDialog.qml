// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// Home's result message after a device delete or Start Fresh (page 03 S90).
// Owner: StatusPage, which passes itself as `page`.
Popup {
    required property var page
    property string popupKind: "message"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Style.dp(16)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

    background: Rectangle {
        color: Style.background
        border.color: page._doneTitle === "Couldn't delete the device" ? Style.danger : Style.accent
        border.width: Style.dp(1)
        radius: Style.dp(4)
    }

    contentItem: ColumnLayout {
        spacing: Style.dp(12)
        Label {
            text: page._doneTitle
            font.bold: true
            font.pixelSize: Style.dp(16)
            Layout.preferredWidth: Style.dp(440)
        }
        Label {
            text: page._doneMessage
            wrapMode: Text.WordWrap
            Layout.preferredWidth: Style.dp(440)
            Layout.fillWidth: true
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            Button {
                actionId: "home.done.ok"
                text: "OK"
                highlighted: true
                onClicked: page.runAction("home.done.ok")
            }
        }
    }
}
