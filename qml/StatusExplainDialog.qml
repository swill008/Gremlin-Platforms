// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// Home's first Delete Device step: what deleting will do (page 03 S90). Owner:
// StatusPage, which passes itself as `page`.
Popup {
    required property var page
    property string popupKind: "message"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Style.dp(16)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

    onClosed: {
        if (!page._explainAdvance)
            return
        page._explainAdvance = false
        page.askConfirm()
    }

    background: Rectangle {
        color: Style.background
        border.color: Style.accent
        border.width: Style.dp(1)
        radius: Style.dp(4)
    }

    contentItem: ColumnLayout {
        spacing: Style.dp(12)
        Label {
            text: "Delete Device"
            font.bold: true
            font.pixelSize: Style.dp(16)
            Layout.preferredWidth: Style.dp(440)
        }
        Label {
            text: page.explainBody()
            wrapMode: Text.WordWrap
            Layout.preferredWidth: Style.dp(440)
            Layout.fillWidth: true
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)
            Button {
                actionId: "home.explain.cancel"
                text: "Cancel"
                onClicked: page.runAction("home.explain.cancel")
            }
            Button {
                actionId: "home.explain.continue"
                text: "Continue"
                highlighted: true
                onClicked: page.runAction("home.explain.continue")
            }
        }
    }
}
