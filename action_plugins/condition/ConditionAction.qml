// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Profile
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import "../../qml/helpers.js" as Helpers

Item {
    id: _root

    property ConditionModel action
    readonly property int conditionLabelWidth: Style.dp(150)

    Component.onCompleted: ActionKinds.attach(_root, "condition", [
        ActionKinds.press("editor.condition.add.condition", "Add Condition",
            function(n, a) {
                var ops = n.action.conditionOperators
                var v = null
                for (var i = 0; i < ops.length; i++) {
                    if (a.kind === undefined || String(ops[i].text).toLowerCase() === String(a.kind).toLowerCase()
                            || ops[i].value === a.kind) {
                        v = ops[i].value
                        if (a.kind !== undefined)
                            break
                    }
                    if (a.kind === undefined)
                        break
                }
                if (v === null)
                    throw new Error("No condition kind '" + a.kind + "'.")
                n.action.addCondition(v)
            },
            { args: [{ name: "kind", type: "choice", required: false,
                       about: "The kind of condition; the one shown in the list when left out.",
                       choices: function(n) { return n.action.conditionOperators.map(function(o) { return o.text }) } }] }),
        ActionKinds.press("editor.condition.remove.condition", "Remove",
            function(n, a) { n.action.removeCondition(a.row - 1) },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The condition's number, counting from 1." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "condition")

    implicitHeight: _content.height

    // Turns the list of entries into an unordered HTML element.
    function toUnorderedList(entries) {
        return entries.join("<br>")
    }

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // +-------------------------------------------------------------------
        // | Logical condition setup
        // +-------------------------------------------------------------------
        RowLayout {
            id: _logicalOperator

            Layout.fillWidth: true

            Label {
                text: "When "
            }
            ComboBox {
                objectName: "conditionLogicalOperator"
                id: _logicalOperatorSelector
                implicitContentWidthPolicy: ComboBox.WidestText
                model: _root.action.logicalOperators

                textRole: "text"
                valueRole: "value"

                Component.onCompleted: () => {
                    currentIndex = indexOfValue(_root.action.logicalOperator)
                }

                onActivated: () => {
                    _root.action.logicalOperator = currentValue
                }
            }
            Label {
                Layout.fillWidth: true
                text: "of the following conditions are met"
                wrapMode: Text.WordWrap
            }
        }

        // Add Condition on its own line so the row fits a narrow pane.
        RowLayout {
            Layout.fillWidth: true

            LayoutHorizontalSpacer {}

            Button {
                text: "Add Condition"
                actionId: "editor.condition.add.condition"

                onClicked: () => {
                    ActionKinds.run(_root, actionId, {kind: _condition.currentText})
                }
            }

            ComboBox {
                objectName: "conditionNewKind"
                id: _condition

                implicitContentWidthPolicy: ComboBox.WidestText
                textRole: "text"
                valueRole: "value"

                model: _root.action.conditionOperators
            }
        }

        Repeater {
            model: _root.action.conditions

            delegate: _conditionDelegate
        }

        // +-------------------------------------------------------------------
        // | True actions
        // +-------------------------------------------------------------------
        // The label wraps beside Add Action; in a narrow pane the picker
        // moves onto the line below.
        ActionSelector {
            objectName: "conditionTrueActions"
            id: _trueHeader

            Layout.fillWidth: true
            labelMinimumWidth: Style.dp(100)
            label: "When the condition is <b>TRUE</b> then"
            actionNode: _root.action
            callback: (x) => { _root.action.appendAction(x, "true"); }
        }

        HorizontalDivider {
            id: _trueDivider

            Layout.fillWidth: true

            dividerColor: Style.lowColor
            lineWidth: Style.dp(2)
            spacing: Style.dp(2)
        }

        Repeater {
            model: _root.action.getActions("true")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "true"

                Layout.fillWidth: true
            }
        }

        // +-------------------------------------------------------------------
        // | False actions
        // +-------------------------------------------------------------------
        // The label wraps beside Add Action; in a narrow pane the picker
        // moves onto the line below.
        ActionSelector {
            objectName: "conditionFalseActions"
            id: _falseHeader

            Layout.fillWidth: true
            labelMinimumWidth: Style.dp(100)
            label: "When the condition is <b>FALSE</b> then"
            actionNode: _root.action
            callback: (x) => { _root.action.appendAction(x, "false"); }
        }

        HorizontalDivider {
            id: _falseDivider

            Layout.fillWidth: true

            dividerColor: Style.lowColor
            lineWidth: Style.dp(2)
            spacing: Style.dp(2)
        }

        Repeater {
            model: _root.action.getActions("false")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "false"

                Layout.fillWidth: true
            }
        }
    }

    DelegateChooser {
        id: _conditionDelegate

        role: "conditionType"

        DelegateChoice {
            roleValue: "current_input"

            ConditionComponent {
                typeIcon: bsi.icons.icon_current_input
                conditionName: "Current Input"

                conditionItem: RowLayout {
                    Comparator {
                        namePrefix: "condition" + index + "Comparator"
                        comparator: modelData.comparator
                    }

                    LayoutHorizontalSpacer {}
                }
            }
        }

        DelegateChoice {
            roleValue: "joystick"

            ConditionComponent {
                typeIconSource: "qrc:/icons/physical_joystick"
                conditionName: "Joystick"

                conditionItem: RowLayout {
                    InputListener {
                        text: Helpers.safeText(toUnorderedList(modelData.states))

                        callback: (inputs) => {
                            modelData.updateFromUserInput(inputs)
                        }
                        multipleInputs: true
                        eventTypes: ["axis", "button", "hat"]
                    }

                    // OSC's inputs by address, as in the Assign Hardware
                    // list (09 S159); kept by permanent id.
                    ComboBox {
                        id: _oscPicker
                        objectName: "conditionOscPicker"
                        visible: modelData.oscInputs.length > 0
                        model: modelData.oscInputs
                        textRole: "text"
                        valueRole: "uid"
                        currentIndex: -1
                        displayText: "OSC input…"
                        implicitContentWidthPolicy: ComboBox.WidestText
                        onActivated: (index) => {
                            modelData.setOscInput(currentValue)
                        }
                    }

                    Comparator {
                        namePrefix: "condition" + index + "Comparator"
                        comparator: modelData.comparator
                        canSwitch: modelData.canSwitch
                    }

                    LayoutHorizontalSpacer {}

                }
            }
        }

        DelegateChoice {
            roleValue: "keyboard"

            ConditionComponent {
                typeIcon: bsi.icons.icon_keyboard
                conditionName: "Keyboard"

                conditionItem: RowLayout {
                    InputListener {
                        text: Helpers.safeText(
                            modelData.key, toUnorderedList(modelData.states)
                        )

                        callback: (inputs) => {
                            modelData.updateFromUserInput(inputs)
                        }
                        multipleInputs: true
                        eventTypes: ["key"]
                    }

                    Comparator {
                        namePrefix: "condition" + index + "Comparator"
                        comparator: modelData.comparator
                        canSwitch: modelData.canSwitch
                    }

                    LayoutHorizontalSpacer {}
                }
            }
        }

        DelegateChoice {
            roleValue: "logical_device"

            ConditionComponent {
                typeIcon: bsi.icons.icon_logical_device
                conditionName: "Logical Device"

                conditionItem: RowLayout {
                    LogicalDeviceSelector {
                        objectName: "condition" + index + "LogicalDevice"
                        // The ordering is important, swapping it will result in the
                        // wrong item being displayed.
                        validTypes: ["axis", "button", "hat"]
                        logicalInputIdentifier: modelData.logicalInputIdentifier
                        useCompact: true

                        onLogicalInputSelected: (identifier) => {
                            modelData.logicalInputIdentifier = identifier
                        }
                    }

                    Label { text: "<b>True</b> when" }

                    Comparator {
                        namePrefix: "condition" + index + "Comparator"
                        comparator: modelData.comparator
                    }

                    LayoutHorizontalSpacer {}
                }
            }
        }

        DelegateChoice {
            roleValue: "vjoy"

            ConditionComponent {
                typeIcon: bsi.icons.icon_joystick
                conditionName: "vJoy"

                conditionItem: RowLayout {
                    VJoySelector {
                        objectName: "condition" + index + "Vjoy"
                        validTypes: ["axis", "button", "hat"]
                        useCompact: true

                        onSelectionChanged: (vjoyId, inputType, inputId) => {
                            modelData.vjoyDeviceId = vjoyId
                            modelData.vjoyInputType = inputType
                            modelData.vjoyInputId = inputId
                        }

                        Component.onCompleted: () => {
                            initialize(
                                modelData.vjoyDeviceId,
                                modelData.vjoyInputType,
                                modelData.vjoyInputId
                            )
                        }
                    }

                    Label { text: "<b>True</b> when" }

                    Comparator {
                        namePrefix: "condition" + index + "Comparator"
                        comparator: modelData.comparator
                    }

                    LayoutHorizontalSpacer {}
                }
            }
        }
    }

    // Drop action for insertion into empty/first slot of the true actions
    ActionDragDropArea {
        target: _trueDivider
        dropCallback: (drop) => {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "true");
        }
    }

    // Drop action for insertion into empty/first slot of the false actions
    ActionDragDropArea {
        target: _falseDivider
        dropCallback: (drop) => {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "false");
        }
    }

    component DeleteConditionButton : IconButton {
        text: bsi.icons.remove
        font.pixelSize: Style.dp(16)
        actionId: "editor.condition.remove.condition"

        onClicked: () => ActionKinds.run(_root, actionId, {row: index + 1})
    }

    component ConditionComponent : RowLayout {
        property alias conditionItem: _actionLoader.sourceComponent
        property string typeIcon: ""
        property string typeIconSource: ""
        property string conditionName: ""

        Item {
            implicitWidth: _iconRow.implicitWidth
            implicitHeight: _iconRow.implicitHeight

            Row {
                id: _iconRow

                Label {
                    visible: typeIcon !== ""
                    text: typeIcon
                    font.family: Style.iconFont
                    font.pixelSize: Style.dp(16)
                }
                Image {
                    width: Style.dp(16)
                    height: Style.dp(16)

                    visible: typeIconSource !== ""
                    source: typeIconSource
                    fillMode: Image.PreserveAspectFit
                }
            }

            HoverHandler {
                id: _iconHover
            }

            ToolTip {
                visible: _iconHover.hovered && conditionName !== ""
                text: conditionName
            }
        }

        // Contains the specific condition component.
        Loader {
            id: _actionLoader

            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(10)
        }

        LayoutHorizontalSpacer {}

        Label {
            visible: modelData.isValid != true

            font.family: Style.iconFont
            font.pixelSize: Style.dp(24)

            text: bsi.icons.error
            color: Style.error
        }

        DeleteConditionButton {}
    }
}
