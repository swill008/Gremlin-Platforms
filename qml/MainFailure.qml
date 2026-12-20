// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Dialogs
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

ApplicationWindow {
    id: mainWindow
    font.pixelSize: Style.fontSize
    width: Style.fitWidth(Style.dp(600), Screen)
    height: Style.fitHeight(Style.dp(300), Screen)
    visible: true
    title: qsTr("Gremlin-Platforms R2")

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(20)

        Label {
            Layout.fillWidth: true

            text: "The program ran into an error while starting:"

            font.bold: true
            font.pixelSize: Style.dp(16)
        }

        TextArea {
            Layout.fillWidth: true
            Layout.fillHeight: true

            text: errorString
            selectByMouse: true
            font.family: Style.monoFont
            wrapMode: Text.WordWrap

            readOnly: true
        }

        Button {
            noAction: "The start-failure window has no declared actions; it only quits."
            Layout.alignment: Qt.AlignBottom | Qt.AlignHCenter
            Layout.preferredWidth: Style.dp(100)

            text: qsTr("OK")

            onClicked: () => { Qt.quit() }
        }
    }
}
