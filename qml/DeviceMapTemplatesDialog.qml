// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's Templates dialog (File › Templates › Manage Templates).
// Part of DialogDeviceMappingEditor.qml (_templatesDlg); names it uses are the editor's.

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
    id: _templatesDlg
    // For the editor: its own code reaches these by these names.
    property alias templatesMessage: _templatesMessage
    title: "Templates"
    modal: true
    anchors.centerIn: parent
    width: Style.dp(560)
    height: Math.min(Style.dp(520), _editorWin.height - Style.dp(80))
    standardButtons: Dialog.NoButton
    closePolicy: Popup.CloseOnEscape
    onOpened: {
        _templatesMessage.clear()
        _editorWin.refreshTemplates()
    }
    property string renaming: ""
    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(8)
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            text: _editorWin.templateList.length
                  ? "Each template has its own folder with copies of its images. Export… writes one, images and all, to a .gtemplate file you can share, and Import… adds one."
                  : "No templates yet. To keep this layout as one, choose File › Templates › Save Layout as Template…."
        }
        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Style.dp(4)
            model: _editorWin.templateList
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: RowLayout {
                required property var modelData
                width: ListView.view.width
                spacing: Style.dp(6)
                // The shared Rename box (01 S135): Enter or a click
                // away saves once, Esc cancels.
                RenameField {
                    Layout.fillWidth: true
                    name: modelData.name
                    open: _templatesDlg.renaming === modelData.name
                    onRenamed: (newName) => {
                        if (!_hw.renameTemplate(modelData.name, newName))
                            _editorWin.tellFailure("Rename Failed", _hw.templateError())
                    }
                    onEnded: {
                        _templatesDlg.renaming = ""
                        open = Qt.binding(() => _templatesDlg.renaming === modelData.name)
                        _editorWin.refreshTemplates()
                    }
                }
                Label {
                    Layout.fillWidth: true
                    visible: _templatesDlg.renaming !== modelData.name
                    color: Style.fg
                    elide: Text.ElideRight
                    text: modelData.name + "  ·  " + modelData.count + (modelData.count === 1 ? " item" : " items")
                }
                Button {
                    actionId: "deviceMap.templates.rename"
                    text: "Rename"
                    onClicked: _editorWin.act("templates.rename", {row: modelData.name})
                }
                Button {
                    actionId: "deviceMap.templates.export"
                    text: "Export…"
                    onClicked: _editorWin.act("templates.export", {row: modelData.name})
                }
                DangerButton {
                    actionId: "deviceMap.templates.delete"
                    objectName: "templateDelete"
                    text: "Delete"
                    onClicked: _editorWin.act("templates.delete", {row: modelData.name})
                }
            }
        }
        MessageLine {
            id: _templatesMessage
            objectName: "templatesMessage"
            Layout.fillWidth: true
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(8)
            Button {
                actionId: "deviceMap.templates.import"
                text: "Import…"
                onClicked: _editorWin.act("templates.import")
            }
            Item { Layout.fillWidth: true }
            Button {
                actionId: "deviceMap.templates.close"
                text: "Close"
                onClicked: _editorWin.act("templates.close")
            }
        }
    }
}
