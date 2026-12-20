// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import QtQuick.Controls.Universal as U
import Gremlin.Style
import "action_kinds.js" as ActionKinds


Item {
    id: _root

    implicitHeight: _layout.height
    implicitWidth: _layout.width

    property alias pressChecked: _press.checked
    property alias releaseChecked: _release.checked
    // The action's editor this belongs to: its switches run its declared actions.
    property var node: null

    RowLayout {
        id: _layout

        spacing: Style.dp(4)

        JGText {
            id: _description

            text: "Activation"
            font.pixelSize: Style.dp(13)
        }

        CompactSwitch {
            id: _press

            text: "Press"
            actionId: "editor.node.set.activateOnPress"
            onToggled: if (_root.node) ActionKinds.run(_root.node, actionId, {value: checked})
            font: _description.font
        }
        CompactSwitch {
            id: _release

            text: "Release"
            actionId: "editor.node.set.activateOnRelease"
            onToggled: if (_root.node) ActionKinds.run(_root.node, actionId, {value: checked})
            font: _description.font
        }
    }
}
