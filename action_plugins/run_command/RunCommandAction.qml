// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Dialogs
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style

Item {
    id: _root

    property RunCommandModel action

    // 05 S184: a program that came in a device file waits to be linked: its box shows the
    // file name read-only and the button is Link…. Picking a file writes the plain local path.
    readonly property string _path: null !== _root.action ? _root.action.executable : ""
    readonly property bool unlinked: _linkPick._memory.isUnlinked(_path)

    Component.onCompleted: ActionKinds.attach(_root, "runCommand", [
        ActionKinds.press("editor.runCommand.select.file", "Select File",
            function(n, a) { n.selectFile(a.path) },
            { args: [{ name: "path", type: "string", required: false,
                       about: "The program to run; the file chooser opens when left out." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "runCommand")

    // With a path the program is set at once; without, the chooser opens.
    function selectFile(path) {
        if (path) {
            _executable.text = path
            _root.action.executable = path
        } else if (_root.unlinked) {
            _linkPick.startIn = _linkPick._memory.linkFolder(_root._path)
            _linkPick.open()
        } else {
            _fileDialog.open()
        }
    }

    implicitHeight: _content.height + (_note.visible ? _note.height + Style.dp(8) : 0)

    // Labels in the first column; too narrow for a label beside its box,
    // each box goes under its label.
    GridLayout {
        id: _content

        readonly property bool wide: width >= Style.dp(110)
            + Math.max(_executable.Layout.minimumWidth + _selectFile.implicitWidth + columnSpacing,
                       _arguments.Layout.minimumWidth)
            + columnSpacing

        anchors.left: parent.left
        anchors.right: parent.right
        columns: 3

        Label {
            Layout.row: 0
            Layout.column: 0
            Layout.columnSpan: _content.wide ? 1 : 3
            Layout.preferredWidth: _content.wide ? Style.dp(110) : -1

            text: "Executable"
        }

        JGTextField {
            id: _executable

            Layout.row: _content.wide ? 0 : 1
            Layout.column: _content.wide ? 1 : 0
            Layout.columnSpan: _content.wide ? 1 : 2
            Layout.fillWidth: true
            // The hint's width plus the field's side padding (20 px in this style).
            Layout.minimumWidth: Math.ceil(_executableHint.advanceWidth) + Style.dp(24)

            text: _root.unlinked ? _linkPick._memory.shown(_root._path) : _root._path
            readOnly: _root.unlinked
            objectName: "runCommandExecutable"
            placeholderText: null !== _root.action
                ? "Choose the program to run."
                : null

            TextMetrics {
                id: _executableHint
                font: _executable.font
                text: _executable.placeholderText
            }

            selectByMouse: true

            onTextChanged: () => {
                if (!_root.unlinked && null !== _root.action && _root.action.executable !== text) {
                    _root.action.executable = text
                }
            }
        }

        Button {
            id: _selectFile

            Layout.row: _content.wide ? 0 : 1
            Layout.column: 2

            objectName: "runCommandSelectFile"
            text: _root.unlinked ? "Link…" : "Select File"
            highlighted: _root.unlinked

            actionId: "editor.runCommand.select.file"
            onClicked: () => ActionKinds.run(_root, actionId)
        }

        Label {
            Layout.row: _content.wide ? 1 : 2
            Layout.column: 0
            Layout.columnSpan: _content.wide ? 1 : 3
            Layout.preferredWidth: _content.wide ? Style.dp(110) : -1

            text: "Arguments"
        }

        JGTextField {
            objectName: "runCommandArguments"
            id: _arguments

            Layout.row: _content.wide ? 1 : 3
            Layout.column: _content.wide ? 1 : 0
            Layout.columnSpan: _content.wide ? 2 : 3
            Layout.fillWidth: true
            // The hint's width plus the field's side padding (20 px in this style).
            Layout.minimumWidth: Math.ceil(_argumentsHint.advanceWidth) + Style.dp(24)

            text: null !== _root.action ? _root.action.arguments : ""
            // Short enough to show in a narrow box; the full hint on hover.
            placeholderText: "Quote values with spaces"
            ToolTip.visible: hovered && text.length === 0
            ToolTip.text: "Arguments split on spaces; quote values containing spaces."

            TextMetrics {
                id: _argumentsHint
                font: _arguments.font
                text: _arguments.placeholderText
            }

            selectByMouse: true

            onTextChanged: () => {
                if (null !== _root.action && _root.action.arguments !== text) {
                    _root.action.arguments = text
                }
            }
        }
    }

    UnlinkedNote {
        id: _note
        kind: "program"
        visible: _root.unlinked
        anchors.top: _content.bottom
        anchors.topMargin: Style.dp(8)
        anchors.left: parent.left
        anchors.right: parent.right
    }

    FilePicker {
        id: _linkPick
        objectName: "runCommandLinkPicker"
        kind: "other"
        mode: "open"
        title: "Link a Program"
        nameFilters: ["Programs (*.exe *.bat *.cmd)", "All files (*)"]
        onPicked: (selected) => {
            var path = _linkPick.localPath(selected)
            _root.action.executable = path
            _executable.text = path
        }
    }

    FileDialog {
        id: _fileDialog

        nameFilters: ["Executables (*.exe *.bat *.cmd)", "All files (*)"]
        title: "Select an Executable"

        onAccepted: () => {
            _executable.text = backend.toLocalPath(selectedFile.toString())
        }
    }
}
