// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style
import "confirm.js" as Confirm

// Options › Voice Settings (09 S181-S193): the engine, voice, speed and volume of every
// Text to Speech action, Test voice, and Download / Remove for voices that need files.
// All the rules are in the Rust VoiceSettingsModel; downloads and Test voice end on other
// threads, so the model is refreshed from a timer while this shows.
Item {
    id: _root

    objectName: "voiceSettings"

    implicitHeight: _column.implicitHeight
    implicitWidth: Style.dp(520)

    // The Rust VoiceSettingsModel (Gremlin.Backend); it lives as long as this row.
    readonly property VoiceSettingsModel _model: VoiceSettingsModel {}

    Timer {
        interval: 250
        repeat: true
        running: _root.visible
        onTriggered: _model.refresh()
    }

    // Microsoft online asks once (09 S190). Cancel leaves the engine as it was.
    readonly property string _confirmText: _model.confirmText
    on_ConfirmTextChanged: {
        if (_confirmText.length === 0)
            return
        var asked = Confirm.ask(_root, {
            title: "Use Microsoft online voices?",
            text: _confirmText,
            note: "You can pick another engine whenever you like.",
            action: "Use Microsoft online",
            onAccept: function() { _model.confirmOnline(true) },
            onCancel: function() { _model.confirmOnline(false) }
        })
        if (asked === null)
            _model.confirmOnline(false)
    }

    ColumnLayout {
        id: _column

        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(10)

        // Engine
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(12)
            Label {
                Layout.preferredWidth: Style.dp(80)
                text: "Engine"
                color: Style.fgSoft
            }
            ComboBox {
                id: _engine
                objectName: "voiceEngine"
                Layout.fillWidth: true
                model: _model.engineNames
                currentIndex: _model.engineIndex
                onActivated: (index) => {
                    _model.chooseEngine(index)
                    // A pick that was not saved (the Microsoft online question) shows the
                    // old engine again.
                    currentIndex = Qt.binding(() => _model.engineIndex)
                }
            }
        }

        // Voice
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(12)
            Label {
                Layout.preferredWidth: Style.dp(80)
                text: "Voice"
                color: Style.fgSoft
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Style.dp(2)
                ComboBox {
                    id: _voice
                    objectName: "voiceVoice"
                    Layout.fillWidth: true
                    model: _model.voiceNames
                    currentIndex: _model.voiceIndex
                    onActivated: (index) => {
                        _model.chooseVoice(index)
                        currentIndex = Qt.binding(() => _model.voiceIndex)
                    }
                }
                Label {
                    objectName: "voiceDetail"
                    Layout.fillWidth: true
                    text: _model.voiceDetails.length > _model.voiceIndex
                        ? _model.voiceDetails[_model.voiceIndex] : ""
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(12)
                    elide: Text.ElideRight
                }
            }
        }

        // Speed: saved when the slider is let go.
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(12)
            Label {
                Layout.preferredWidth: Style.dp(80)
                text: "Speed"
                color: Style.fgSoft
            }
            Slider {
                id: _speed
                objectName: "voiceSpeed"
                Layout.fillWidth: true
                from: 0.5
                to: 2.0
                stepSize: 0.05
                value: _model.speed
                onPressedChanged: {
                    if (pressed)
                        return
                    _model.speed = value
                    value = Qt.binding(() => _model.speed)
                }
                onMoved: if (!pressed) _model.speed = value
            }
            Label {
                Layout.preferredWidth: Style.dp(56)
                text: _speed.value.toFixed(2).replace(/0$/, "") + "x"
                horizontalAlignment: Text.AlignRight
            }
        }

        // Volume
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(12)
            Label {
                Layout.preferredWidth: Style.dp(80)
                text: "Volume"
                color: Style.fgSoft
            }
            Slider {
                id: _volume
                objectName: "voiceVolume"
                Layout.fillWidth: true
                from: 0
                to: 100
                stepSize: 1
                value: _model.volume
                onPressedChanged: {
                    if (pressed)
                        return
                    _model.volume = Math.round(value)
                    value = Qt.binding(() => _model.volume)
                }
                onMoved: if (!pressed) _model.volume = Math.round(value)
            }
            Label {
                Layout.preferredWidth: Style.dp(56)
                text: Math.round(_volume.value) + "%"
                horizontalAlignment: Text.AlignRight
            }
        }

        // Test voice
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(12)
            Item { Layout.preferredWidth: Style.dp(80) }
            Button {
                objectName: "voiceTest"
                text: _model.testing ? "Stop" : "Test voice"
                onClicked: _model.testVoice()
            }
        }

        // Download / Remove (09 S183-S185)
        RowLayout {
            Layout.fillWidth: true
            visible: _model.downloadVisible || _model.removeVisible
            spacing: Style.dp(12)
            Item { Layout.preferredWidth: Style.dp(80) }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Style.dp(4)
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(8)
                    Button {
                        objectName: "voiceDownload"
                        visible: _model.downloadVisible && !_model.downloading
                        text: _model.downloadText
                        onClicked: _model.download()
                    }
                    ProgressBar {
                        objectName: "voiceProgress"
                        Layout.fillWidth: true
                        visible: _model.downloading
                        from: 0
                        to: 1
                        value: _model.progress
                    }
                    Label {
                        visible: _model.downloading
                        text: _model.downloadText
                        color: Style.fgSoft
                    }
                    Button {
                        objectName: "voiceCancel"
                        visible: _model.downloading
                        text: "Cancel"
                        onClicked: _model.cancelDownload()
                    }
                    Button {
                        objectName: "voiceRemove"
                        visible: _model.removeVisible
                        text: "Remove"
                        onClicked: _model.remove()
                    }
                }
                Label {
                    objectName: "voiceDownloadDetail"
                    Layout.fillWidth: true
                    visible: _model.downloadVisible && !_model.downloading
                    text: _model.downloadDetail
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(12)
                    wrapMode: Text.Wrap
                }
            }
        }

        // The grey note line (a fallback or an error shows in the warning colour).
        Label {
            objectName: "voiceNote"
            Layout.fillWidth: true
            text: _model.note
            wrapMode: Text.Wrap
            color: _model.noteWarn ? Style.warn : Style.fgMuted
            font.pixelSize: Style.dp(12)
        }
    }
}
