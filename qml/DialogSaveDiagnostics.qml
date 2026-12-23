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
import "row_lookup.js" as RowLookup
import "window_actions.js" as WindowActions

// Help → Save Diagnostics… and the Live Log Reader's Debug tab (01 S132, S212, S213, S239,
// S240, S251-S253; pictures claude/plans/2026-12-23-tour-pictures/save-diagnostics-tree.png,
// save-diagnostics-suggested.png and save-diagnostics-scanning.png): one zip of the selected
// files, chosen in one tree of parts and files (DiagnosticsFileTree.qml) that shows at once and
// opens on Suggested; the privacy check over them, which runs after the tree shows, with its
// progress (DiagnosticsPrivacyBox.qml; it only warns); "Please describe your issue here", written
// at the top of README.txt; the zip's real size beside Save…; the option to trace for a few
// minutes first; and Show Zip File after a save. Written in the background (native/crates/ui
// diagnostics_model.rs); the result shows here. Everything but Close scrolls when the window is
// shorter than the picture, so Close is always whole (to-do 236).
ApplicationWindow {
    id: _win

    EscapeCloses { host: _win }
    font.pixelSize: Style.fontSize
    width: Style.fitWidth(Style.dp(600), Screen)
    height: Style.fitHeight(Style.dp(1091), Screen)
    minimumWidth: Style.fitWidth(Style.dp(460), Screen)
    minimumHeight: Style.fitHeight(Style.dp(520), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: qsTr("Save Diagnostics")

    property bool _failed: false

    // Starts writing the zip at url (the Save dialog's choice): at once, or after the
    // trace countdown when "Trace for N minutes first" is selected.
    function saveTo(url) {
        _failed = false
        return _diag.saveAsync(String(url))
    }

    // Close during the countdown stops it and puts tracing back as it was (S213).
    onClosing: { _diag.stopCountdown(); _actions = WindowActions.closeWindow(_actions) }

    // The window's declared actions (13 S119). A row is named by its key (the part's id) or
    // its shown name, through the shared lookup (13 S124).
    property string _actions: ""
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)
    Component.onCompleted: {
        _actions = Commands.openWindow(_win, "diagnostics")
        const picking = () => !_diag.counting && !!_win._tree.listed
        const pickReason = () => _diag.counting ? qsTr("Wait for the trace countdown to end.")
                                                : qsTr("Wait for the file list.")
        const part = (row) => RowLookup.find(_win._tree.parts || [], String(row),
                                             p => p.id, p => p.label)
        Commands.defineActions(_actions, [
            { id: "diagnostics.part", text: qsTr("Include part"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The part's key or shown name.",
                        choices: () => (_win._tree.parts || []).map(p => p.label) },
                      { name: "checked", type: "bool", required: true,
                        about: "True to select every file of the part, false to clear them." } ],
              enabled: picking, reason: pickReason,
              run: (a) => { _diag.selectPart(part(a.row).id, a.checked) } },
            { id: "diagnostics.file", text: qsTr("Include file"),
              args: [ { name: "part", type: "string", required: true,
                        about: "The part's key or shown name." },
                      { name: "name", type: "string", required: true,
                        about: "The file's name in the zip, or as the list shows it." },
                      { name: "checked", type: "bool", required: true,
                        about: "True to put the file in the zip." } ],
              enabled: picking, reason: pickReason,
              run: (a) => {
                  const p = part(a.part)
                  const f = RowLookup.find(p.files, String(a.name), x => x.name, x => x.shown || x.name)
                  _diag.selectFile(p.id, f.name, a.checked)
              } },
            { id: "diagnostics.suggested", text: qsTr("Suggested"),
              enabled: picking, reason: pickReason,
              checked: () => !!_win._tree.onSuggested,
              run: () => { _diag.selectSet("suggested") } },
            { id: "diagnostics.all", text: qsTr("All"),
              enabled: picking, reason: pickReason,
              run: () => { _diag.selectSet("all") } },
            { id: "diagnostics.none", text: qsTr("None"),
              enabled: picking, reason: pickReason,
              run: () => { _diag.selectSet("none") } },
            { id: "diagnostics.sort", text: qsTr("Sort by"),
              args: [ { name: "column", type: "choice", required: true,
                        about: "The heading clicked; the same one again turns the order round.",
                        choices: () => ["Name", "Type", "Date", "Size"] } ],
              run: (a) => { _diag.sortBy(String(a.column)) } },
            { id: "diagnostics.expand", text: qsTr("Show files"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The part's key or shown name.",
                        choices: () => (_win._tree.parts || []).map(p => p.label) },
                      { name: "open", type: "bool", required: true,
                        about: "True to show the part's files, false to fold them." } ],
              run: (a) => { _diag.setOpen(part(a.row).id, a.open) } },
            { id: "diagnostics.describe", text: qsTr("Please describe your issue here"),
              args: [ { name: "text", type: "string", required: true,
                        about: "What you were doing, what you expected, what happened." } ],
              run: (a) => { _describe.text = String(a.text) } },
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
              reason: () => _diag.busy ? qsTr("Saving is running.")
                          : _diag.counting ? qsTr("Wait for the trace countdown to end.")
                          : !_win._tree.listed ? qsTr("Wait for the file list.")
                          : qsTr("Select at least one file."),
              run: (a) => {
                  if (a && a.path) {
                      _win.saveTo(a.path)
                  } else {
                      _saveDialog.currentFile = _diag.defaultFileUrl()
                      _saveDialog.open()
                  }
              } },
            { id: "diagnostics.showZip", text: qsTr("Show Zip File"),
              enabled: () => _diag.canShowZip,
              reason: () => qsTr("Save the zip first."),
              run: () => { _diag.showZipFile() } },
            { id: "diagnostics.close", text: qsTr("Close"), shortcut: "Escape",
              run: () => { _win.close() } }
        ])
    }

    // The Rust Diagnostics (Gremlin.Backend); it lives as long as this window.
    readonly property Diagnostics _diag: Diagnostics {}
    // The parts and their files (01 S251), and the privacy check (01 S240, S252), both worked
    // out off the window's thread.
    readonly property var _tree: JSON.parse(_diag.treeJson)
    readonly property var _preview: JSON.parse(_diag.previewJson)
    Connections {
        target: _win._diag
        function onSaved(ok, message) { _win._failed = !ok }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(16)
        spacing: Style.dp(6)

        ScrollView {
            id: _scroll
            objectName: "diagScroll"
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                width: _scroll.availableWidth
                spacing: Style.dp(6)

                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "This saves one zip to send with a problem report. Select what goes in it. "
                        + "Your user name and computer name are replaced by <user name> and <computer name>, "
                        + "and your user, data and Device Library folders by <user folder>, <data folder> "
                        + "and <Device Library folder>."
                    textFormat: Text.PlainText
                }

                DiagnosticsFileTree {
                    win: _win
                    Layout.fillWidth: true
                }

                DiagnosticsPrivacyBox {
                    preview: _win._preview
                    Layout.fillWidth: true
                    Layout.preferredHeight: implicitHeight
                }

                // 01 S253: written at the top of README.txt; an empty box writes nothing.
                Label {
                    Layout.topMargin: Style.dp(6)
                    textFormat: Text.PlainText
                    text: qsTr("Please describe your issue here")
                }
                TextArea {
                    id: _describe
                    objectName: "diagDescription"
                    Layout.fillWidth: true
                    Layout.preferredHeight: Style.dp(96)
                    wrapMode: TextEdit.Wrap
                    placeholderText: qsTr("What were you doing, what did you expect, and what happened?")
                    onTextChanged: _diag.setDescription(text)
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
                    text: "Traces the devices selected on the Trace tab, or every device when none is "
                        + "selected. Do the steps while it counts down."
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

                // "Diagnostics saved to <path>." with Show Zip File beside it (01 S253).
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(12)
                    Label {
                        id: _result
                        objectName: "diagResult"
                        Layout.fillWidth: true
                        wrapMode: Text.WrapAnywhere
                        textFormat: Text.PlainText
                        text: _diag.busy ? "" : _diag.message
                        color: _win._failed ? Style.dangerText : Style.fg
                    }
                    Button {
                        objectName: "diagShowZip"
                        actionId: "diagnostics.showZip"
                        visible: _diag.canShowZip
                        text: qsTr("Show Zip File")
                        onClicked: Commands.runOwn(_win._actions, "diagnostics.showZip")
                    }
                }
            }
        }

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
