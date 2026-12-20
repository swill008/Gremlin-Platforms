// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI

// Help → Save Diagnostics… and the Live Log Reader's Debug tab (01 S132, S212, S213; picture 20):
// one zip of the parts that are ticked, each with its size, the total of the ticked parts
// beside Save…, and the option to trace for a few minutes first. Written in the background
// (native/crates/ui diagnostics_model.rs); the result shows here.
ApplicationWindow {
    id: _win

    EscapeCloses { host: _win }
    font.pixelSize: Style.fontSize
    width: Style.fitWidth(Style.dp(600), Screen)
    height: Style.fitHeight(Style.dp(600), Screen)
    minimumWidth: Style.fitWidth(Style.dp(460), Screen)
    minimumHeight: Style.fitHeight(Style.dp(520), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: qsTr("Save Diagnostics")

    property bool _failed: false

    // Starts writing the zip at url (the Save dialog's choice): at once, or after the
    // trace countdown when "Trace for N minutes first" is ticked.
    function saveTo(url) {
        _failed = false
        return _diag.saveAsync(String(url))
    }

    // Close during the countdown stops it and puts tracing back as it was (S213).
    onClosing: _diag.stopCountdown()

    // The Rust Diagnostics (Gremlin.Backend); it lives as long as this window.
    readonly property Diagnostics _diag: Diagnostics {}
    readonly property var _parts: JSON.parse(_diag.partsJson)
    Connections {
        target: _win._diag
        function onSaved(ok, message) { _win._failed = !ok }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(16)
        spacing: Style.dp(6)

        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: "This saves one zip to send with a problem report. Tick what goes in it. "
                + "Your user name in folder paths is replaced by <user>."
            textFormat: Text.PlainText
        }

        Repeater {
            model: _win._parts
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: Style.dp(8)
                CheckBox {
                    objectName: "diagPart_" + modelData.id
                    Layout.fillWidth: true
                    text: modelData.label
                    checked: modelData.ticked
                    enabled: !_diag.counting
                    onToggled: _diag.setTicked(modelData.id, checked)
                }
                Label {
                    text: modelData.size
                    color: Style.fgMuted
                    horizontalAlignment: Text.AlignRight
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(4)
            Layout.preferredHeight: 1
            color: Style.line
        }

        RowLayout {
            spacing: Style.dp(8)
            CheckBox {
                objectName: "diagTraceFirst"
                text: "Trace for"
                checked: _diag.traceFirst
                enabled: !_diag.counting
                onToggled: _diag.setTraceFirst(checked)
            }
            TextField {
                id: _minutes
                objectName: "diagMinutes"
                Layout.preferredWidth: Style.dp(52)
                horizontalAlignment: Text.AlignHCenter
                validator: IntValidator { bottom: 1; top: 30 }
                enabled: !_diag.counting
                readonly property int held: _diag.minutes
                function show() { text = String(held) }
                onHeldChanged: if (!activeFocus) show()
                Component.onCompleted: show()
                onEditingFinished: { _diag.setMinutes(text); show() }
            }
            Label { text: "minutes first, then save" }
        }

        Label {
            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(32)
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            textFormat: Text.PlainText
            text: "Traces the devices ticked on the Trace tab, or every device when none is "
                + "ticked. Do the steps while it counts down."
        }

        Label {
            visible: _diag.counting
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: _diag.countdownText
        }

        RowLayout {
            Layout.topMargin: Style.dp(6)
            spacing: Style.dp(12)
            Button {
                objectName: "diagSave"
                text: qsTr("Save…")
                enabled: !_diag.busy && _diag.canSave
                onClicked: {
                    _saveDialog.currentFile = _diag.defaultFileUrl()
                    _saveDialog.open()
                }
            }
            Label {
                objectName: "diagTotal"
                text: _diag.totalText
                color: Style.fgMuted
            }
            BusyIndicator {
                visible: _diag.busy
                running: _diag.busy
                Layout.preferredWidth: Style.dp(28)
                Layout.preferredHeight: Style.dp(28)
            }
            Label {
                visible: _diag.busy
                text: "Saving…"
                color: Style.fgMuted
            }
        }

        Label {
            id: _result
            Layout.fillWidth: true
            wrapMode: Text.WrapAnywhere
            textFormat: Text.PlainText
            text: _diag.busy ? "" : _diag.message
            color: _win._failed ? Style.dangerText : Style.fg
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            Button {
                text: qsTr("Close")
                onClicked: _win.close()
            }
        }
    }

    // Opens in the last folder diagnostics were saved to, else the
    // Desktop (01 S132, S143).
    FilePicker {
        id: _saveDialog
        kind: "diagnostics"
        mode: "save"
        title: "Save Diagnostics"
        folder: _diag.desktopUrl
        defaultSuffix: "zip"
        nameFilters: ["Zip files (*.zip)"]
        onPicked: (selected) => _win.saveTo(selected)
    }
}
