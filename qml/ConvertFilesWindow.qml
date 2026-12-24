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
import "confirm.js" as Confirm
import "window_actions.js" as WindowActions

// ONE-TIME (OT-8): Update your files for the Binding Flow Editor (16 S277-S301, S303; 01 S263-S266,
// pictures 12 and 13). Four phases in one window: the files and the zip (list), the progress
// (converting), the report (report) and the clean-up question under it (cleanup). The rules and
// every text are the Rust ConvertFiles (native/crates/ui convert_window.rs); this file lays them out. The window has no saved
// place (01 S265): MainConvert.qml centres it on the main window. Its actions are convert.*
// (13 S184); `convert` is its window key (13 S161).
ApplicationWindow {
    id: _win

    // The one file a person opened (16 S303); "" for the start's window (every old file).
    property string onlyFile: ""
    // The window closed: a conversion ran in it, and every file passed (16 S282, S303).
    signal finished(bool ran, bool all)

    EscapeCloses { host: _win }
    font.pixelSize: Style.fontSize
    width: Style.fitWidth(Style.dp(720), Screen)
    // The height follows the content (fix round question 3 a): the list, the progress or the
    // report, up to the screen; a longer content scrolls in the ScrollView.
    height: Math.min(Style.fitHeight(Style.dp(900), Screen),
                     _column.implicitHeight + 2 * Style.dp(16))
    // The middle line the window is centred on (MainConvert sets it to the main window's); the
    // window keeps it, and stays on the screen, as its height changes. NaN: not centred.
    property real centreY: NaN
    function keepCentred() {
        if (isNaN(centreY))
            return
        var top = Screen.virtualY
        var room = Screen.desktopAvailableHeight > 0 ? Screen.desktopAvailableHeight : Screen.height
        var wanted = Math.round(centreY - height / 2)
        y = room > 0 ? Math.max(top, Math.min(wanted, top + room - height)) : wanted
    }
    onHeightChanged: keepCentred()
    onCentreYChanged: keepCentred()
    minimumWidth: Style.fitWidth(Style.dp(560), Screen)
    minimumHeight: Math.min(Style.dp(160), height)
    color: Style.background
    U.Universal.theme: Style.theme
    title: qsTr("Update your files for the Binding Flow Editor")
    // Nothing else is used while it is open: a profile opened or edited meanwhile would be
    // replaced when the held start goes on, and a second file's window would lose its answer.
    modality: Qt.ApplicationModal

    // The Rust ConvertFiles (Gremlin.Backend); it lives as long as this window.
    readonly property ConvertFiles _files: ConvertFiles {}
    readonly property var _headings: JSON.parse(_files.filesJson)
    readonly property var _report: _files.reportJson.length ? JSON.parse(_files.reportJson) : null
    readonly property var _cleanup: _files.cleanupJson.length ? JSON.parse(_files.cleanupJson) : null
    readonly property bool _listing: _files.phase === "list"
    readonly property bool _converting: _files.phase === "converting"
    readonly property bool _reporting: _files.phase === "report" || _files.phase === "cleanup"

    property bool _told: false

    // The second question (16 S299), then the folder goes to the Recycle Bin.
    function askDelete() {
        const text = String(_files.deleteQuestion())
        if (text === "")
            throw new Error("not_ready: There are no old files to delete now.")
        const q = JSON.parse(text)
        Confirm.ask(_win, {
            title: q.title, text: q.text, action: q.action,
            onCancel: function() { _files.cancelDelete() },
            onAccept: function() {
                const line = String(_files.deleteOldFiles())
                if (line !== "")
                    throw new Error("not_ready: " + line)
            }
        })
    }

    // program.exit asks this (13 S61): while it converts the window can't close (16 S294), so the
    // quit answers busy with these words, even with discard: true, instead of ending the
    // program mid-run.
    function busyReason() { return _files.canClose ? "" : "The files are being converted." }

    // A refused close (it converts, 16 S294) or the one close: the program goes on.
    onClosing: function(close) {
        if (!_files.canClose) {
            close.accepted = false
            return
        }
        _tell()
        _actions = WindowActions.closeWindow(_actions)
    }

    function _tell() {
        if (_told)
            return
        _told = true
        _files.windowClosed()
        finished(_files.ran, _files.convertedAll)
    }

    Connections {
        target: _files
        function onChanged() {
            if (_files.closing)
                _win.close()
            if (_zipBox.text.trim() !== _files.zipPath)
                _zipBox.text = _files.zipPath
        }
    }

    // The window's declared actions (13 S119, S184).
    property string _actions: ""
    Component.onDestruction: {
        _tell()
        _actions = WindowActions.closeWindow(_actions)
    }
    Component.onCompleted: {
        _actions = Commands.openWindow(_win, "convert")
        _files.openFor(onlyFile)
        Commands.defineActions(_actions, [
            { id: "convert.chooseZip", text: qsTr("Choose…"),
              args: [ { name: "path", type: "string", required: false,
                        about: "The zip's place; with it no dialog opens." } ],
              enabled: () => _win._listing,
              reason: () => qsTr("The zip can be chosen before the files are converted."),
              run: (a) => {
                  if (a && a.path)
                      _files.chooseZip(a.path)
                  else
                      _picker.open()
              } },
            { id: "convert.saveZipAndConvert", text: qsTr("Save Zip and Convert"),
              enabled: () => _files.canConvert,
              reason: () => _files.zipProblem.length ? _files.zipProblem
                                                      : qsTr("There is nothing to convert."),
              run: () => {
                  const line = String(_files.saveZipAndConvert())
                  if (line !== "")
                      throw new Error("not_ready: " + line)
              } },
            { id: "convert.notNow", text: qsTr("Not Now"), shortcut: "Escape",
              enabled: () => _files.canClose,
              reason: () => qsTr("The files are being converted."),
              run: () => { _files.notNow() } },
            { id: "convert.showZipFile", text: qsTr("Show Zip File"),
              enabled: () => _win._reporting,
              reason: () => qsTr("The zip is saved when the files are converted."),
              run: () => { _files.showZipFile() } },
            { id: "convert.deleteOldFiles", text: qsTr("Delete Old Files…"),
              destructive: true, undoable: false,
              enabled: () => _files.phase === "cleanup",
              reason: () => qsTr("There are no old files to delete now."),
              run: () => { _win.askDelete() } },
            { id: "convert.keepThem", text: qsTr("Keep Them"),
              enabled: () => _files.phase === "cleanup",
              reason: () => qsTr("There are no old files to keep now."),
              run: () => { _files.keepThem() } }
        ])
    }

    FilePicker {
        id: _picker
        kind: "export"
        mode: "save"
        title: qsTr("Save the original files as a zip")
        nameFilters: [qsTr("Zip files (*.zip)")]
        defaultSuffix: "zip"
        onPicked: (selected) => _files.chooseZip(localPath(selected))
    }

    ScrollView {
        id: _scroll
        anchors.fill: parent
        anchors.margins: Style.dp(16)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: _column
            width: _scroll.availableWidth
            spacing: Style.dp(10)

            // Before converting only: once it has run, "nothing changes until you choose Save Zip
            // and Convert" is no longer true, and the report heads the window (picture 13).
            Label {
                objectName: "convertIntro"
                visible: _win._listing
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                textFormat: Text.PlainText
                text: _files.introText
            }

            // The files, under their headings (16 S277).
            Repeater {
                model: _win._listing || _win._converting ? _win._headings : []
                ColumnLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Style.dp(2)
                    Label {
                        objectName: "convertHeading"
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        font.bold: true
                        textFormat: Text.PlainText
                        text: modelData.heading
                    }
                    Repeater {
                        model: modelData.files
                        RowLayout {
                            required property var modelData
                            Layout.fillWidth: true
                            Layout.leftMargin: Style.dp(12)
                            Label {
                                Layout.fillWidth: true
                                elide: Text.ElideMiddle
                                textFormat: Text.PlainText
                                text: modelData.shown
                            }
                            Label {
                                Layout.maximumWidth: Style.dp(120)
                                wrapMode: Text.WordWrap
                                color: Style.fgMuted
                                textFormat: Text.PlainText
                                text: modelData.size
                            }
                        }
                    }
                }
            }

            // Step 1: the zip (16 S283-S285).
            ColumnLayout {
                visible: _win._listing
                Layout.fillWidth: true
                spacing: Style.dp(6)
                Label {
                    Layout.fillWidth: true
                    Layout.topMargin: Style.dp(8)
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    text: _files.zipPrompt
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(8)
                    TextField {
                        id: _zipBox
                        objectName: "convertZipPath"
                        Layout.fillWidth: true
                        selectByMouse: true
                        text: _files.zipPath
                        onTextEdited: _files.chooseZip(text)
                    }
                    Button {
                        objectName: "convertChoose"
                        actionId: "convert.chooseZip"
                        text: qsTr("Choose…")
                        onClicked: Commands.runOwn(_win._actions, "convert.chooseZip")
                    }
                }
                Label {
                    objectName: "convertZipProblem"
                    visible: _files.zipProblem.length > 0
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    color: Style.dangerText
                    text: _files.zipProblem
                }
            }

            // What Save Zip and Convert does after the zip (picture 12 legend 3; 16 S292, S302,
            // S303). The words are the picture's: no statement gives them.
            ColumnLayout {
                visible: _win._listing
                Layout.fillWidth: true
                spacing: Style.dp(2)
                Label {
                    objectName: "convertCheckStep"
                    Layout.fillWidth: true
                    Layout.topMargin: Style.dp(8)
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    font.bold: true
                    text: _files.checkStepText
                }
                Label {
                    objectName: "convertHistoryNote"
                    Layout.fillWidth: true
                    Layout.leftMargin: Style.dp(30)
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(13)
                    text: _files.historyNote
                }
                // Empty in the window of the one file a person opened (16 S303): the model says.
                Label {
                    objectName: "convertElsewhereNote"
                    visible: text !== ""
                    Layout.fillWidth: true
                    Layout.leftMargin: Style.dp(30)
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(13)
                    text: _files.elsewhereNote
                }
            }

            // Step 2: the progress (16 S294).
            RowLayout {
                visible: _win._converting
                Layout.fillWidth: true
                spacing: Style.dp(10)
                BusyIndicator { running: _win._converting }
                Label {
                    objectName: "convertProgress"
                    Layout.fillWidth: true
                    elide: Text.ElideMiddle
                    textFormat: Text.PlainText
                    text: _files.progressText
                }
            }

            // Step 3: the report (16 S295-S297).
            ColumnLayout {
                visible: _win._reporting && _win._report !== null
                Layout.fillWidth: true
                spacing: Style.dp(6)
                Label {
                    objectName: "convertSummary"
                    Layout.fillWidth: true
                    font.bold: true
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    color: _win._report && _win._report.ok ? Style.okText : Style.warn
                    text: _win._report ? _win._report.summary : ""
                }
                Label {
                    objectName: "convertZipLine"
                    Layout.fillWidth: true
                    wrapMode: Text.WrapAnywhere
                    textFormat: Text.PlainText
                    text: _win._report ? _win._report.zip_text : ""
                }
                Button {
                    objectName: "convertShowZip"
                    actionId: "convert.showZipFile"
                    text: qsTr("Show Zip File")
                    onClicked: Commands.runOwn(_win._actions, "convert.showZipFile")
                }
                Repeater {
                    model: _win._report ? _win._report.rows : []
                    ColumnLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: Style.dp(1)
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Style.dp(8)
                            Label {
                                font.family: Style.symbolFont
                                color: modelData.ok ? Style.okText : Style.dangerText
                                text: modelData.ok ? "\u2713" : "\u2717"
                            }
                            Label {
                                Layout.fillWidth: true
                                elide: Text.ElideMiddle
                                textFormat: Text.PlainText
                                text: modelData.shown
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            Layout.leftMargin: Style.dp(24)
                            wrapMode: Text.WordWrap
                            textFormat: Text.PlainText
                            color: modelData.ok ? Style.fgMuted : Style.dangerText
                            text: modelData.text
                        }
                        Repeater {
                            model: modelData.notes
                            Label {
                                required property var modelData
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(24)
                                wrapMode: Text.WordWrap
                                textFormat: Text.PlainText
                                color: Style.warn
                                text: modelData
                            }
                        }
                    }
                }
            }

            // Step 4: Delete Old Files or Keep Them (16 S298-S301).
            ColumnLayout {
                visible: _files.phase === "cleanup" && _win._cleanup !== null
                Layout.fillWidth: true
                spacing: Style.dp(6)
                Label {
                    objectName: "convertCleanupQuestion"
                    Layout.fillWidth: true
                    Layout.topMargin: Style.dp(10)
                    font.bold: true
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    text: _win._cleanup ? _win._cleanup.question : ""
                }
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    color: Style.fgMuted
                    text: _win._cleanup ? _win._cleanup.note : ""
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: _folder.implicitHeight + Style.dp(16)
                    color: Style.bgCard
                    border.color: Style.line
                    ColumnLayout {
                        id: _folder
                        anchors.fill: parent
                        anchors.margins: Style.dp(8)
                        Label {
                            font.bold: true
                            textFormat: Text.PlainText
                            text: _win._cleanup ? _win._cleanup.folder : ""
                        }
                        Label {
                            color: Style.fgMuted
                            textFormat: Text.PlainText
                            text: _win._cleanup ? _win._cleanup.detail : ""
                        }
                    }
                }
                Label {
                    visible: _win._cleanup !== null && _win._cleanup.failed_note.length > 0
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    text: _win._cleanup ? _win._cleanup.failed_note : ""
                }
                Label {
                    objectName: "convertDeleteError"
                    visible: _win._cleanup !== null && _win._cleanup.error.length > 0
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    color: Style.dangerText
                    text: _win._cleanup ? _win._cleanup.error : ""
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    Item { Layout.fillWidth: true }
                    DangerButton {
                        objectName: "convertDeleteOldFiles"
                        actionId: "convert.deleteOldFiles"
                        text: qsTr("Delete Old Files…")
                        onClicked: Commands.runOwn(_win._actions, "convert.deleteOldFiles")
                    }
                    Button {
                        objectName: "convertKeepThem"
                        actionId: "convert.keepThem"
                        text: qsTr("Keep Them")
                        highlighted: true
                        onClicked: Commands.runOwn(_win._actions, "convert.keepThem")
                    }
                }
            }

            // Step 1's buttons (16 S284, S294).
            RowLayout {
                visible: _win._listing || _win._converting
                Layout.fillWidth: true
                Layout.topMargin: Style.dp(8)
                spacing: Style.dp(10)
                Item { Layout.fillWidth: true }
                Button {
                    objectName: "convertNotNow"
                    actionId: "convert.notNow"
                    text: qsTr("Not Now")
                    enabled: _files.canClose
                    onClicked: Commands.runOwn(_win._actions, "convert.notNow")
                }
                Button {
                    objectName: "convertSave"
                    actionId: "convert.saveZipAndConvert"
                    text: qsTr("Save Zip and Convert")
                    highlighted: true
                    enabled: _files.canConvert
                    onClicked: Commands.runOwn(_win._actions, "convert.saveZipAndConvert")
                }
            }
        }
    }
}
