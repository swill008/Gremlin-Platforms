// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// Save Diagnostics' privacy check box (01 S240, S252). While the check runs (picture
// claude/plans/2026-12-23-tour-pictures/save-diagnostics-scanning.png): a spinner with
// "Checking the files for private details…", a progress bar, the file being read with "X of Y
// MB checked", and "The list above is ready…". Then (picture save-diagnostics-tree.png): the
// count of each kind, the first lines found and the hint. It only warns; the person clears
// the files that hold them or saves anyway. `preview` is the parsed previewJson.
Rectangle {
    id: _box

    required property var preview

    objectName: "diagPrivacy"
    implicitHeight: (preview.ready ? _check.implicitHeight : _wait.implicitHeight) + Style.dp(21)
    color: Style.bgCard
    border.color: Style.line
    radius: Style.dp(3)

    // The check is running: the list above is ready already.
    ColumnLayout {
        id: _wait
        objectName: "diagPrivacyWaiting"
        visible: !_box.preview.ready
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: Style.dp(14)
        spacing: Style.dp(8)

        RowLayout {
            spacing: Style.dp(8)
            BusyIndicator {
                running: _wait.visible
                Layout.preferredWidth: Style.dp(28)
                Layout.preferredHeight: Style.dp(28)
            }
            Label {
                textFormat: Text.PlainText
                text: _box.preview.checking || ""
            }
        }
        ProgressBar {
            objectName: "diagPrivacyProgress"
            Layout.fillWidth: true
            from: 0
            to: 1
            value: _box.preview.fraction || 0
        }
        Label {
            objectName: "diagPrivacyProgressText"
            visible: !!_box.preview.progress
            Layout.fillWidth: true
            elide: Text.ElideMiddle
            color: Style.fgMuted
            font.pixelSize: Style.fontSize - Style.dp(2)
            textFormat: Text.PlainText
            text: _box.preview.progress || ""
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            font.pixelSize: Style.fontSize - Style.dp(2)
            textFormat: Text.PlainText
            text: _box.preview.readyLine || ""
        }
    }

    // The check's answer: the count of each kind, the first lines found and the hint.
    ColumnLayout {
        id: _check
        visible: !!_box.preview.ready
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: Style.dp(10)
        anchors.topMargin: Style.dp(10)
        spacing: Style.dp(2)

        Label {
            objectName: "diagPrivacyTitle"
            Layout.fillWidth: true
            Layout.bottomMargin: Style.dp(4)
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: (_box.preview.found || 0) > 0 ? Style.warn : Style.fg
            text: _box.preview.checkTitle || ""
        }

        // Two columns of three kinds each, as the picture.
        RowLayout {
            Layout.fillWidth: true
            spacing: 0
            Repeater {
                model: 2
                delegate: ColumnLayout {
                    required property int index
                    readonly property int _from: index * 3
                    Layout.preferredWidth: Style.dp(270)
                    spacing: 0
                    Repeater {
                        model: (_box.preview.counts || []).slice(_from, _from + 3)
                        delegate: RowLayout {
                            required property var modelData
                            spacing: 0
                            Label {
                                Layout.preferredWidth: Style.dp(150)
                                textFormat: Text.PlainText
                                text: modelData.label
                            }
                            Label {
                                textFormat: Text.PlainText
                                text: String(modelData.count)
                            }
                        }
                    }
                }
            }
        }

        // The first lines found and "and N more lines", 18 px apart (the picture).
        ColumnLayout {
            objectName: "diagPrivacyLines"
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(5)
            spacing: Style.dp(4)

            Repeater {
                model: _box.preview.lines || []
                delegate: RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Style.dp(8)
                    Label {
                        font.family: Style.monoFont
                        font.pixelSize: Style.fontSize - Style.dp(3)
                        color: Style.fgMuted
                        textFormat: Text.PlainText
                        text: modelData.place
                    }
                    Label {
                        Layout.fillWidth: true
                        font.family: Style.monoFont
                        font.pixelSize: Style.fontSize - Style.dp(3)
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: modelData.text
                    }
                }
            }

            Label {
                visible: !!_box.preview.more
                font.family: Style.monoFont
                font.pixelSize: Style.fontSize - Style.dp(3)
                color: Style.fgMuted
                textFormat: Text.PlainText
                text: _box.preview.more || ""
            }
        }

        Label {
            objectName: "diagPrivacyHint"
            visible: !!_box.preview.hint
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(11)
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            textFormat: Text.PlainText
            text: _box.preview.hint || ""
        }
    }
}
