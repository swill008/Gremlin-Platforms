// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style

// Save Diagnostics' file tree (01 S251; pictures claude/plans/2026-12-23-tour-pictures/
// save-diagnostics-tree.png and save-diagnostics-suggested.png): "Files in the zip (N selected)"
// with Suggested / All / None at its right, the headings Name, Type, Date and Size (a click
// sorts; the files sort inside their part), each part a row with a check, a dash or nothing and
// its files under it. The rows and their order come from the Rust model (`treeJson`); every
// click goes through the window's declared actions (13 S119), so the control API does the same.
ColumnLayout {
    id: _root

    // The window: its `_actions`, `_tree` (the parsed treeJson) and `_diag`.
    required property var win
    readonly property var tree: win._tree
    readonly property bool locked: win._diag.counting

    spacing: Style.dp(6)

    // The widths of the Type, Date and Size columns (the name takes the rest), and where a
    // name starts, as the pictures (at the window's 600 px width).
    readonly property int _typeWidth: Style.dp(80)
    readonly property int _dateWidth: Style.dp(106)
    readonly property int _sizeWidth: Style.dp(64)
    readonly property int _nameAt: Style.dp(46)

    function _run(id, args) { Commands.runOwn(win._actions, id, args || {}) }

    // The rows shown: every part, and the files of the open ones.
    function _rows(tree) {
        var out = []
        for (const p of (tree.parts || [])) {
            out.push({ part: p, file: null })
            if (p.open)
                for (const f of p.files)
                    out.push({ part: p, file: f })
        }
        return out
    }
    // The rows, and how many: the row delegates are made per count, so a click that only
    // changes a selection or the sort keeps them (each reads its row again) and only a fold
    // makes them anew.
    readonly property var _list: _rows(tree)
    readonly property int _count: _list.length

    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(6)
        Label {
            objectName: "diagFilesTitle"
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: _root.tree.heading || ""
        }
        Button {
            objectName: "diagSuggested"
            actionId: "diagnostics.suggested"
            text: qsTr("Suggested")
            enabled: !_root.locked && !!_root.tree.listed
            onClicked: _root._run("diagnostics.suggested")
            // The blue edge while the selection is Suggested's (01 S251).
            Rectangle {
                anchors.fill: parent
                color: "transparent"
                visible: !!_root.tree.onSuggested
                border.width: Style.dp(2)
                border.color: Style.info
            }
        }
        Button {
            objectName: "diagAll"
            actionId: "diagnostics.all"
            text: qsTr("All")
            enabled: !_root.locked && !!_root.tree.listed
            onClicked: _root._run("diagnostics.all")
        }
        Button {
            objectName: "diagNone"
            actionId: "diagnostics.none"
            text: qsTr("None")
            enabled: !_root.locked && !!_root.tree.listed
            onClicked: _root._run("diagnostics.none")
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: _table.implicitHeight + 2
        color: Style.bgCard
        border.color: Style.line
        radius: Style.dp(3)

        ColumnLayout {
            id: _table
            objectName: "diagFiles"
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 1
            spacing: 0

            // The headings: a click sorts by that column, again turns the order round.
            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: Style.dp(26)
                spacing: 0
                Repeater {
                    model: ["Name", "Type", "Date", "Size"]
                    delegate: ItemDelegate {
                        required property string modelData
                        required property int index
                        objectName: "diagSort_" + modelData
                        actionId: "diagnostics.sort"
                        Layout.fillWidth: index === 0
                        Layout.leftMargin: index === 0 ? _root._nameAt : 0
                        Layout.preferredWidth: index === 1 ? _root._typeWidth
                                             : index === 2 ? _root._dateWidth
                                             : index === 3 ? _root._sizeWidth : -1
                        Layout.fillHeight: true
                        leftPadding: Style.dp(4)
                        rightPadding: index === 3 ? Style.dp(16) : Style.dp(4)
                        readonly property bool sorted: _root.tree.sort === modelData
                        contentItem: Label {
                            horizontalAlignment: index === 3 ? Text.AlignRight : Text.AlignLeft
                            verticalAlignment: Text.AlignVCenter
                            color: parent.sorted ? Style.fg : Style.fgMuted
                            textFormat: Text.PlainText
                            text: modelData + (parent.sorted ? (_root.tree.descending ? " ▼" : " ▲") : "")
                        }
                        onClicked: _root._run("diagnostics.sort", { column: modelData })
                    }
                }
            }

            Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Style.line }

            Repeater {
                model: _root._count
                delegate: Loader {
                    required property int index
                    Layout.fillWidth: true
                    property var row: _root._list[index] || { part: {}, file: null }
                    sourceComponent: row.file ? _fileRow : _partRow
                }
            }
        }
    }

    // A part: the fold arrow, its checkbox (a check, a dash or nothing), its name and size.
    Component {
        id: _partRow
        Rectangle {
            readonly property var part: parent ? parent.row.part : ({})
            objectName: "diagPart_" + part.id
            implicitHeight: Style.dp(28)
            color: "transparent"
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: Style.line
            }
            RowLayout {
                anchors.fill: parent
                anchors.rightMargin: Style.dp(16)
                spacing: 0
                ToolButton {
                    objectName: "diagOpen_" + part.id
                    actionId: "diagnostics.expand"
                    Layout.preferredWidth: Style.dp(20)
                    flat: true
                    text: part.open ? "▼" : "▶"
                    font.pixelSize: Style.fontSize - Style.dp(4)
                    onClicked: _root._run("diagnostics.expand", { row: part.id, open: !part.open })
                }
                CheckBox {
                    objectName: "diagPartBox_" + part.id
                    actionId: "diagnostics.part"
                    Layout.fillWidth: true
                    text: part.label
                    tristate: true
                    enabled: !part.fixed && !_root.locked && !!_root.tree.listed
                    function _mark() {
                        return part.mark === "all" ? Qt.Checked
                             : part.mark === "some" ? Qt.PartiallyChecked : Qt.Unchecked
                    }
                    checkState: _mark()
                    // A tristate box asks here for its next state; the action does the selecting.
                    nextCheckState: function() {
                        var on = part.mark !== "all"
                        _root._run("diagnostics.part", { row: part.id, checked: on })
                        return on ? Qt.Checked : Qt.Unchecked
                    }
                    // The row is kept across clicks: its box follows the model again.
                    onClicked: checkState = Qt.binding(function() { return _mark() })
                }
                Label {
                    color: Style.fgMuted
                    horizontalAlignment: Text.AlignRight
                    textFormat: Text.PlainText
                    text: part.size || ""
                }
            }
        }
    }

    // A file: its checkbox and name, then Type, Date and Size. Older copies are greyed.
    Component {
        id: _fileRow
        Item {
            readonly property var part: parent ? parent.row.part : ({})
            readonly property var file: parent ? parent.row.file : ({})
            objectName: "diagFile_" + part.id + "/" + file.name
            implicitHeight: Style.dp(22)
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: _root._nameAt
                spacing: 0
                CheckBox {
                    actionId: "diagnostics.file"
                    Layout.fillWidth: true
                    // The name after the part's folder (the pictures); `name` stays the key.
                    text: file.shown || file.name || ""
                    checked: !!file.selected
                    enabled: !part.fixed && !_root.locked
                    onToggled: {
                        _root._run("diagnostics.file", { part: part.id, name: file.name, checked: checked })
                        // The row is kept across clicks: its box follows the model again.
                        checked = Qt.binding(function() { return !!file.selected })
                    }
                    ToolTip.visible: hovered && !!file.older
                    ToolTip.text: qsTr("An older copy: Suggested leaves it out unless the last run didn't end cleanly.")
                }
                Repeater {
                    model: [ { text: file.type, width: _root._typeWidth },
                             { text: file.date, width: _root._dateWidth },
                             { text: file.size, width: _root._sizeWidth } ]
                    delegate: Label {
                        required property var modelData
                        required property int index
                        Layout.preferredWidth: modelData.width
                        rightPadding: index === 2 ? Style.dp(16) : Style.dp(4)
                        horizontalAlignment: index === 2 ? Text.AlignRight : Text.AlignLeft
                        elide: Text.ElideRight
                        color: file.selected ? Style.fgSoft : Style.fgMuted
                        textFormat: Text.PlainText
                        text: modelData.text || ""
                    }
                }
            }
        }
    }
}
