// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Compare tab's bar (15 S25): Compare with (the other keybinds) and Only Differences.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.
// withBox is the Compare with drop-down (CompareView reads the picked keybinds' name from it).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

RowLayout {
    property var win: null
    property alias withBox: _withBox
    visible: win._compareTab
    Layout.fillWidth: true
    spacing: Style.dp(10)
    Label { text: qsTr("Compare with"); color: Style.fgMuted }
    ComboBox {
        id: _withBox
        objectName: "eliteCompareWith"
        Layout.fillWidth: true
        model: (win._kb.items || []).filter(function (it) { return it.id !== win._kbId })
        textRole: "name"
        displayText: currentIndex < 0 ? qsTr("Pick keybinds") : currentText
        Binding on currentIndex {
            value: _kbCode._compareIndex()
            restoreMode: Binding.RestoreNone
        }
        onActivated: function (i) {
            win._compareWith = model[i].id
            _kbCode._loadCompare()
        }
    }
    CheckBox {
        objectName: "eliteOnlyDifferences"
        actionId: "plugin.eliteDangerous.compare.onlyDifferences"
        text: qsTr("Only Differences")
        checked: win._compareOnlyDiff
        onToggled: win.act("compare.onlyDifferences", { value: checked })
    }
}
