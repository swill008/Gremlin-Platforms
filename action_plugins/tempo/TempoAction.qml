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

    property TempoModel action

    Component.onCompleted: ActionKinds.attach(_root, "tempo", [
        ActionKinds.choice("editor.tempo.set.activateOn.press", "press", "activateOn", "press"),
        ActionKinds.choice("editor.tempo.set.activateOn.release", "release", "activateOn", "release"),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "tempo")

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

                    text: "Long-press threshold (sec)"
                }
                FloatSpinBox {
                    objectName: "tempoThreshold"
                    minValue: 0
                    maxValue: 100
                    value: _root.action.threshold
                    stepSize: 0.05

                    onValueModified: (newValue) => {
                        _root.action.threshold = newValue
                    }
                }
            }

            RowLayout {
                Label {
                    text: "Activate on"
                }
                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "press"
                    actionId: "editor.tempo.set.activateOn.press"
                    checked: _root.action.activateOn == "press"

                    onClicked: ActionKinds.run(_root, actionId)
                }
                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "release"
                    actionId: "editor.tempo.set.activateOn.release"
                    checked: _root.action.activateOn == "release"

                    onClicked: ActionKinds.run(_root, actionId)
                }
            }
        }

        // +-------------------------------------------------------------------
        // | Short press actions
        // +-------------------------------------------------------------------
        ActionSelector {
            objectName: "tempoShortActions"
            Layout.fillWidth: true
            label: "Short press"
            actionNode: _root.action
            callback: function(x) { _root.action.appendAction(x, "short"); }
        }

        Rectangle {
            id: _shortDivider
            Layout.fillWidth: true
            height: Style.dp(2)
            color: Style.lowColor
        }

        Repeater {
            model: _root.action.getActions("short")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "short"

                Layout.fillWidth: true
            }
        }

        // +-------------------------------------------------------------------
        // | Long press actions
        // +-------------------------------------------------------------------
        ActionSelector {
            objectName: "tempoLongActions"
            Layout.fillWidth: true
            label: "Long press"
            actionNode: _root.action
            callback: function(x) { _root.action.appendAction(x, "long"); }
        }

        Rectangle {
            id: _longDivider
            Layout.fillWidth: true
            height: Style.dp(2)
            color: Style.lowColor
        }

        Repeater {
            model: _root.action.getActions("long")

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: "long"

                Layout.fillWidth: true
            }
        }
    }

    // Drop action for insertion into empty/first slot of the short actions
    ActionDragDropArea {
        target: _shortDivider
        dropCallback: function(drop) {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "short");
        }
    }

    // Drop action for insertion into empty/first slot of the long actions
    ActionDragDropArea {
        target: _longDivider
        dropCallback: function(drop) {
            modelData.dropAction(drop.text, modelData.sequenceIndex, "long");
        }
    }
}
