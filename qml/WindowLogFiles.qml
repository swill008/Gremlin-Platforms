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
import "row_lookup.js" as RowLookup
import "window_actions.js" as WindowActions

// Debug › Log Files… (01 S250, picture 7-log-files-window-after.png): the program's log files,
// its Input Tester logs and the crash dumps in six groups. Suggested (the older copies, the
// selection it opens with), All and None set the checkboxes; Clear N Logs and the red Clear
// All Logs move files to the Recycle Bin after the shared question; a log in use can't be
// selected but Empty clears it in place; Show opens File Explorer on a file. The rules and
// texts are the Rust LogFiles (native/crates/ui log_files_window.rs); this file lays them out.
ApplicationWindow {
    id: _win

    EscapeCloses { host: _win }
    font.pixelSize: Style.fontSize
    width: Style.fitWidth(Style.dp(724), Screen)
    height: Style.fitHeight(Style.dp(724), Screen)
    minimumWidth: Style.fitWidth(Style.dp(560), Screen)
    minimumHeight: Style.fitHeight(Style.dp(420), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: qsTr("Log Files")

    // The Rust LogFiles (Gremlin.Backend); it lives as long as this window.
    readonly property LogFiles _files: LogFiles {}
    // The list as shown (group rows, then the files of an open group) and every file.
    readonly property var _list: JSON.parse(_files.listJson)
    readonly property var _all: JSON.parse(_files.filesJson)
    readonly property var _groups: _list.filter(r => r.type === "group")

    // A file by its key or shown name (13 S124, the shared lookup).
    function _row(nameOrKey) {
        return RowLookup.find(_win._all, nameOrKey, r => r.key, r => r.name)
    }

    function _rowArg() {
        return { name: "row", type: "string", required: true,
                 about: "The file's name as the list shows it, or its key (group/name).",
                 choices: () => _win._all.map(r => r.name) }
    }

    function _groupArg() {
        return { name: "row", type: "choice", required: true,
                 about: "The group's name as the list shows it.",
                 choices: () => _win._groups.map(g => g.name) }
    }

    // The shared question (01 S140), then Clear N Logs or Clear All Logs.
    function askClear(all) {
        const q = JSON.parse(_files.clearQuestion(all))
        Confirm.ask(_win, {
            title: q.title, text: q.text, note: q.note, action: q.action,
            onAccept: function() { all ? _files.clearAll() : _files.clearSelected() }
        })
    }

    // The shared question, then Empty (the log stays and the program keeps writing to it).
    function askEmpty(key) {
        const text = String(_files.emptyQuestion(key))
        if (text === "")
            throw new Error("bad_args: That file is not a log in use.")
        const q = JSON.parse(text)
        Confirm.ask(_win, {
            title: q.title, text: q.text, action: q.action,
            onAccept: function() { _files.emptyLog(key) }
        })
    }

    onClosing: _actions = WindowActions.closeWindow(_actions)

    // The window's declared actions (13 S119).
    property string _actions: ""
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)
    Component.onCompleted: {
        _actions = Commands.openWindow(_win, "logFiles")
        const checked = { name: "checked", type: "bool", required: true,
                          about: "True to select it for clearing." }
        Commands.defineActions(_actions, [
            { id: "logFiles.suggested", text: qsTr("Suggested"),
              checked: () => _files.isSuggested,
              run: () => { _files.selectSuggested() } },
            { id: "logFiles.all", text: qsTr("All"), run: () => { _files.selectAll() } },
            { id: "logFiles.none", text: qsTr("None"), run: () => { _files.selectNone() } },
            { id: "logFiles.select", text: qsTr("Select file"),
              args: [_rowArg(), checked],
              run: (a) => {
                  const row = _row(a.row)
                  if (!_files.setSelected(row.key, a.checked))
                      throw new Error("bad_args: " + row.name + " can't be selected: it is in use or kept.")
              } },
            { id: "logFiles.group.select", text: qsTr("Select group"),
              args: [_groupArg(), checked],
              run: (a) => {
                  if (!_files.setGroupSelected(a.row, a.checked))
                      throw new Error("bad_args: " + a.row + " can't be selected.")
              } },
            { id: "logFiles.group.fold", text: qsTr("Fold or unfold group"),
              args: [_groupArg()],
              run: (a) => { _files.toggleGroup(a.row) } },
            { id: "logFiles.sort", text: qsTr("Sort by"),
              args: [ { name: "column", type: "choice", required: true,
                        about: "The heading to sort by; the same one again turns the order round.",
                        choices: ["Name", "Type", "Date", "Size"] } ],
              run: (a) => { _files.sortBy(a.column) } },
            { id: "logFiles.show", text: qsTr("Show"), args: [_rowArg()],
              run: (a) => { _files.showFile(_row(a.row).key) } },
            { id: "logFiles.empty", text: qsTr("Empty"), args: [_rowArg()],
              destructive: true, undoable: false,
              run: (a) => { _win.askEmpty(_row(a.row).key) } },
            { id: "logFiles.clear", text: qsTr("Clear Logs"),
              destructive: true, undoable: false,
              enabled: () => _files.canClear,
              reason: () => qsTr("Select at least one file first."),
              run: () => { _win.askClear(false) } },
            { id: "logFiles.clearAll", text: qsTr("Clear All Logs"),
              destructive: true, undoable: false,
              enabled: () => _files.canClearAll,
              reason: () => qsTr("There is no log file that can be cleared."),
              run: () => { _win.askClear(true) } },
            { id: "logFiles.openFolder", text: qsTr("Open Logs Folder"),
              run: () => { _files.openFolder() } },
            { id: "logFiles.cancel", text: qsTr("Cancel"), shortcut: "Escape",
              run: () => { _win.close() } }
        ])
    }

    // The column widths: the list's rows and its headings line up on these.
    readonly property real _fold: Style.dp(22)
    readonly property real _box: Style.dp(28)
    readonly property real _type: Style.dp(84)
    readonly property real _date: Style.dp(122)
    readonly property real _size: Style.dp(72)
    readonly property real _action: Style.dp(96)

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(16)
        spacing: Style.dp(8)

        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            text: "The program's log files, its Input Tester logs and crash dumps. Select what to "
                + "clear: cleared files go to the Recycle Bin. A log the program is writing now "
                + "can't be deleted, but Empty clears it. Show opens a file."
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(8)
            spacing: Style.dp(8)
            Label {
                objectName: "logFilesHeading"
                Layout.fillWidth: true
                textFormat: Text.PlainText
                text: _files.headingText
            }
            Button {
                objectName: "logFilesSuggested"
                actionId: "logFiles.suggested"
                text: qsTr("Suggested")
                onClicked: Commands.runOwn(_win._actions, "logFiles.suggested")
                // The blue edge while the selection is the suggested one (01 S250).
                Rectangle {
                    objectName: "logFilesSuggestedEdge"
                    anchors.fill: parent
                    visible: _files.isSuggested
                    color: Style.clear
                    border.width: Style.dp(2)
                    border.color: Style.accent
                }
            }
            Button {
                actionId: "logFiles.all"
                text: qsTr("All")
                onClicked: Commands.runOwn(_win._actions, "logFiles.all")
            }
            Button {
                actionId: "logFiles.none"
                text: qsTr("None")
                onClicked: Commands.runOwn(_win._actions, "logFiles.none")
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: Style.bgCard
            border.color: Style.line
            radius: Style.dp(3)

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 1
                spacing: 0

                // The headings: a click sorts by that column (the arrow shows which way).
                RowLayout {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Style.dp(30)
                    spacing: 0
                    Item { Layout.preferredWidth: _win._fold + _win._box }
                    Repeater {
                        model: ["Name", "Type", "Date", "Size"]
                        delegate: Label {
                            required property string modelData
                            Layout.fillWidth: modelData === "Name"
                            Layout.preferredWidth: modelData === "Type" ? _win._type
                                : modelData === "Date" ? _win._date
                                : modelData === "Size" ? _win._size : -1
                            horizontalAlignment: modelData === "Size" ? Text.AlignRight : Text.AlignLeft
                            color: Style.fgMuted
                            textFormat: Text.PlainText
                            text: modelData + (_files.sortColumn === modelData
                                               ? (_files.sortDescending ? " \u25BE" : " \u25B4") : "")
                            MouseArea {
                                property string actionId: "logFiles.sort"
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Commands.runOwn(_win._actions, "logFiles.sort",
                                                           { column: parent.modelData })
                            }
                        }
                    }
                    Label {
                        Layout.preferredWidth: _win._action
                        Layout.leftMargin: Style.dp(14)
                        color: Style.fgMuted
                        text: qsTr("Action")
                    }
                }
                Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Style.line }

                ListView {
                    id: _view
                    objectName: "logFilesList"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    model: _win._list
                    ScrollBar.vertical: ScrollBar {}
                    delegate: Loader {
                        required property var modelData
                        width: _view.width
                        sourceComponent: modelData.type === "group" ? _groupRow : _fileRow
                        onLoaded: item.row = modelData
                    }
                }
            }
        }

        Label {
            objectName: "logFilesSummary"
            Layout.fillWidth: true
            textFormat: Text.PlainText
            color: Style.fgMuted
            text: _files.summaryText
        }

        Label {
            objectName: "logFilesMessage"
            visible: _files.message.length > 0
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: _files.messageFailed ? Style.dangerText : Style.fg
            text: _files.message
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(4)
            spacing: Style.dp(10)
            Button {
                objectName: "logFilesClear"
                actionId: "logFiles.clear"
                text: _files.clearText
                enabled: _files.canClear
                onClicked: Commands.runOwn(_win._actions, "logFiles.clear")
            }
            DangerButton {
                objectName: "logFilesClearAll"
                actionId: "logFiles.clearAll"
                text: _files.clearAllText
                enabled: _files.canClearAll
                onClicked: Commands.runOwn(_win._actions, "logFiles.clearAll")
            }
            Button {
                actionId: "logFiles.openFolder"
                text: qsTr("Open Logs Folder")
                onClicked: Commands.runOwn(_win._actions, "logFiles.openFolder")
            }
            Item { Layout.fillWidth: true }
            Button {
                actionId: "logFiles.cancel"
                text: qsTr("Cancel")
                onClicked: Commands.runOwn(_win._actions, "logFiles.cancel")
            }
        }
    }

    // A group: fold arrow, checkbox (a dash when only some are selected; a lock for the
    // program records; none for the logs in use), its name and the size of its files.
    Component {
        id: _groupRow
        RowLayout {
            property var row: ({})
            height: Style.dp(34)
            spacing: 0
            Label {
                Layout.preferredWidth: _win._fold
                horizontalAlignment: Text.AlignHCenter
                font.family: Style.symbolFont
                color: Style.fgMuted
                text: row.foldable ? (row.open ? "\u25BE" : "\u25B8") : ""
                MouseArea {
                    property string actionId: "logFiles.group.fold"
                    anchors.fill: parent
                    enabled: !!row.foldable
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Commands.runOwn(_win._actions, "logFiles.group.fold", { row: row.name })
                }
            }
            Item {
                Layout.preferredWidth: _win._box
                Layout.fillHeight: true
                CheckBox {
                    anchors.centerIn: parent
                    actionId: "logFiles.group.select"
                    visible: row.check === "all" || row.check === "some" || row.check === "none"
                    enabled: !!row.selectable
                    checkState: row.check === "all" ? Qt.Checked
                        : row.check === "some" ? Qt.PartiallyChecked : Qt.Unchecked
                    nextCheckState: function() { return row.check === "all" ? Qt.Unchecked : Qt.Checked }
                    onToggled: Commands.runOwn(_win._actions, "logFiles.group.select",
                                               { row: row.name, checked: row.check !== "all" })
                }
                Label {
                    anchors.centerIn: parent
                    visible: row.check === "locked"
                    font.family: Style.symbolFont
                    color: Style.fgMuted
                    text: "\uD83D\uDD12"
                }
            }
            Label {
                Layout.fillWidth: true
                elide: Text.ElideRight
                textFormat: Text.PlainText
                color: row.count > 0 ? Style.fg : Style.fgMuted
                text: row.name || ""
            }
            Label {
                Layout.preferredWidth: _win._size
                Layout.rightMargin: _win._action + Style.dp(14)
                horizontalAlignment: Text.AlignRight
                textFormat: Text.PlainText
                color: Style.fgMuted
                text: row.size || ""
            }
        }
    }

    // A file: checkbox (only for files that can be cleared), name, type, date, size, Show, and
    // Empty for a log in use. The tool tip says why a file can't be selected.
    Component {
        id: _fileRow
        RowLayout {
            property var row: ({})
            height: Style.dp(30)
            spacing: 0
            Item { Layout.preferredWidth: _win._fold + Style.dp(16) }
            Item {
                Layout.preferredWidth: _win._box
                Layout.fillHeight: true
                CheckBox {
                    anchors.centerIn: parent
                    actionId: "logFiles.select"
                    visible: !!row.selectable
                    checked: !!row.selected
                    onToggled: Commands.runOwn(_win._actions, "logFiles.select",
                                               { row: row.key, checked: checked })
                }
                Label {
                    anchors.centerIn: parent
                    visible: !!row.locked
                    font.family: Style.symbolFont
                    color: Style.fgMuted
                    text: "\uD83D\uDD12"
                }
            }
            Label {
                Layout.fillWidth: true
                elide: Text.ElideMiddle
                textFormat: Text.PlainText
                text: row.name || ""
                HoverHandler { id: _hover }
                ToolTip.visible: _hover.hovered && (row.tip || "").length > 0
                ToolTip.text: row.tip || ""
                ToolTip.delay: 500
            }
            Label {
                Layout.preferredWidth: _win._type
                textFormat: Text.PlainText
                color: Style.fgMuted
                text: row.kind || ""
            }
            Label {
                Layout.preferredWidth: _win._date
                textFormat: Text.PlainText
                color: Style.fgMuted
                text: row.date || ""
            }
            Label {
                Layout.preferredWidth: _win._size
                horizontalAlignment: Text.AlignRight
                textFormat: Text.PlainText
                color: Style.fgMuted
                text: row.size || ""
            }
            RowLayout {
                Layout.preferredWidth: _win._action
                Layout.leftMargin: Style.dp(14)
                spacing: Style.dp(14)
                Label {
                    text: qsTr("Show")
                    font.underline: true
                    color: Style.link
                    MouseArea {
                        property string actionId: "logFiles.show"
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Commands.runOwn(_win._actions, "logFiles.show", { row: row.key })
                    }
                }
                Label {
                    visible: !!row.inUse
                    text: qsTr("Empty")
                    font.underline: true
                    color: Style.link
                    HoverHandler { id: _emptyHover }
                    ToolTip.visible: _emptyHover.hovered
                    ToolTip.text: qsTr("Empties this log; the program keeps writing to it.")
                    ToolTip.delay: 500
                    MouseArea {
                        property string actionId: "logFiles.empty"
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Commands.runOwn(_win._actions, "logFiles.empty", { row: row.key })
                    }
                }
                Item { Layout.fillWidth: true }
            }
        }
    }
}
