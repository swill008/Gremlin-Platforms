// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Dialogs
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Profile
import Gremlin.Backend
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style

Item {
    id: _root

    property LoadProfileModel action

    // 05 S184: a profile that came in a device file waits to be linked (see Run Command).
    readonly property string _path: action ? action.profile_filename : ""
    readonly property bool unlinked: _linkPick._memory.isUnlinked(_path)

    Component.onCompleted: ActionKinds.attach(_root, "loadProfile", [
        ActionKinds.press("editor.loadProfile.select.file", "Select File",
            function(n, a) { n.selectFile(a.path) },
            { args: [{ name: "path", type: "string", required: false,
                       about: "The profile file to use; the file chooser opens when left out." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "loadProfile")

    // With a path the profile is set at once; without, the chooser opens.
    function selectFile(path) {
        if (path) {
            _profileFilename.text = path
            _root.action.profile_filename = path
        } else if (_root.unlinked) {
            _linkPick.startIn = _linkPick._memory.linkFolder(_root._path)
            _linkPick.open()
        } else {
            _fileDialog.open()
        }
    }

    implicitHeight: _content.height + (_note.visible ? _note.height + Style.dp(8) : 0)

    RowLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        Label {
            Layout.preferredWidth: Style.dp(150)

            text: "Profile filename"
        }

        JGTextField {
            id: _profileFilename

            Layout.fillWidth: true

            objectName: "loadProfileFilename"
            placeholderText: "Enter a profile filename"
            text: _root.unlinked ? _linkPick._memory.shown(_root._path) : _root._path
            readOnly: _root.unlinked
            selectByMouse: true

            onTextChanged: () => {
                if (!_root.unlinked)
                    action.profile_filename = text
            }
        }

        Button {
            objectName: "loadProfileSelectFile"
            text: _root.unlinked ? "Link…" : "Select File"
            highlighted: _root.unlinked
            actionId: "editor.loadProfile.select.file"
            onClicked: () => ActionKinds.run(_root, actionId)
        }
   }

    UnlinkedNote {
        id: _note
        kind: "profile"
        visible: _root.unlinked
        anchors.top: _content.bottom
        anchors.topMargin: Style.dp(8)
        anchors.left: parent.left
        anchors.right: parent.right
    }

    FilePicker {
        id: _linkPick
        objectName: "loadProfileLinkPicker"
        kind: "profile"
        mode: "open"
        title: "Link a Profile"
        nameFilters: ["Profile files (*.xml)"]
        onPicked: (selected) => {
            var path = _linkPick.localPath(selected)
            _root.action.profile_filename = path
            _profileFilename.text = path
        }
    }

   FileDialog {
        id: _fileDialog
        nameFilters: ["Profile files (*.xml)"]
        title: "Choose Profile"
        currentFolder: backend.profilesFolderUrl()
        onAccepted: () =>{
            _profileFilename.text = backend.toLocalPath(selectedFile.toString())
        }
    }
}
