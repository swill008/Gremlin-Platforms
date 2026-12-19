// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The popup for any press (15 G8, G9): a modal, dimmed box saying "Press a control..." with an
// "Esc to cancel" line. Esc closes it like every popup and emits cancelled(). The owner calls
// open() to start waiting, done() when the press was heard (no cancelled), and close() or Esc
// to give up. The owner starts and stops the listening (plugin.pressControl / cancelPress).
//
//   PressPopup { id: _press; text: qsTr("Press a control..."); onCancelled: plugin.cancelPress() }

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Popup {
    id: _root
    objectName: "elitePressPopup"

    property string text: qsTr("Press a control\u2026")
    signal cancelled()

    property bool _finished: false

    modal: true
    dim: true
    focus: true
    parent: Overlay.overlay
    anchors.centerIn: Overlay.overlay
    padding: Style.dp(24)
    closePolicy: Popup.CloseOnEscape

    function done() {
        _finished = true
        close()
    }

    onAboutToShow: _finished = false
    onClosed: {
        if (!_finished)
            cancelled()
    }

    background: Rectangle {
        color: Style.bgCard
        border.color: Style.line
        radius: Style.dp(4)
    }

    contentItem: ColumnLayout {
        spacing: Style.dp(6)
        Label {
            objectName: "elitePressText"
            Layout.alignment: Qt.AlignHCenter
            text: _root.text
            textFormat: Text.PlainText
            font.pixelSize: Style.dp(18)
            font.bold: true
            color: Style.fgStrong
        }
        Label {
            Layout.alignment: Qt.AlignHCenter
            text: qsTr("Esc to cancel")
            font.pixelSize: Style.dp(12)
            color: Style.fgMuted
        }
    }
}
