// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's Save Style As dialog. Part of
// DialogDeviceMappingEditor.qml (_styleNameDlg); names it uses are the editor's.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

Dialog {
    id: _styleNameDlg
    // For the editor: its own code reaches these by these names.
    property alias styleName: _styleName
    title: "Save Style"
    modal: true
    anchors.centerIn: parent
    width: Style.dp(400)
    standardButtons: Dialog.NoButton
    closePolicy: Popup.CloseOnEscape
    onOpened: {
        _styleName.text = ""
        _styleName.forceActiveFocus()
    }
    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(10)
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            text: "This saves the look under a name, so you can put it on other items of the same kind from their right-click menu (Saved styles). A style with the same name is replaced. To rename or delete styles, use Edit › Device Map Options… › Library."
        }
        TextField {
            id: _styleName
            objectName: "editorStyleName"
            Layout.fillWidth: true
            placeholderText: "Style name, e.g. Weapons, red"
            onAccepted: _styleSave.clicked()
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)
            Button {
                actionId: "deviceMap.style.cancel"
                text: "Cancel"
                onClicked: _editorWin.act("style.cancel")
            }
            Button {
                actionId: "deviceMap.style.save"
                id: _styleSave
                text: "Save"
                highlighted: true
                enabled: _styleName.text.trim().length > 0
                onClicked: _editorWin.act("style.save", {name: _styleName.text})
            }
        }
    }
}
