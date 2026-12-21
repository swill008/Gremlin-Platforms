// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The snapshot list (15, gripe list 2 item 9): copies of Elite's keybinds files kept from before
// they changed outside Gremlin, newest first, each with a Restore button. Restore only asks; the
// window plans and writes it (with a backup and Undo). Delete asks the program's usual question
// first (Esc closes it and keeps the snapshot), then the plugin removes that one snapshot.
//
//   SnapshotList { items: [{name, when, files}]; onRestore: (name) => ... }
//
// items  the plugin's `snapshots` answer: `when` is the ISO time in UTC (shown here in local
//        time) and `files` is the list of files in the snapshot (shown as a count).
// requestDelete(name)  asks, then deletes; the Delete button and the `snapshot.delete` action
//        both call it. After a delete the list shows the plugin's new list until `items` changes.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    id: _root
    objectName: "eliteSnapshots"

    property var items: []
    property int maxShown: 10
    signal restore(string name)
    signal deleted()   // after the plugin answered a delete

    // The list the plugin sent back after a delete; null while `items` is the newer one.
    property var _after: null
    onItemsChanged: _after = null
    readonly property var _shown: (_after !== null ? _after : (items || [])).slice(0, maxShown)

    function _count(f) {
        return (f && f.length !== undefined) ? f.length : (Number(f) || 0)
    }

    function _local(iso) {
        var d = new Date(iso)
        return isNaN(d.getTime()) ? String(iso) : Qt.formatDateTime(d, "d MMM yyyy, HH:mm")
    }

    function requestDelete(name) {
        var shown = ""
        for (var i = 0; i < _shown.length; i++)
            if (_shown[i].name === name) shown = _local(_shown[i].when)
        Commands.ask(_root, {
            title: qsTr("Delete this snapshot?"),
            text: shown.length
                ? qsTr("The snapshot from %1 is removed. Elite's own files are not touched.").arg(shown)
                : qsTr("The snapshot is removed. Elite's own files are not touched."),
            undoable: false,
            action: qsTr("Delete"),
            onAccept: function () { _root._delete(name) }
        })
    }

    property var _deleteId: -1
    property var lastDeleteId: -1   // never reset: lets the window tell this reply from its own
    function _delete(name) {
        _deleteId = plugin.call("delete_snapshot", JSON.stringify({ snapshot: name }))
        lastDeleteId = _deleteId
    }

    Connections {
        target: plugin
        function onAnswered(requestId, replyJson) {
            if (requestId !== _root._deleteId) return
            _root._deleteId = -1
            var r = null
            try { r = JSON.parse(replyJson) } catch (e) { r = null }
            if (r && r.ok && r.result) _root._after = r.result.items || []
            _root.deleted()
        }
    }

    spacing: Style.dp(4)

    EmptyState {
        visible: _root._shown.length === 0
        Layout.fillWidth: true
        text: qsTr("No snapshots yet.")
    }

    ScrollView {
        id: _snapScroll
        visible: _root._shown.length > 0
        Layout.fillWidth: true
        Layout.preferredHeight: Math.min(Style.dp(240), _col.implicitHeight)
        contentWidth: availableWidth
        clip: true
        ListWheel { target: _snapScroll.contentItem }  // S44
        ColumnLayout {
            id: _col
            width: _snapScroll.availableWidth
            spacing: Style.dp(4)
            Repeater {
                model: _root._shown
                delegate: Rectangle {
                    id: _row
                    required property var modelData
                    required property int index
                    objectName: "eliteSnapshotRow_" + index
                    Layout.fillWidth: true
                    implicitHeight: Style.dp(38)
                    color: Style.bgCard
                    border.color: Style.line
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Style.dp(10)
                        anchors.rightMargin: Style.dp(10)
                        spacing: Style.dp(10)
                        Label {
                            Layout.fillWidth: true
                            objectName: "eliteSnapshotWhen_" + _row.index
                            text: _root._local(_row.modelData.when)
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Style.fgStrong
                        }
                        Label {
                            objectName: "eliteSnapshotFiles_" + _row.index
                            text: _root._count(_row.modelData.files) === 1 ? qsTr("1 file")
                                : qsTr("%1 files").arg(_root._count(_row.modelData.files))
                            color: Style.fgMuted
                        }
                        Button {
                            objectName: "eliteSnapshotRestore_" + _row.index
                            actionId: "plugin.eliteDangerous.snapshot.restore"
                            text: qsTr("Restore")
                            onClicked: _root.restore(_row.modelData.name)
                        }
                        Button {
                            objectName: "eliteSnapshotDelete_" + _row.index
                            actionId: "plugin.eliteDangerous.snapshot.delete"
                            text: qsTr("Delete")
                            onClicked: _root.requestDelete(_row.modelData.name)
                        }
                    }
                }
            }
        }
    }
}
