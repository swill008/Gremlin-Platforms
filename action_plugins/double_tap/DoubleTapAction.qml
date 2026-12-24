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

        FormPointsNote {
            line: "Single tap and Double tap are this box's two connection points: connect them on the chart."
        }
    }
}
