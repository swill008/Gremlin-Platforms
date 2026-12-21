// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The snapshot list (15, gripe list 2 item 9): copies of Elite's keybinds files kept from before
// they changed outside Gremlin, newest first, each with a Restore button. Restore only asks; the
// window plans and writes it (with a backup and Undo).
//
//   SnapshotList { items: [{name, when, files}]; onRestore: (name) => ... }
//
// items  the plugin's `snapshots` answer; `files` is the number of files in the snapshot.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    id: _root
    objectName: "eliteSnapshots"

    property var items: []
    property int maxShown: 10
    signal restore(string name)

    readonly property var _shown: (items || []).slice(0, maxShown)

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
                            text: _row.modelData.when
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Style.fgStrong
                        }
                        Label {
                            text: _row.modelData.files === 1 ? qsTr("1 file")
                                : qsTr("%1 files").arg(_row.modelData.files)
                            color: Style.fgMuted
                        }
                        Button {
                            objectName: "eliteSnapshotRestore_" + _row.index
                            actionId: "plugin.eliteDangerous.snapshot.restore"
                            text: qsTr("Restore")
                            onClicked: _root.restore(_row.modelData.name)
                        }
                    }
                }
            }
        }
    }
}
