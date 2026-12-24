// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style

// ONE-TIME (OT-8): the box a person sees once after Not Now (or closing) on the update window for a
// file they opened (16 S304): the sentence, **Update Files…** to open the window again and
// **OK**. A message box of the window it shows over (13 S117): its buttons are the actions
// message.updateFiles and message.ok while it is open.
Popup {
    id: root

    // The file the person tried to open ("" when no one file).
    property string path: ""

    signal updateFiles()

    readonly property string popupKind: "message"
    property string _messageOwner: ""

    onOpened: {
        var specs = [
            { id: "message.updateFiles", text: "Update Files…",
              run: function() { root.close(); root.updateFiles() } },
            { id: "message.ok", text: "OK", run: function() { root.close() } }
        ]
        _messageOwner = Commands.defineMessage(_column.Window.window, specs)
    }
    onClosed: {
        if (_messageOwner.length)
            Commands.removeOwner(_messageOwner)
        _messageOwner = ""
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Style.dp(520), parent ? parent.width - Style.dp(20) : Style.dp(520))
    height: _column.implicitHeight + 2 * Style.dp(10) + topPadding + bottomPadding
    popupType: Popup.Item
    // Esc closes it, as OK does (01 S74).
    closePolicy: Popup.CloseOnEscape
    focus: true
    modal: true
    dim: false

    ColumnLayout {
        id: _column
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(10)

        Label {
            Layout.fillWidth: true
            font.bold: true
            font.pixelSize: Style.dp(16)
            text: qsTr("Old layout")
        }
        Label {
            objectName: "oldLayoutText"
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            text: qsTr("This file uses the old layout. Update it to open it.")
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)
            Button {
                objectName: "oldLayoutUpdate"
                actionId: "message.updateFiles"
                text: qsTr("Update Files…")
                onClicked: () => { root.close(); root.updateFiles() }
            }
            Button {
                objectName: "oldLayoutOk"
                actionId: "message.ok"
                text: qsTr("OK")
                highlighted: true
                onClicked: () => { root.close() }
            }
        }
    }
}
