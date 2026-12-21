// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// 3 Precision mode: one switch on the step's line;
// while on, the precision button with Bind Button, then
// Hold / Toggle.
ColumnLayout {
    required property var win
    readonly property var _model: win._model
    id: _precisionStep
    objectName: "sensitivityPrecisionRow"
    Layout.fillWidth: true
    Layout.topMargin: Style.dp(6)
    spacing: Style.dp(12)

    RowLayout {
        Layout.fillWidth: true
        spacing: 0
        SensitivityStepBadge {
            badge: win._badge
            number: "3"
            Layout.rightMargin: win._indent - win._badge
        }
        SensitivityStepTitle {
            Layout.preferredWidth: win._choicesX - win._indent
            text: "Precision mode"
        }
        Switch {
            actionId: "sensitivity.precision.set"
            id: _precisionSwitch
            objectName: "sensitivityPrecisionSwitch"
            enabled: win._editable
            text: checked ? "On" : "Off"
            checked: _model.precisionOn
            onToggled: win.act("precision.set", {on: checked})
            ToolTip.visible: hovered
            ToolTip.text: "This is optional. It adds a second curve that's used while the precision button is on."
        }
        Item { Layout.fillWidth: true }
    }

    ColumnLayout {
        id: _precisionSection
        objectName: "sensitivityPrecisionSection"
        visible: _model.precisionOn
        Layout.leftMargin: win._choicesX
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        spacing: Style.dp(12)

        RowLayout {
            enabled: win._editable
            spacing: Style.dp(12)
            Label {
                objectName: "sensitivityPrecisionLabel"
                text: "Precision button"
            }
            Rectangle {
                implicitWidth: Style.dp(220)
                implicitHeight: _pressButton.implicitHeight
                color: "transparent"
                border.color: Style.lineStrong
                border.width: Style.dp(1)
                Label {
                    objectName: "sensitivityButtonText"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: Style.dp(8)
                    elide: Text.ElideRight
                    text: _model.buttonText.length ? _model.buttonText : "None"
                    color: _model.buttonText.length ? Style.fg : Style.fgMuted
                }
            }
            Button {
                actionId: "sensitivity.button.bind"
                id: _pressButton
                objectName: "sensitivityPressButton"
                text: "Bind Button"
                // Lit while the missing button keeps Save off.
                highlighted: win._needsButton
                onClicked: win.act("button.bind")
            }
            // Why Save is grey, where it is fixed
            // (D-SENS-CLEANUP 2a).
            Label {
                objectName: "sensitivityNeededToSave"
                visible: win._needsButton
                Layout.leftMargin: Style.dp(6)
                text: "Needed to save"
                color: Style.warn
            }
        }
        RowLayout {
            enabled: win._editable
            spacing: Style.dp(32)
            SensitivityChoice {
                id: _holdRadio
                objectName: "sensitivityWorksHeld"
                tip: "Hold gives precision while you hold the button down. Toggle turns it on with one press and off with the next."
                text: "Hold"
                checked: _model.works === "held"
                actionId: "sensitivity.works.set"
                onClicked: win.act("works.set", { works: "held" })
            }
            SensitivityChoice {
                objectName: "sensitivityWorksSwitched"
                tip: _holdRadio.tip
                text: "Toggle"
                checked: _model.works === "switched"
                actionId: "sensitivity.works.set"
                onClicked: win.act("works.set", { works: "switched" })
            }
        }
    }
}
