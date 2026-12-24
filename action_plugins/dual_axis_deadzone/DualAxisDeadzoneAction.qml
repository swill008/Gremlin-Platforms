// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Profile
import Gremlin.UI
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style

Item {
    id: _root

    property DualAxisDeadzoneModel action

    // First axis and Second axis are set by pressing the axis on a stick (the listener
    // below) or, from the control API, by naming it (16 S130, 05 S120).
    Component.onCompleted: ActionKinds.attach(_root, "dualAxisDeadzone", [
        ActionKinds.press("editor.dualAxisDeadzone.set.axis.first", "First axis",
            function(n, a) { n.action.setFirstAxisFromInput(_root.axisInput(a)) },
            { args: _root.axisArgs }),
        ActionKinds.press("editor.dualAxisDeadzone.set.axis.second", "Second axis",
            function(n, a) { n.action.setSecondAxisFromInput(_root.axisInput(a)) },
            { args: _root.axisArgs }),
    ])
    Component.onDestruction: ActionKinds.detach(_root)

    readonly property var axisArgs: [
        { name: "device", type: "string", required: true,
          about: "The device's id." },
        { name: "axis", type: "int", required: true,
          about: "The axis's id on that device." }
    ]

    // The listener's own shape (deviceGuid, eventType, identifier) for a named axis.
    function axisInput(args) {
        return [{ deviceGuid: args.device, eventType: "axis", identifier: args.axis }]
    }

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // Deadzone configuration: wraps onto a second line in a narrow pane
        // rather than running past its right edge.
        Flow {
            Layout.fillWidth: true

            spacing: Style.dp(5)

            Label {
                width: Style.dp(150)
                height: _innerValue.height
                verticalAlignment: Text.AlignVCenter

                text: "Deadzone limits"
            }

            RowLayout {
                Label {
                    text: "Inner"
                }

                FloatSpinBox {
                    objectName: "dualAxisDeadzoneInner"
                    id: _innerValue

                    minValue: 0.0
                    maxValue: 1.0
                    decimals: Style.decimalsPrecise
                    value: _root.action.innerDeadzone

                    onValueModified: (newValue) => {
                        _root.action.innerDeadzone = newValue
                    }
                }
            }

            RowLayout {
                Label {
                    Layout.leftMargin: Style.dp(15)

                    text: "Outer"
                }

                FloatSpinBox {
                    objectName: "dualAxisDeadzoneOuter"
                    id: _outerValue

                    minValue: 0.0
                    maxValue: 1.0
                    decimals: Style.decimalsPrecise
                    value: _root.action.outerDeadzone

                    onValueModified: (newValue) => {
                        _root.action.outerDeadzone = newValue

                    }
                }
            }
        }

        // +-------------------------------------------------------------------
        // | Axis assignments
        // +-------------------------------------------------------------------
        // Wraps the second axis onto its own line in a narrow pane.
        Flow {
            Layout.fillWidth: true

            spacing: Style.dp(50)

            // First axis selection
            RowLayout {
                Label {
                    text: "First axis: "
                    font.family: Style.uiFont
                    font.weight: 600
                }
                InputListener {
                    objectName: "dualAxisDeadzoneFirstAxis"
                    actionKey: "dualAxisDeadzoneFirstListener"

                    text: _root.action.axis1.label
                    multipleInputs: false
                    eventTypes: ["axis"]
                    callback: (inputs) => { if (inputs.length > 0) _root.action.setFirstAxisFromInput(inputs) }
                }
            }

            // Second axis selection
            RowLayout {
                Label {
                    text: "Second axis: "
                    font.family: Style.uiFont
                    font.weight: 600
                }
                InputListener {
                    objectName: "dualAxisDeadzoneSecondAxis"
                    actionKey: "dualAxisDeadzoneSecondListener"

                    text: _root.action.axis2.label
                    multipleInputs: false
                    eventTypes: ["axis"]
                    callback: (inputs) => { if (inputs.length > 0) _root.action.setSecondAxisFromInput(inputs) }
                }
            }
        }

        FormPointsNote {
            line: "First and Second are this box's two connection points: connect them on the chart."
        }
    }
}
