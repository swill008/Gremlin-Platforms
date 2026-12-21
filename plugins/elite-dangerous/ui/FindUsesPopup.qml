// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Find uses (15 S29): the bindings linked to a command, each with Go to Binding.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.
// show(name, list) opens it; rows and rowText(b) are read by the window's findUses actions.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Popup {
    id: _findUses
    property var win: null
    objectName: "eliteFindUses"
    property string commandName: ""
    property var rows: []
    function show(name, list) { commandName = name; rows = list; open() }
    function rowText(b) {
        return (b.deviceName || b.device || "") + "  ·  " + (b.input || "")
            + (b.mode ? "  ·  " + b.mode : "")
    }
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    padding: Style.dp(12)
    width: Math.min(Style.dp(480), win.width - Style.dp(40))
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    background: Rectangle { color: Style.background; border.color: Style.line; border.width: 1 }

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(8)
        Label {
            Layout.fillWidth: true
            font.bold: true
            wrapMode: Text.Wrap
            text: qsTr("Where %1 is used").arg(_findUses.commandName)
        }
        Label {
            visible: _findUses.rows.length === 0
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: qsTr("No binding is linked to this command.")
        }
        Repeater {
            model: _findUses.rows
            delegate: RowLayout {
                required property var modelData
                required property int index
                objectName: "eliteFindUsesRow_" + index
                Layout.fillWidth: true
                spacing: Style.dp(8)
                Label {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: (modelData.deviceName || modelData.device || "") + "  ·  "
                          + (modelData.input || "") + (modelData.mode ? "  ·  " + modelData.mode : "")
                }
                Button {
                    objectName: "eliteFindUsesGo_" + index
                    actionId: "plugin.eliteDangerous.findUses.goTo"
                    text: qsTr("Go to Binding")
                    onClicked: win.act("findUses.goTo", { row: _findUses.rowText(modelData) })
                }
            }
        }
        Button {
            Layout.alignment: Qt.AlignRight
            objectName: "eliteFindUsesClose"
            actionId: "plugin.eliteDangerous.findUses.close"
            text: qsTr("Close")
            onClicked: win.act("findUses.close")
        }
    }
}
