// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The tab row of the Elite window's Commands (15 S15, S25, S30, S34, S53): General, Ship, SRV and On Foot
// with their counts, then Compare, Conflicts and Accepted. The window reads currentIndex.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

TabBar {
    id: _tabs
    property var win: null
    Layout.fillWidth: true
    onCurrentIndexChanged: {
        if (win._tabApplied && currentIndex >= 0 && currentIndex < 4)
            win.askQuiet("save_settings", { lastTab: win.areas[currentIndex].id },
                           "saved")
    }
    Repeater {
        model: win._tabModel
        delegate: TabButton {
            required property var modelData
            objectName: modelData.id === "compare" ? "eliteCompareTab"
                : modelData.id === "conflicts" ? "eliteConflictsTab"
                : modelData.id === "accepted" ? "eliteAcceptedTab"
                : "eliteTab_" + modelData.id
            actionId: "plugin.eliteDangerous.tab.select"
            // The picked tab has a blue underline (15 S15), as in the approved picture.
            background: Rectangle {
                objectName: "eliteTabUnderline"
                visible: parent && parent.checked
                color: "transparent"
                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: Style.dp(3)
                    color: Style.accent
                }
            }
            onClicked: win.act("tab.select", { row: modelData.name })
            text: modelData.id === "compare" ? qsTr("Compare")
                : modelData.id === "conflicts"
                    ? qsTr("Conflicts") + (win._conflictCount ? "  " + win._conflictCount : "")
                : modelData.id === "accepted"
                    ? qsTr("Accepted") + (win._acceptedCount ? "  " + win._acceptedCount : "")
                : modelData.name + _rowsCode._tabCount(modelData.id)
        }
    }
}
