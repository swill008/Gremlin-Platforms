// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm

Item {
    id: _root

    // A program path as the chooser writes it: backslashes (gripe 78).
    function backslashed(path) {
        return String(path).replace(/\//g, "\\")
    }

    // Removes row index; an entry with a profile or program asks first
    // (01 S140). Settings changes are in History.
    function askRemove(index, profile, program) {
        if (!profile && !program) {
            _model.removeEntry(index)
            return
        }
        var name = function(path) {
            var s = String(path)
            return s.substring(Math.max(s.lastIndexOf("/"), s.lastIndexOf("\\")) + 1)
        }
        var what = profile && program
            ? "Profile " + name(profile) + " won't load for " + name(program) + " any more."
            : profile ? "Profile " + name(profile) + " is removed from the list."
            : "Program " + name(program) + " is removed from the list."
        Confirm.ask(_root, {
            title: "Remove auto-load entry?",
            text: what,
            undoable: true,
            action: "Remove Entry",
            onAccept: function() { _model.removeEntry(index) }
        })
    }

    // The Rust ProfileAutoLoadingModel (Gremlin.Backend); it lives as long as this row.
    readonly property ProfileAutoLoadingModel _model: ProfileAutoLoadingModel {}

    // The choosers open in the last folder used (01 S143): profiles in the
    // profiles folder at first, programs anywhere.
    FilePicker {
        id: _profileFileDialog
        objectName: "autoLoadProfilePicker"

        property var associatedField

        kind: "profile"
        nameFilters: ["Profile files (*.xml)"]
        title: "Choose Profile"
        folder: backend.profilesFolderUrl()

        onPicked: (selected) => {
            associatedField.text =
                _profileFileDialog.localPath(selected)
        }
    }

    FilePicker {
        id: _executableFileDialog
        objectName: "autoLoadProgramPicker"

        property var associatedField

        kind: "other"
        nameFilters: ["Executable files (*.exe)"]
        title: "Choose Program"

        onPicked: (selected) => {
            associatedField.text =
                _executableFileDialog.localPath(selected)
        }
    }

    Dialog {
        id: _executableSelectorDialog

        property int selectedIndex: -1
        property string selectedValue: ""
        property var associatedField

        title: "Choose Program"
        standardButtons: Dialog.Ok | Dialog.Cancel
        modal: true

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: parent.width * 0.8
        height: parent.height * 0.8

        ColumnLayout {
            id: _dialogContent

            anchors.fill: parent

            JGListView {
                id: _processListViee

                Layout.fillWidth: true
                Layout.fillHeight: true

                spacing: Style.dp(5)

                // The Rust ProcessListModel (Gremlin.Backend).
                readonly property ProcessListModel _processes: ProcessListModel {}
                model: _processes

                delegate: Button {
                    width: ListView.view.width

                    contentItem: Label {
                        text: _root.backslashed(model.display)
                        horizontalAlignment: Text.AlignLeft
                    }

                    highlighted: index === _executableSelectorDialog.selectedIndex

                    onClicked: () => {
                        _executableSelectorDialog.selectedIndex = index
                        _executableSelectorDialog.selectedValue = _root.backslashed(model.display)
                    }
                }
            }
        }

        onAccepted: () => {
            if (selectedIndex != -1) {
                associatedField.text = selectedValue
            }
        }

        onAboutToShow: () => {
            _processListViee.model.refresh()
        }
    }

    implicitHeight: _content.implicitHeight
    implicitWidth: _content.implicitWidth

    ColumnLayout {
        id: _content
        anchors.fill: parent

        Repeater {
            model: _model

            delegate: AutoLoadEntry {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignRight

                profile: model.profile
                executable: model.executable
                isEnabled: model.isEnabled
            }
        }

        Button {
            Layout.alignment: Qt.AlignCenter

            text: "New Entry"

            onClicked: () => { _model.newEntry() }
        }
    }

    component AutoLoadEntry : Item {
        property alias profile: _profile.text
        property alias executable: _executable.text
        property alias isEnabled: _isEnabled.checked

        implicitHeight: _item.implicitHeight

        ColumnLayout {
            id: _item

            anchors.fill: parent

            // The switch and the red remove button (01 S140; asks first when the
            // row holds anything), then one line per file: "Program" and "Profile"
            // (gripe 78).
            RowLayout {
                spacing: Style.dp(4)

                LayoutHorizontalSpacer {}

                Switch {
                    id: _isEnabled

                    text: checked ? "On" : "Off"

                    onToggled: () => { model.isEnabled = checked }
                }

                DangerButton {
                    objectName: "autoLoadRemove"
                    horizontalPadding: Style.dp(4)
                    text: bsi.icons.remove
                    font.family: Style.iconFont
                    font.pixelSize: Style.dp(17)
                    ToolTip.visible: hovered
                    ToolTip.text: "Remove this entry"

                    onClicked: () => { _root.askRemove(index, _profile.text, _executable.text) }
                }
            }

            // Program path field with a button to enable editing, to support
            // usage of regular expressions.
            RowLayout {
                spacing: Style.dp(4)

                Label {
                    Layout.preferredWidth: Style.dp(64)
                    text: "Program"
                }

                JGTextField {
                    id: _executable

                    objectName: "autoLoadProgramField"
                    Layout.fillWidth: true

                    readOnly: true
                    onTextChanged: () => { model.executable = text }
                }

                Button {
                    objectName: "autoLoadProgramEdit"
                    text: bsi.icons.edit
                    font.family: Style.iconFont

                    checkable: true

                    onToggled: () => { _executable.readOnly = !checked }
                }

                Button {
                    objectName: "autoLoadProgramChoose"
                    horizontalPadding: Style.dp(4)
                    text: "Choose File\u2026"
                    onClicked: () => {
                        _executableFileDialog.associatedField = _executable
                        _executableFileDialog.open()
                    }
                }

                Button {
                    objectName: "autoLoadProgramRunning"
                    horizontalPadding: Style.dp(4)
                    text: "Running Programs\u2026"

                    onClicked: () => {
                        _executableSelectorDialog.associatedField = _executable
                        _executableSelectorDialog.open()
                    }
                }
            }

            RowLayout {
                spacing: Style.dp(4)

                Label {
                    Layout.preferredWidth: Style.dp(64)
                    text: "Profile"
                }

                JGTextField {
                    id: _profile

                    objectName: "autoLoadProfileField"
                    Layout.fillWidth: true

                    readOnly: true
                    onTextChanged: () => { model.profile = text }
                }

                Button {
                    objectName: "autoLoadProfileChoose"
                    horizontalPadding: Style.dp(4)
                    text: "Choose File\u2026"
                    onClicked: () => {
                        _profileFileDialog.associatedField = _profile
                        _profileFileDialog.open()
                    }
                }
            }

            LayoutVerticalSpacer {
                Layout.preferredHeight: Style.dp(10)
            }
        }
    }
}
