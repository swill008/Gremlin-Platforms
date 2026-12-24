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
    id: _edit

    property ChainModel action

    // Lowering the number of steps asks first when a step that goes has connections:
    // the draft's commit removes those connections (16 S23, 05 S192). A raise writes at
    // once; the model refuses fewer than 1.
    function setSteps(count) {
        var steps = _edit.action.steps
        if (count >= steps) {
            _edit.action.steps = count
            return
        }
        var lost = _edit.action.connectionsLostBy(count)
        if (!lost) {
            _edit.action.steps = count
            return
        }
        _stepsGate.confirmThen("Fewer Steps",
            (lost === 1 ? "1 connection" : lost + " connections") + " from "
            + (count + 1 === steps ? "step " + steps : "steps " + (count + 1) + " to " + steps)
            + " will be removed. "
            + (count === 1 ? "Step 1 keeps its connections." : "Steps 1 to " + count + " keep theirs."),
            "Remove Steps", function() { _edit.action.steps = count },
            function() { _stepsBox.value = Qt.binding(function() { return _edit.action.steps }) },
            true)
    }

    Component.onCompleted: ActionKinds.attach(_edit, "chain", [
        ActionKinds.press("editor.chain.add.sequence", "Add Step",
            function(n, a) { n.setSteps(n.action.steps + 1) },
            { enabled: function(n, a) { return n.action.steps < 99 },
              reason: function(n, a) { return "A Chain has at most 99 steps." } }),
        ActionKinds.press("editor.chain.remove.sequence", "Remove Step",
            function(n, a) { n.setSteps(n.action.steps - 1) },
            { destructive: true,
              enabled: function(n, a) { return n.action.steps > 1 },
              reason: function(n, a) { return "A Chain has at least 1 step." } }),
    ])
    Component.onDestruction: ActionKinds.detach(_edit)

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // Wraps Steps onto a second line in a narrow pane.
        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(10)

            RowLayout {
                Label {
                    id: _label

                    text: "Timeout (sec, 0 = never)"
                }

                FloatSpinBox {
                    objectName: "chainTimeout"
                    minValue: 0
                    maxValue: 3600
                    value: _edit.action.timeout
                    stepSize: 0.1

                    onValueModified: (newValue) => {
                        _edit.action.timeout = newValue
                    }
                }
            }

            RowLayout {
                Label {
                    text: "Steps"
                }

                JGSpinBox {
                    id: _stepsBox
                    objectName: "chainSteps"

                    value: _edit.action.steps
                    from: 1
                    to: 99

                    onValueModified: () => { _edit.setSteps(value) }
                }
            }
        }

        FormPointsNote {
            line: "Each step is one of this box's connection points: connect them on the chart."
        }
    }

    // Asks before fewer steps drop connections.
    DismissibleDialog {
        id: _stepsGate
    }
}
