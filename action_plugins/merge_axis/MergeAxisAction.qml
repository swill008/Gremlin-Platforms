// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Profile
import Gremlin.UI
import Gremlin.Backend
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style

Item {
    id: _root

    property MergeAxisModel action

    property LabelValueSelectionModel operationModel: action.operationList

    // First axis and Second axis are set by pressing the axis on a stick (the listener
    // below) or, from the control API, by naming it (16 S130, 05 S120).
    Component.onCompleted: ActionKinds.attach(_root, "mergeAxis", [
        ActionKinds.press("editor.mergeAxis.set.axis.first", "First axis",
            function(n, a) { n.action.setFirstAxisFromInput(_root.axisInput(a)) },
            { args: _root.axisArgs }),
        ActionKinds.press("editor.mergeAxis.set.axis.second", "Second axis",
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

    Connections {
        target: action

        function onModelChanged() {
            operationModel.currentValue = _root.action.operation
        }
    }

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // +-------------------------------------------------------------------
        // | The operation and the two axes: labels in the first column.
        // | Too narrow for a label and a list side by side (the form at its
        // | default width, a large UI scale), each list goes under its label.
        // +-------------------------------------------------------------------
        GridLayout {
            id: _grid

            // The list keeps at least 250 (LabelValueComboBox).
            readonly property bool wide: _content.width >= Math.max(
                _operationLabel.implicitWidth, _firstLabel.implicitWidth,
                _secondLabel.implicitWidth) + Style.dp(250) + columnSpacing

            Layout.fillWidth: true
            columns: 2
            columnSpacing: Style.dp(8)

            Label {
                id: _operationLabel
                text: "Merge operation"
                Layout.row: 0
                Layout.column: 0
                Layout.columnSpan: _grid.wide ? 1 : 2
            }
            LabelValueComboBox {
                objectName: "mergeAxisOperation"
                id: _operation_selection

                Layout.row: _grid.wide ? 0 : 1
                Layout.column: _grid.wide ? 1 : 0
                Layout.columnSpan: _grid.wide ? 1 : 2
                Layout.fillWidth: true
                Layout.minimumWidth: Style.dp(250)

                model: _root.operationModel

                Component.onCompleted: () => {
                    _root.operationModel.currentValue = _root.action.operation
                }

                onSelectionChanged: () => {
                    _root.action.operation = _root.operationModel.currentValue
                }
            }

            // +---------------------------------------------------------------
            // | Axis assignments: one line each, the name shortened to fit
            // +---------------------------------------------------------------
            Label {
                id: _firstLabel
                text: "First axis"
                font.family: Style.uiFont
                font.weight: 600
                Layout.row: _grid.wide ? 1 : 2
                Layout.column: 0
                Layout.columnSpan: _grid.wide ? 1 : 2
            }
            InputListener {
                objectName: "mergeAxisFirstAxis"
                actionKey: "mergeAxisFirstListener"
                Layout.row: _grid.wide ? 1 : 3
                Layout.column: _grid.wide ? 1 : 0
                Layout.columnSpan: _grid.wide ? 1 : 2
                Layout.fillWidth: true

                text: _root.action.firstAxis.label
                multipleInputs: false
                eventTypes: ["axis"]
                callback: (inputs) => { if (inputs.length > 0) _root.action.setFirstAxisFromInput(inputs) }
            }

            Label {
                id: _secondLabel
                text: "Second axis"
                font.family: Style.uiFont
                font.weight: 600
                Layout.row: _grid.wide ? 2 : 4
                Layout.column: 0
                Layout.columnSpan: _grid.wide ? 1 : 2
            }
            InputListener {
                objectName: "mergeAxisSecondAxis"
                actionKey: "mergeAxisSecondListener"
                Layout.row: _grid.wide ? 2 : 5
                Layout.column: _grid.wide ? 1 : 0
                Layout.columnSpan: _grid.wide ? 1 : 2
                Layout.fillWidth: true

                text: _root.action.secondAxis.label
                multipleInputs: false
                eventTypes: ["axis"]
                callback: (inputs) => { if (inputs.length > 0) _root.action.setSecondAxisFromInput(inputs) }
            }
        }

        FormPointsNote {
            line: "This box has one connection point, for the merged axis: connect it on the chart."
        }
    }
}
