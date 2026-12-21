// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's Copy Device Map / Apply Template dialog. Part of
// DialogDeviceMappingEditor.qml (_copyDlg); names it uses are the editor's.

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
    id: _copyDlg
    // For the editor: its own code reaches these by these names.
    property alias copyMirror: _copyMirror
    property alias copyBg: _copyBg
    title: _editorWin._copyFrom && _editorWin._copyFrom.template ? "Apply Template" : "Copy Device Map"
    modal: true
    // Another device's layout is usually the other hand's; a template is not.
    onOpened: {
        _copyMirror.checked = !(_editorWin._copyFrom && _editorWin._copyFrom.template)
        // Off by default (07 S76).
        _copyBg.checked = false
    }
    anchors.centerIn: parent
    width: Style.dp(460)
    standardButtons: Dialog.NoButton
    closePolicy: Popup.CloseOnEscape
    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(10)
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fg
            text: "Replace this map's chips, leaders and drawings with "
                  + (_editorWin._copyFrom && _editorWin._copyFrom.template ? "the template " : "the layout of ")
                  + (_editorWin._copyFrom ? _editorWin._copyFrom.name : "") + "?"
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            text: _copyBg.checked
                  ? "This device's background is replaced too. Nothing is saved until you save, and Undo puts the old layout back."
                  : "This device's background stays. Nothing is saved until you save, and Undo puts the old layout back."
        }
        CheckBox {
            noAction: "A tick that Copy Device Map reads when it runs."
            id: _copyBg
            objectName: "dmeCopyBgTick"
            checked: false
            text: "Copy the background too"
        }
        CheckBox {
            noAction: "A tick that Copy Device Map reads when it runs."
            id: _copyMirror
            checked: true
            text: "Mirror left to right (for the other hand's stick)"
        }
        CheckBox {
            noAction: "Only sets the Mirror pictures option value."
            text: "Mirror images too"
            enabled: _copyMirror.checked
            checked: _opts.values["mirror-pictures"] === true
            onToggled: _opts.set("mirror-pictures", checked)
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)
            Button {
                actionId: "deviceMap.copyLayout.cancel"
                text: "Cancel"
                onClicked: _editorWin.act("copyLayout.cancel")
            }
            Button {
                actionId: "deviceMap.copyLayout.apply"
                text: _editorWin._copyFrom && _editorWin._copyFrom.template ? "Apply Template" : "Copy Device Map"
                highlighted: true
                onClicked: _editorWin.act("copyLayout.apply", {mirror: _copyMirror.checked, background: _copyBg.checked})
            }
        }
    }
}
