// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// 2 Curve: [Basic][Advanced] and, with Precision on,
// Editing [Normal][Precision] on its line.
RowLayout {
    required property var win
    readonly property var _model: win._model
    id: _curveHead
    objectName: "sensitivityCurveStep"
    Layout.fillWidth: true
    spacing: 0
    SensitivityStepBadge {
        badge: win._badge
        number: "2"
        Layout.rightMargin: win._indent - win._badge
    }
    SensitivityStepTitle {
        Layout.preferredWidth: win._choicesX - win._indent
        text: "Curve"
    }
    // Basic ↔ Advanced at once, for the curve being
    // edited (_setKind).
    Row {
        objectName: "sensitivityCurveKind"
        enabled: win._editable
        SensitivitySegmentButton {
            actionId: "sensitivity.kind.set"
            objectName: "sensitivityKindBasic"
            tip: "Curvature and Output range, or a Start from pick."
            text: "Basic"
            checked: win._basicNow
            onClicked: win.act("kind.set", {kind: "basic"})
        }
        SensitivitySegmentButton {
            actionId: "sensitivity.kind.set"
            objectName: "sensitivityKindAdvanced"
            tip: "Your own points, curve type and deadzone."
            text: "Advanced"
            checked: !win._basicNow
            onClicked: win.act("kind.set", {kind: "advanced"})
        }
    }
    // Which curve the Curve step changes (usable
    // while the profile runs: it only picks what is
    // shown). Or click a curve on the chart.
    RowLayout {
        id: _editingChoice
        objectName: "sensitivityCurveChoice"
        visible: _model.precisionOn
        Layout.leftMargin: Style.dp(56)
        spacing: Style.dp(12)
        readonly property string tip:
            "Choose which curve the Curve step changes, or click a curve on the chart."
        Label {
            text: "Editing"
            color: Style.fgMuted
        }
        Row {
            SensitivitySegmentButton {
                actionId: "sensitivity.editing.set"
                objectName: "sensitivityEditNormal"
                tip: _editingChoice.tip
                text: "Normal"
                tint: Style.accent
                checked: win._which === "normal"
                onClicked: win.act("editing.set", {which: "normal"})
            }
            SensitivitySegmentButton {
                actionId: "sensitivity.editing.set"
                objectName: "sensitivityEditPrecision"
                tip: _editingChoice.tip
                text: "Precision"
                tint: win._precisionColor
                checked: win._which === "precision"
                onClicked: win.act("editing.set", {which: "precision"})
            }
        }
    }
    Item { Layout.fillWidth: true }
}
