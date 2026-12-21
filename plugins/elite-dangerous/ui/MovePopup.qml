// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Hardware Apply's check (15 S35): what the move will do, then Apply or Cancel.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Popup {
    id: _movePopup
    property var win: null
    objectName: "eliteMovePopup"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    padding: Style.dp(14)
    width: Math.min(Style.dp(520), win.width - Style.dp(40))
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    background: Rectangle { color: Style.background; border.color: Style.line; border.width: 1 }
    onClosed: win._movePlan = null

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(10)
        Label {
            Layout.fillWidth: true
            font.bold: true
            wrapMode: Text.Wrap
            text: win._movePlan && win._movePlan.label ? win._movePlan.label : qsTr("Move binds")
        }
        Repeater {
            model: _hwCode._planText(win._movePlan)
            delegate: Label {
                required property string modelData
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Style.fg
                text: modelData
            }
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(10)
            Button {
                objectName: "eliteMoveCancel"
                actionId: "plugin.eliteDangerous.move.cancel"
                text: qsTr("Cancel")
                onClicked: win.act("move.cancel")
            }
            Button {
                objectName: "eliteMoveApply"
                actionId: "plugin.eliteDangerous.move.apply"
                text: qsTr("Apply")
                highlighted: true
                enabled: !!win._movePlan && (win._movePlan.files || []).length > 0
                    && !win._filesBusy
                onClicked: win.act("move.apply")
            }
        }
    }
}
