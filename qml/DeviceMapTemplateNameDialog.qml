// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's Save Layout as Template dialog. Part of
// DialogDeviceMappingEditor.qml (_templateNameDlg); names it uses are the editor's.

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
    id: _templateNameDlg
    // For the editor: its own code reaches these by these names.
    property alias templateName: _templateName
    title: "Save Layout as Template"
    modal: true
    anchors.centerIn: parent
    width: Style.dp(420)
    standardButtons: Dialog.NoButton
    closePolicy: Popup.CloseOnEscape
    onOpened: {
        _templateName.text = targetName
        _templateName.selectAll()
        _templateName.forceActiveFocus()
    }
    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(10)
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            text: "This saves the layout's chips, leaders and drawings under a name. You can apply it to any device later with File › Templates › Apply Template."
        }
        TextField {
            id: _templateName
            objectName: "editorTemplateName"
            Layout.fillWidth: true
            placeholderText: "Template name"
            onAccepted: _templateSave.clicked()
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)
            Button {
                actionId: "deviceMap.templateName.cancel"
                text: "Cancel"
                onClicked: _editorWin.act("templateName.cancel")
            }
            Button {
                actionId: "deviceMap.templateName.save"
                id: _templateSave
                text: "Save"
                highlighted: true
                enabled: _templateName.text.trim().length > 0
                onClicked: _editorWin.act("templateName.save", {name: _templateName.text})
            }
        }
    }
}
