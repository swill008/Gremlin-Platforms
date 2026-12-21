// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import Qt.labs.qmlmodels

import Gremlin.Base
import Gremlin.Profile
import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI
import "action_kinds.js" as ActionKinds


// A script's variables (04 S85), one row each in the Options look: the
// name, its description under it and its control on the right; a red bar
// marks a value that isn't valid. Sits in a card (ScriptManager.qml); the
// page around it scrolls.
ColumnLayout {
    id: _root

    property alias model: _repeater.model

    // Options' search: only the variables it matches show (all of them when
    // it matches groupText, the script's own row). searchFound counts them.
    property string filterText: ""
    property string groupText: ""
    readonly property int searchFound: {
        _repeater.revision
        var n = 0
        for (var i = 0; i < _repeater.count; i++) {
            var row = _repeater.itemAt(i)
            if (row && row.found)
                n++
        }
        return n
    }
    readonly property int _firstFound: {
        _repeater.revision
        for (var i = 0; i < _repeater.count; i++) {
            var row = _repeater.itemAt(i)
            if (row && row.found)
                return i
        }
        return -1
    }

    readonly property SearchRule _rule: SearchRule {}
    function matches(text) {
        return _rule.finds(filterText, String(text))
    }

    Component.onCompleted: ActionKinds.attach(_root, "variable", [
        ActionKinds.press("scripts.variable.toggle", "On or off",
            function(n, a) { n.setVariable(a.row, a.value) },
            { args: [{ name: "row", type: "string", required: true,
                       about: "The variable's shown name." },
                     { name: "value", type: "bool", required: false,
                       about: "On or off; leave it out to flip the variable." }] }),
    ], "scripts")
    Component.onDestruction: ActionKinds.detach(_root, "variable")

    spacing: 0

    // The objectName of a variable's value box: its script and its name (letters, digits, _).
    function varKey(varName) {
        return ("scriptVar_" + groupText + "_" + varName).replace(/[^A-Za-z0-9_]+/g, "")
    }

    // What the API calls this list of variables: the script it belongs to.
    readonly property string nodeName: groupText

    // Sets an on/off variable by its shown name (the row's own switch does the same).
    function setVariable(name, value) {
        var vars = _repeater.model
        var want = String(name).toLowerCase()
        for (var i = 0; vars && i < vars.length; i++) {
            var v = vars[i]
            if (String(v.name).toLowerCase() !== want)
                continue
            if (v.variableType !== "bool")
                throw new Error("'" + v.name + "' is not an on or off variable.")
            v.value = value === undefined ? !v.value : !!value
            return
        }
        throw new Error("No variable called '" + name + "'.")
    }

    Repeater {
        id: _repeater

        // Goes up as rows come or go.
        property int revision: 0
        onItemAdded: revision++
        onItemRemoved: revision++

        model: []
        delegate: _variableRenderer
    }

    DelegateChooser {
        id: _variableRenderer
        role: "variableType"

        DelegateChoice {
            roleValue: "bool"

            VariableRow {
                Switch {
                    Layout.alignment: Qt.AlignRight

                    checked: modelData.value
                    text: checked ? "On" : "Off"
                    actionId: "scripts.variable.toggle"

                    onToggled: () => ActionKinds.run(_root, actionId, {row: modelData.name, value: checked})
                }
            }
        }

        DelegateChoice {
            roleValue: "float"

            VariableRow {
                FloatSpinBox {
                    objectName: _root.varKey(modelData.name)
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    minValue: modelData.minValue
                    maxValue: modelData.maxValue
                    value: modelData.value

                    onValueModified: (newValue) => {
                        modelData.value = newValue
                    }
                }
            }
        }

        DelegateChoice {
            roleValue: "int"

            VariableRow {
                JGSpinBox {
                    objectName: _root.varKey(modelData.name)
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    from: modelData.minValue
                    to: modelData.maxValue
                    value: modelData.value

                    onValueModified: function () {
                        modelData.value = value
                    }
                }
            }
        }

        DelegateChoice {
            roleValue: "keyboard"

            VariableRow {
                InputListener {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    text: modelData.label
                    callback: (inputs) => { modelData.updateKeyboard(inputs) }
                    multipleInputs: false
                    eventTypes: ["key"]
                }
            }
        }

        DelegateChoice {
            roleValue: "logical-device"

            VariableRow {
                LogicalDeviceSelector {
                    objectName: _root.varKey(modelData.name)
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    validTypes: modelData.validTypes
                    logicalInputIdentifier: modelData.logicalInputIdentifier

                    onLogicalInputSelected: (identifier) => {
                        modelData.logicalInputIdentifier = identifier
                    }
                }
            }
        }

        DelegateChoice {
            roleValue: "osc-input"

            VariableRow {
                TooltipComboBox {
                    objectName: _root.varKey(modelData.name)
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    model: modelData.options
                    currentIndex: modelData.currentIndex
                    displayText: currentIndex < 0 ? qsTr("Choose an OSC input")
                                                  : currentText

                    onActivated: (index) => { modelData.select(index) }
                }
            }
        }

        DelegateChoice {
            roleValue: "mode"

            VariableRow {
                id: _modeRow

                // Belongs to the delegate root, never the view.
                readonly property ModeListModel _modes:
                    ModelFactory.create("ModeListModel", _modeRow, {})

                TooltipComboBox {
                    id: _mode
                    objectName: _root.varKey(modelData.name)

                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    model: _modeRow._modes
                    textRole: "name"
                    valueRole: "name"

                    onActivated: () => { modelData.value = currentText }

                    Component.onCompleted: () => {
                        currentIndex = find(modelData.value)
                    }
                }
            }
        }

        DelegateChoice {
            roleValue: "selection"

            VariableRow {
                TooltipComboBox {
                    id: _selection
                    objectName: _root.varKey(modelData.name)

                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    model: modelData.options

                    onActivated: () => { modelData.value = currentText }

                    Component.onCompleted: () => {
                        currentIndex = find(modelData.value)
                    }

                    ToolTip {
                        text: parent.currentText
                        visible: _hoverHandler.hovered
                        x: _hoverHandler.point.position.x - width / 2
                        y: _hoverHandler.point.position.y - height - Style.dp(8)
                    }

                    HoverHandler {
                        id: _hoverHandler
                        acceptedDevices: PointerDevice.Mouse |
                            PointerDevice.TouchPad
                    }
                }
            }
        }

        DelegateChoice {
            roleValue: "string"

            VariableRow {
                JGTextField {
                    objectName: _root.varKey(modelData.name)
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    text: modelData.value

                    onTextEdited: () => { modelData.value = text }
                }
            }
        }

        DelegateChoice {
            roleValue: "physical-input"

            VariableRow {
                InputListener {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignRight

                    text: modelData.label
                    callback: (inputs) => { modelData.updateJoystick(inputs) }
                    multipleInputs: false
                    eventTypes: modelData.validTypes
                }
            }
        }

        DelegateChoice {
            roleValue: "vjoy"

            VariableRow {
                VJoySelector {
                    objectName: _root.varKey(modelData.name)
                    Layout.fillWidth: true
                    // Never squeezed (to-do 98): the name gives way instead.
                    Layout.minimumWidth: implicitWidth
                    Layout.alignment: Qt.AlignRight

                    validTypes: modelData.validTypes

                    onSelectionChanged: (vjoyId, inputType, inputId) => {
                        modelData.vjoyId = vjoyId
                        modelData.inputType = inputType
                        modelData.inputId = inputId
                    }

                    Component.onCompleted: () => {
                        initialize(
                            modelData.vjoyId,
                            modelData.inputType,
                            modelData.inputId
                        )
                    }
                }
            }
        }

    }

    // One variable: modelData's name ("(required)" when it must be set) and
    // description, the control (the row's children) on the right. The name
    // gives way so the control keeps its width (to-do 98).
    component VariableRow : Item {
        id: _row

        default property alias control: _control.data
        readonly property bool found: _root.matches(_root.groupText + " "
            + modelData.name + " " + (modelData.description || ""))

        visible: found
        Layout.fillWidth: true
        // What it needs: its control whole and the least of its name.
        implicitWidth: Style.dp(124) + Math.max(Style.dp(300), _control.implicitWidth)
        implicitHeight: _layout.implicitHeight + Style.dp(20)

        Rectangle {
            visible: index > _root._firstFound
            width: parent.width
            height: Style.dp(1)
            color: Style.line
        }

        // Not valid yet: a red bar on the left edge.
        Rectangle {
            objectName: "scriptVariableInvalid"
            visible: !modelData.isValid
            x: Style.dp(1)
            y: Style.dp(8)
            width: Style.dp(4)
            height: parent.height - Style.dp(16)
            radius: Style.dp(2)
            color: Style.error
        }

        GridLayout {
            id: _layout

            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: Style.dp(14)
            anchors.rightMargin: Style.dp(14)
            columns: 2
            columnSpacing: Style.dp(16)

            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: Style.dp(80)
                spacing: Style.dp(2)

                Label {
                    objectName: "scriptVariableName"
                    Layout.fillWidth: true
                    text: modelData.name + (modelData.isOptional ? "" : " (required)")
                    color: Style.fgStrong
                    font.pixelSize: Style.dp(14)
                    wrapMode: Text.WordWrap
                }
                Label {
                    Layout.fillWidth: true
                    visible: text.length > 0
                    text: modelData.description || ""
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(12)
                    wrapMode: Text.WordWrap
                }
            }

            ColumnLayout {
                id: _control

                Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
                Layout.preferredWidth: Style.dp(300)
                // A control that needs more (the vJoy picker's minimum) gets it.
                Layout.maximumWidth: Style.dp(360)
            }
        }
    }
}
