// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import QtQuick.Controls.Universal as U

import Gremlin.Profile
import Gremlin.Backend
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style


Item {
    id: _root

    property ReferenceModel action

    property LabelValueSelectionModel referencesModel : action.actions

    Component.onCompleted: ActionKinds.attach(_root, "reference", [
        ActionKinds.press("editor.reference.share.action", "Share this action",
            function(n, a) { n.action.referenceAction(n.referencesModel.currentValue) }),
        ActionKinds.press("editor.reference.duplicate.action", "Duplicate this action",
            function(n, a) { n.action.duplicateAction(n.referencesModel.currentValue) }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "reference")

    implicitHeight: _content.height

    RowLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        LabelValueComboBox {
            objectName: "referenceSelection"
            id: _selection

            Layout.fillWidth: true

            model: referencesModel
        }

        IconButton {
            text: bsi.icons.share
            font.pixelSize: Style.dp(20)

            actionId: "editor.reference.share.action"
            onClicked: ActionKinds.run(_root, actionId)

            PointerTip { text: "Share this action" }
        }

        IconButton {
            text: bsi.icons.duplicate
            font.pixelSize: Style.dp(20)

            actionId: "editor.reference.duplicate.action"
            onClicked: ActionKinds.run(_root, actionId)

            PointerTip { text: "Duplicate this action" }
        }
    }
}
