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


Item {
    id: _root

    property PauseResumeModel action

    Component.onCompleted: ActionKinds.attach(_root, "pauseResume", [
        ActionKinds.choice("editor.pauseResume.set.operation.pause", "Pause", "operation", "Pause"),
        ActionKinds.choice("editor.pauseResume.set.operation.resume", "Resume", "operation", "Resume"),
        ActionKinds.choice("editor.pauseResume.set.operation.toggle", "Toggle", "operation", "Toggle"),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "pauseResume")

    implicitHeight: _content.height

    RowLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        RadioButton {
            autoExclusive: false
            checkable: false
            text: "Pause"
            actionId: "editor.pauseResume.set.operation.pause"

            checked: _root.action.operation === "Pause"
            onClicked: ActionKinds.run(_root, actionId)
        }
        RadioButton {
            autoExclusive: false
            checkable: false
            text: "Resume"
            actionId: "editor.pauseResume.set.operation.resume"

            checked: _root.action.operation === "Resume"
            onClicked: ActionKinds.run(_root, actionId)
        }
        RadioButton {
            autoExclusive: false
            checkable: false
            text: "Toggle"
            actionId: "editor.pauseResume.set.operation.toggle"

            checked: _root.action.operation === "Toggle"
            onClicked: ActionKinds.run(_root, actionId)
        }
    }
}
