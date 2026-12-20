// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Profile
import Gremlin.Style
import "action_kinds.js" as ActionKinds

Item {
    id: _root

    property VirtualButtonModel virtualButton

    Component.onCompleted: ActionKinds.attach(_root, "hatDirection", [
        ActionKinds.toggle("editor.hatDirection.set.north", "north", "hatNorth", "virtualButton"),
        ActionKinds.toggle("editor.hatDirection.set.northEast", "northEast", "hatNorthEast", "virtualButton"),
        ActionKinds.toggle("editor.hatDirection.set.east", "east", "hatEast", "virtualButton"),
        ActionKinds.toggle("editor.hatDirection.set.southEast", "southEast", "hatSouthEast", "virtualButton"),
        ActionKinds.toggle("editor.hatDirection.set.south", "south", "hatSouth", "virtualButton"),
        ActionKinds.toggle("editor.hatDirection.set.southWest", "southWest", "hatSouthWest", "virtualButton"),
        ActionKinds.toggle("editor.hatDirection.set.west", "west", "hatWest", "virtualButton"),
        ActionKinds.toggle("editor.hatDirection.set.northWest", "northWest", "hatNorthWest", "virtualButton"),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "hatDirection")

    implicitHeight: _checkboxes.height
    implicitWidth: _checkboxes.width

    RowLayout {
        id: _checkboxes

        spacing: Style.dp(10)

        IconCheckBox {
            text: bsi.icons.hat_n
            actionId: "editor.hatDirection.set.north"

            checked: virtualButton.hatNorth
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }

        IconCheckBox {
            text: bsi.icons.hat_ne
            actionId: "editor.hatDirection.set.northEast"

            checked: virtualButton.hatNorthEast
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }

        IconCheckBox {
            text: bsi.icons.hat_e
            actionId: "editor.hatDirection.set.east"

            checked: virtualButton.hatEast
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }

        IconCheckBox {
            text: bsi.icons.hat_se
            actionId: "editor.hatDirection.set.southEast"

            checked: virtualButton.hatSouthEast
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }

        IconCheckBox {
            text: bsi.icons.hat_s
            actionId: "editor.hatDirection.set.south"

            checked: virtualButton.hatSouth
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }

        IconCheckBox {
            text: bsi.icons.hat_sw
            actionId: "editor.hatDirection.set.southWest"

            checked: virtualButton.hatSouthWest
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }

        IconCheckBox {
            text: bsi.icons.hat_w
            actionId: "editor.hatDirection.set.west"

            checked: virtualButton.hatWest
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }

        IconCheckBox {
            text: bsi.icons.hat_nw
            actionId: "editor.hatDirection.set.northWest"

            checked: virtualButton.hatNorthWest
            onToggled: ActionKinds.run(_root, actionId, {value: checked})
        }
    }
}
