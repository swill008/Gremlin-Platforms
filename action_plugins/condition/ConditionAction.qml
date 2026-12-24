// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Compact as Compact
import Gremlin.Profile
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import "../../qml/helpers.js" as Helpers

Item {
    id: _root

    property ConditionModel action

    // The mode the Binding Flow Editor's dialog is on: a new "current mode is" test
    // starts on it (05 S195, 16 S45). Set by the dialog; empty when it gives none.
    property string shownMode: ""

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
                n.action.addCondition(v, n.shownMode)
            },
            { args: [{ name: "kind", type: "choice", required: false,
                       about: "The kind of condition; the one shown in the list when left out.",
                       choices: function(n) { return n.action.conditionOperators.map(function(o) { return o.text }) } }] }),
        ActionKinds.press("editor.condition.remove.condition", "Remove",
            function(n, a) { n.action.removeCondition(a.row - 1) },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The condition's number, counting from 1." }] }),
        ActionKinds.press("editor.condition.set.mode", "Mode",
            function(n, a) {
                var test = n.action.conditions[a.row - 1]
                if (!test || test.conditionType !== "current_mode")
                    throw new Error("not_found: Condition " + a.row + " is not a current mode test.")
                if (test.allModes.indexOf(a.mode) < 0)
                    throw new Error("bad_args: There is no mode called '" + a.mode + "'.")
                var on = a.on === undefined ? test.modes.indexOf(a.mode) < 0 : !!a.on
                test.setMode(a.mode, on)
            },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The mode test's condition number, counting from 1." },
                     { name: "mode", type: "string", required: true,
                       about: "The mode's name." },
                     { name: "on", type: "bool", required: false,
                       about: "In the test or not; leave it out to flip it." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_root)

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

        FormPointsNote {
            line: "True and False are this box's two connection points: connect them on the chart."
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
                    // An untyped box (nothing reaches it) offers the test kinds to
                    // pick from; a typed box has one kind, so there is nothing to pick.
                    Compact.ComboBox {
                        objectName: "condition" + index + "ComparatorKind"
                        visible: modelData.comparatorKinds.length > 1
                        model: modelData.comparatorKinds
                        currentIndex: modelData.comparator
                            ? modelData.comparatorKinds.indexOf(modelData.comparator.typeName) : -1
                        onActivated: (i) => {
                            modelData.setComparatorKind(modelData.comparatorKinds[i])
                        }
                    }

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
            roleValue: "current_mode"

            ConditionComponent {
                conditionName: "Current Mode"

                conditionItem: Flow {
                    id: _modeTest

                    // The test's model and its condition number, taken here because the
                    // check boxes' own delegate has its own modelData and index.
                    property var test: modelData
                    property int row: index

                    spacing: Style.dp(10)

                    Label {
                        text: "current mode is"
                    }

                    Repeater {
                        model: _modeTest.test.allModes

                        delegate: CheckBox {
                            objectName: "condition" + _modeTest.row + "Mode" + index
                            width: Math.min(implicitWidth, Style.dp(220))
                            text: modelData
                            actionId: "editor.condition.set.mode"
                            checked: _modeTest.test.modes.indexOf(modelData) >= 0

                            onToggled: () => ActionKinds.run(_root, actionId,
                                { row: _modeTest.row + 1, mode: modelData, on: checked })
                        }
                    }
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

    component DeleteConditionButton : IconButton {
        text: bsi.icons.remove
        font.pixelSize: Style.dp(16)
        actionId: "editor.condition.remove.condition"

        onClicked: () => ActionKinds.run(_root, actionId, {row: index + 1})
    }

    component ConditionComponent : RowLayout {
        Layout.fillWidth: true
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
