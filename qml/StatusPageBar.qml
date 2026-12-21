// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// Home's page bar (Compact view, Show disconnected, Layout), shown by Main under the
// toolbar (D-01-MODE-BAR). Its owner is StatusPage, which passes itself as `page`.
RowLayout {
    required property var page
    Layout.fillWidth: true
    spacing: Style.dp(8)
    CheckBox {
        objectName: "homeCompactView"
        actionId: "home.compactView.set"
        text: "Compact view"
        checked: !!(page.model && page.model.compactView)
        onToggled: page.runAction("home.compactView.set", {on: checked})
    }
    // The cards of devices seen before that are not plugged in (03 S96):
    // on by default, kept across restarts (the model reads and writes
    // the setting).
    CheckBox {
        objectName: "homeShowDisconnected"
        actionId: "home.showDisconnected.set"
        text: "Show disconnected"
        checked: !!(page.model && page.model.showDisconnected)
        onToggled: page.runAction("home.showDisconnected.set", {on: checked})
    }
    Label {
        objectName: "homeLayoutLabel"
        text: "Layout"
        color: Style.fgMuted
        font.pixelSize: Style.dp(11)
    }
    ComboBox {
        id: _split
        objectName: "homeLayoutCombo"
        // The same names as View → Home layout.
        model: ["Single list", "Side by side", "Stacked"]
        implicitWidth: Style.dp(140)
        currentIndex: {
            var mode = page.model ? page.model.splitMode : "none"
            if (mode === "vertical") return 1
            if (mode === "horizontal") return 2
            return 0
        }
        onActivated: {
            if (!page.model)
                return
            page.model.setSplitMode(["none", "vertical", "horizontal"][currentIndex])
        }
    }
    // The rest of the bar stays empty.
    Item { Layout.fillWidth: true }
}
