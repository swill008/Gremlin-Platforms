// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI
import "window_actions.js" as WindowActions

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
    onClosing: { _diag.stopCountdown(); _actions = WindowActions.closeWindow(_actions) }

    // The window's declared actions (13 S119).
    property string _actions: ""
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)
    Component.onCompleted: {
        _actions = Commands.openWindow(_win, "diagnostics")
        Commands.defineActions(_actions, [
            { id: "diagnostics.part", text: qsTr("Include part"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The part's shown name.",
                        choices: () => _win._parts.map(p => p.label) },
                      { name: "checked", type: "bool", required: true,
                        about: "True to put the part in the zip." } ],
              enabled: () => !_diag.counting,
              reason: () => qsTr("Wait for the trace countdown to end."),
              run: (a) => {
                  for (const p of _win._parts)
                      if (p.label.toLowerCase() === String(a.row).toLowerCase())
                          _diag.setTicked(p.id, a.checked)
              } },
            { id: "diagnostics.traceFirst", text: qsTr("Trace for"),
              args: [ { name: "checked", type: "bool", required: true,
                        about: "True to trace for a few minutes before saving." } ],
              enabled: () => !_diag.counting,
              reason: () => qsTr("Wait for the trace countdown to end."),
              checked: () => _diag.traceFirst,
              run: (a) => { _diag.setTraceFirst(a.checked) } },
            { id: "diagnostics.save", text: qsTr("Save…"),
              args: [ { name: "path", type: "string", required: false,
                        about: "The zip file to write; without it the Save dialog opens." } ],
              enabled: () => !_diag.busy && _diag.canSave,
              reason: () => _diag.busy ? qsTr("Saving is running.") : qsTr("Tick at least one part."),
              run: (a) => {
                  if (a && a.path) {
                      _win.saveTo(a.path)
                  } else {
                      _saveDialog.currentFile = _diag.defaultFileUrl()
                      _saveDialog.open()
                  }
              } },
            { id: "diagnostics.close", text: qsTr("Close"), shortcut: "Escape",
              run: () => { _win.close() } }
        ])
    }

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
                + "Your user name is replaced by <user name>, and your user, data and Device Library "
                + "folders by <user folder>, <data folder> and <Device Library folder>."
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
                    actionId: "diagnostics.part"
                    Layout.fillWidth: true
                    text: modelData.label
                    checked: modelData.ticked
                    enabled: !_diag.counting
                    onToggled: Commands.runOwn(_win._actions, "diagnostics.part", {row: modelData.label, checked: checked})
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
                actionId: "diagnostics.traceFirst"
                text: "Trace for"
                checked: _diag.traceFirst
                enabled: !_diag.counting
                onToggled: Commands.runOwn(_win._actions, "diagnostics.traceFirst", {checked: checked})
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
                actionId: "diagnostics.save"
                text: qsTr("Save…")
                enabled: !_diag.busy && _diag.canSave
                onClicked: Commands.runOwn(_win._actions, "diagnostics.save")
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
                actionId: "diagnostics.close"
                text: qsTr("Close")
                onClicked: Commands.runOwn(_win._actions, "diagnostics.close")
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
