// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Compact as Compact
import Gremlin.Profile
import Gremlin.UI
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style

Item {
    id: _root

    property DualAxisDeadzoneModel action
    property LabelValueSelectionModel deadzoneListModel: action.deadzoneActionList

    Component.onCompleted: ActionKinds.attach(_root, "dualAxisDeadzone", [
        ActionKinds.press("editor.dualAxisDeadzone.add.deadzone", "New",
            function(n, a) { n.action.newDeadzone() }),
        ActionKinds.press("editor.dualAxisDeadzone.rename.deadzone", "Rename",
            function(n, a) { n.openRename() }),
        ActionKinds.press("editor.dualAxisDeadzone.rename.accept", "OK (Rename box)",
            function(n, a) { n.acceptRename() },
            { enabled: function(n) { return n.renameOpen },
              reason: function(n) { return "The Rename box is not open." } }),
        ActionKinds.press("editor.dualAxisDeadzone.rename.cancel", "Cancel (Rename box)",
            function(n, a) { n.cancelRename() },
            { enabled: function(n) { return n.renameOpen },
              reason: function(n) { return "The Rename box is not open." } }),
        ActionKinds.press("editor.dualAxisDeadzone.set.axis.first", "Use This Axis (first axis)",
            function(n, a) { n.action.axis1 = uiState.currentInput }),
        ActionKinds.press("editor.dualAxisDeadzone.set.axis.second", "Use This Axis (second axis)",
            function(n, a) { n.action.axis2 = uiState.currentInput }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "dualAxisDeadzone")

    // The Rename action's own step: the name box.
    function openRename() { _dialog.open() }
    readonly property bool renameOpen: _dialog.opened
    function acceptRename() { _dialog.accept() }
    function cancelRename() { _dialog.reject() }

    implicitHeight: _content.height

    Connections {
        target: action

        function onModelChanged() {
            deadzoneListModel.currentValue = _root.action.deadzone
        }
    }


    // Dialog to change the label of the current action
    Dialog {
        id: _dialog

        anchors.centerIn: Overlay.overlay

        // The program's own OK and Cancel (actions), not Qt's stock buttons.
        footer: RowLayout {
            Item { Layout.fillWidth: true }
            Button {
                objectName: "dualAxisDeadzoneRenameCancel"
                actionId: "editor.dualAxisDeadzone.rename.cancel"
                text: "Cancel"
                Layout.margins: Style.dp(8)
                onClicked: _root.cancelRename()
            }
            Button {
                objectName: "dualAxisDeadzoneRenameOk"
                actionId: "editor.dualAxisDeadzone.rename.accept"
                text: "OK"
                highlighted: true
                Layout.margins: Style.dp(8)
                onClicked: _root.acceptRename()
            }
        }
        modal: true
        focus: true

        title: "Rename Action"

        Row {
            anchors.fill: parent

            JGTextField {
                objectName: "dualAxisDeadzoneLabel"
                id: _actionLabel

                width: Style.dp(400)
                focus: true

                text: action.label
                placeholderText: "Action label"

                onAccepted: () => { _dialog.accept() }
            }
        }

        onAccepted: () => { action.label = _actionLabel.text }
    }

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // +-------------------------------------------------------------------
        // | Deadzone instance selection and management
        // +-------------------------------------------------------------------
        // Wraps the picker (and its buttons) onto the next line in a narrow
        // pane.
        Flow {
            Layout.fillWidth: true

            spacing: Style.dp(5)

            Label {
                width: Style.dp(150)
                height: _instanceRow.height
                verticalAlignment: Text.AlignVCenter

                text: "Deadzone instance"
            }

            LabelValueComboBox {
                objectName: "dualAxisDeadzoneInstance"
                id: _instanceRow

                model: _root.deadzoneListModel

                Component.onCompleted: () => {
                    _root.deadzoneListModel.currentValue = _root.action.deadzone
                }

                onSelectionChanged: () => {
                    _root.action.deadzone = _root.deadzoneListModel.currentValue
                }
            }

            // New and Rename follow the list, or go onto the next line.
            Row {
                height: _instanceRow.height
                spacing: Style.dp(5)

                IconButton {
                    anchors.verticalCenter: parent.verticalCenter
                    text: bsi.icons.add_new
                    font.pixelSize: Style.dp(24)

                    actionId: "editor.dualAxisDeadzone.add.deadzone"
                    onClicked: () => ActionKinds.run(_root, actionId)
                }

                IconButton {
                    anchors.verticalCenter: parent.verticalCenter
                    text: bsi.icons.rename
                    font.pixelSize: Style.dp(24)

                    actionId: "editor.dualAxisDeadzone.rename.deadzone"
                    onClicked: () => ActionKinds.run(_root, actionId)
                }
            }
        }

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
                Label {
                    text: _root.action.axis1.label
                }
                Compact.RecordButton {
                    // Takes the axis whose actions are open (26).
                    description: "Use This Axis"
                    actionId: "editor.dualAxisDeadzone.set.axis.first"

                    onClicked: () => ActionKinds.run(_root, actionId)
                }
            }

            // Second axis selection
            RowLayout {
                Label {
                    text: "Second axis: "
                    font.family: Style.uiFont
                    font.weight: 600
                }
                Label {
                    text: _root.action.axis2.label
                }
                Compact.RecordButton {
                    // Takes the axis whose actions are open (26).
                    description: "Use This Axis"
                    actionId: "editor.dualAxisDeadzone.set.axis.second"

                    onClicked: () => ActionKinds.run(_root, actionId)
                }
            }
        }

        // +-------------------------------------------------------------------
        // | First axis actions
        // +-------------------------------------------------------------------
        ActionSelector {
            objectName: "dualAxisDeadzoneFirstActions"
            Layout.fillWidth: true
            label: "First axis"
            actionNode: _root.action
            callback: (x) => { _root.action.appendAction(x, "first") }
        }

        Rectangle {
            id: _firstDivider
            Layout.fillWidth: true
            height: Style.dp(2)
            color: Style.lowColor
        }

        Repeater {
            model: _root.action.getActions("first")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "first"

                Layout.fillWidth: true
            }
        }

        // +-------------------------------------------------------------------
        // | Second axis actions
        // +-------------------------------------------------------------------
        ActionSelector {
            objectName: "dualAxisDeadzoneSecondActions"
            Layout.fillWidth: true
            label: "Second axis"
            actionNode: _root.action
            callback: (x) => { _root.action.appendAction(x, "second") }
        }

        Rectangle {
            id: _secondDivider
            Layout.fillWidth: true
            height: Style.dp(2)
            color: Style.lowColor
        }

        Repeater {
            model: _root.action.getActions("second")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "second"

                Layout.fillWidth: true
            }
        }
    }

    // Drop action for insertion into empty/first slot of the short actions
    ActionDragDropArea {
        target: _firstDivider
        dropCallback: (drop) => {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "first");
        }
    }

    // Drop action for insertion into empty/first slot of the long actions
    ActionDragDropArea {
        target: _secondDivider
        dropCallback: (drop) => {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "second");
        }
    }
}
