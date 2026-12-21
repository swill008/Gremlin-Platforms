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
    id: _edit

    property PlaySoundModel action

    Component.onCompleted: ActionKinds.attach(_edit, "playSound", [
        ActionKinds.press("editor.playSound.select.file", "Select File",
            function(n, a) { n.selectFile(a.path) },
            { args: [{ name: "path", type: "string", required: false,
                       about: "The sound file to use; the file chooser opens when left out." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_edit, "playSound")

    // With a path the sound is kept at once; without, the chooser opens.
    function selectFile(path) {
        if (path)
            _keepError.text = action.keepSound("file:///" + String(path).replace(/\\/g, "/"))
        else
            _fileDialog.open()
    }

    implicitHeight: _content.height

    // The file row, then Volume beside it or on the next line in a narrow
    // pane.
    Flow {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(10)

        // The file row, with the line about where a kept sound is under it.
        Column {
            id: _fileBlock

            width: _fileRow.beside >= _fileRow.least ? _fileRow.beside : _content.width
            spacing: Style.dp(3)

            RowLayout {
                id: _fileRow

                // The least the file row takes: label, the hint and Select File.
                readonly property real least: Style.dp(110) + _soundFilename.Layout.minimumWidth
                    + _selectFile.implicitWidth + 2 * spacing
                readonly property real beside: _content.width - _volumeRow.implicitWidth - _content.spacing

                width: _fileBlock.width

                Label {
                    Layout.preferredWidth: Style.dp(110)
                    Layout.minimumWidth: Style.dp(110)

                    text: "Audio filename"
                }

                JGTextField {
                    id: _soundFilename

                    Layout.fillWidth: true

                    // Only the file's name: a kept sound's path names its device by id.
                    text: action.soundShown
                    readOnly: true
                    // Short enough to show in a narrow box; the full hint on hover.
                    placeholderText: "File to play"
                    // The hint's width plus the field's side padding (20 px in this style).
                    Layout.minimumWidth: Math.ceil(_hint.advanceWidth) + Style.dp(24)
                    ToolTip.visible: hovered && text.length === 0
                    ToolTip.text: "Choose the audio file with Select File (.wav, .mp3, .ogg or .flac)."

                    TextMetrics {
                        id: _hint
                        font: _soundFilename.font
                        text: _soundFilename.placeholderText
                    }

                    selectByMouse: true
                }

                Button {
                    id: _selectFile

                    text: "Select File"

                    actionId: "editor.playSound.select.file"
                    onClicked: () => ActionKinds.run(_edit, actionId)
                }
            }

            Label {
                x: Style.dp(110) + _fileRow.spacing
                width: parent.width - x

                visible: action.soundNote.length > 0
                text: action.soundNote
                color: Style.fgMuted
                font.pixelSize: Style.dp(11)
                wrapMode: Text.WordWrap
            }

            // Why a chosen sound wasn't kept; nothing was changed.
            Label {
                id: _keepError

                x: Style.dp(110) + _fileRow.spacing
                width: parent.width - x

                visible: text.length > 0
                color: Style.dangerText
                font.pixelSize: Style.dp(11)
                wrapMode: Text.WordWrap
            }
        }

        RowLayout {
            id: _volumeRow

            Label {
                text: "Volume (%)"
            }

            JGSpinBox {
                objectName: "playSoundVolume"
                Layout.preferredWidth: Style.dp(100)

                value: action.soundVolume
                from: 0
                to: 100

                onValueModified: () => { action.soundVolume = value }
            }
        }
    }

   FileDialog {
        id: _fileDialog

        nameFilters: ["Audio files (*.wav *.mp3 *.ogg *.flac)"]
        title: "Select a File"

        onAccepted: () => {
            // The sound is copied into the folder of the input's device.
            _keepError.text = action.keepSound(selectedFile.toString())
        }
    }
}
