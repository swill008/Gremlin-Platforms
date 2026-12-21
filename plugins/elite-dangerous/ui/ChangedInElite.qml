// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Changed in Elite (15 S20): the mappings whose keys no longer match Elite's file, each with
// Update, and Update All.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    property var win: null
    Layout.fillWidth: true
    Layout.bottomMargin: Style.dp(24)
    spacing: Style.dp(12)
    SectionHeading {
        Layout.fillWidth: true
        text: qsTr("Changed in Elite")
        help: qsTr("These mappings no longer match the keys in Elite's file. Nothing changes until you press Update.")
    }
    Label {
        visible: !win._changed.length
        color: Style.fgMuted
        text: qsTr("Nothing has changed in Elite since you mapped your commands.")
    }
    Repeater {
        model: win._changed
        delegate: RowLayout {
            required property var modelData
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(48)
            spacing: Style.dp(12)
            Label {
                Layout.fillWidth: true
                Layout.preferredWidth: 4
                elide: Text.ElideRight
                font.bold: true
                color: Style.fgStrong
                text: modelData.name
            }
            Label {
                Layout.fillWidth: true
                Layout.preferredWidth: 5
                elide: Text.ElideRight
                color: Style.fgMuted
                text: qsTr("Was %1, now %2").arg(modelData.was).arg(modelData.now)
            }
            Button {
                objectName: "eliteUpdate_" + modelData.name
                actionId: "plugin.eliteDangerous.update"
                text: qsTr("Update")
                enabled: !plugin.profileRunning
                onClicked: win.act("update", { row: modelData.name })
            }
        }
    }
    Button {
        objectName: "eliteUpdateAll"
        actionId: "plugin.eliteDangerous.update.all"
        visible: win._changed.length > 1
        text: qsTr("Update All")
        enabled: !plugin.profileRunning
        onClicked: win.act("update.all")
    }
}
