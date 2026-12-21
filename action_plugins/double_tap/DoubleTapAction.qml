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
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds


Item {
    id: _root

    property DoubleTapModel action

    Component.onCompleted: ActionKinds.attach(_root, "doubleTap", [
        ActionKinds.choice("editor.doubleTap.set.activateOn.exclusive", "exclusive", "activateOn", "exclusive"),
        ActionKinds.choice("editor.doubleTap.set.activateOn.combined", "combined", "activateOn", "combined"),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "doubleTap")

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // +-------------------------------------------------------------------
        // | Behavior configuration
        // +-------------------------------------------------------------------
        // Wraps onto two lines when the pane is narrow.
        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(10)

            RowLayout {
                Label {
                    id: _label

                    text: "Double-tap threshold (sec)"
                }
                FloatSpinBox {
                    objectName: "doubleTapThreshold"
                    minValue: 0
                    maxValue: 100
                    value: _root.action.threshold
                    stepSize: 0.05

                    onValueModified: (newValue) => {
                        _root.action.threshold = newValue
                    }
                }
            }

            // The choices go on the next line when the label and both
            // don't fit.
            Label {
                height: _tapChoice.height
                verticalAlignment: Text.AlignVCenter
                text: "Single/Double tap:"
            }
            RowLayout {
                id: _tapChoice

                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "exclusive"
                    actionId: "editor.doubleTap.set.activateOn.exclusive"
                    checked: _root.action.activateOn == "exclusive"

                    onClicked: ActionKinds.run(_root, actionId)
                }
                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "combined"
                    actionId: "editor.doubleTap.set.activateOn.combined"
                    checked: _root.action.activateOn == "combined"

                    onClicked: ActionKinds.run(_root, actionId)
                }
            }
        }

        // +-------------------------------------------------------------------
        // | Short press actions
        // +-------------------------------------------------------------------
        ActionSelector {
            objectName: "doubleTapSingleActions"
            Layout.fillWidth: true
            label: "Single Tap"
            actionNode: _root.action
            callback: function(x) { _root.action.appendAction(x, "single"); }
        }

        Rectangle {
            id: _singleDivider
            Layout.fillWidth: true
            height: Style.dp(2)
            color: Style.lowColor
        }

        Repeater {
            model: _root.action.getActions("single")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "single"

                Layout.fillWidth: true
            }
        }

        // +-------------------------------------------------------------------
        // | Long press actions
        // +-------------------------------------------------------------------
        ActionSelector {
            objectName: "doubleTapDoubleActions"
            Layout.fillWidth: true
            label: "Double Tap"
            actionNode: _root.action
            callback: function(x) { _root.action.appendAction(x, "double"); }
        }

        Rectangle {
            id: _doubleDivider
            Layout.fillWidth: true
            height: Style.dp(2)
            color: Style.lowColor
        }

        Repeater {
            model: _root.action.getActions("double")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "double"

                Layout.fillWidth: true
            }
        }
    }

    // Drop action for insertion into empty/first slot of the short actions
    ActionDragDropArea {
        target: _singleDivider
        dropCallback: function(drop) {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "single");
        }
    }

    // Drop action for insertion into empty/first slot of the long actions
    ActionDragDropArea {
        target: _doubleDivider
        dropCallback: function(drop) {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "double");
        }
    }
}
