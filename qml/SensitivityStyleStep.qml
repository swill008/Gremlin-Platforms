// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// 1 Control style.
RowLayout {
    required property var win
    readonly property var _model: win._model
    id: _styleStep
    objectName: "sensitivityControlStyle"
    Layout.fillWidth: true
    enabled: win._editable
    spacing: 0

    SensitivityStepBadge {
        badge: win._badge
        number: "1"
        Layout.rightMargin: win._indent - win._badge
    }
    SensitivityStepTitle {
        Layout.preferredWidth: win._choicesX - win._indent
        text: "Control style"
    }
    RowLayout {
        spacing: Style.dp(40)
        SensitivityChoice {
            objectName: "sensitivityShapeCenter"
            text: "Center (sticks)"
            checked: _model.shape === "center"
            actionId: "sensitivity.shape.set"
            onClicked: win.act("shape.set", { shape: "center" })
        }
        SensitivityChoice {
            objectName: "sensitivityShapeOneEnd"
            text: "One end (throttles)"
            checked: _model.shape === "one-end"
            actionId: "sensitivity.shape.set"
            onClicked: win.act("shape.set", { shape: "one-end" })
        }
    }
    Item { Layout.fillWidth: true }
}
