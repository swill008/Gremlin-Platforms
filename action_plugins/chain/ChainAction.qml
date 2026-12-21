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

    Component.onCompleted: ActionKinds.attach(_edit, "chain", [
        ActionKinds.press("editor.chain.add.sequence", "Add Chain Sequence",
            function(n, a) { n.action.addSequence() }),
        ActionKinds.press("editor.chain.remove.sequence", "Remove",
            function(n, a) { n.action.removeSequence(a.row - 1) },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The chain sequence's number, counting from 1." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_edit, "chain")

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // Wraps Add Chain Sequence onto a second line in a narrow pane.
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
                    value: _root.action.timeout
                    stepSize: 0.1

                    onValueModified: (newValue) => {
                        _root.action.timeout = newValue
                    }
                }
            }

            Button {
                text: "Add Chain Sequence"
                actionId: "editor.chain.add.sequence"

                onPressed: ActionKinds.run(_edit, actionId)
            }
        }

        Repeater {
            model: _root.action.chainCount

            delegate: ChainSet {}
        }
    }

    component ChainSet : ColumnLayout {
        Layout.fillWidth: true

        RowLayout {
            Layout.fillWidth: true

            ActionSelector {
                objectName: "chainSequence_" + index
                Layout.fillWidth: true
                label: "Sequence " + (index + 1)
                actionNode: _root.action
                callback: function(x) {
                    _root.action.appendAction(x, index.toString());
                }
            }

            IconButton {
                text: bsi.icons.remove
                actionId: "editor.chain.remove.sequence"

                onClicked: ActionKinds.run(_edit, actionId, {row: index + 1})
            }
        }

        Rectangle {
            Layout.fillWidth: true
            height: Style.dp(2)
            color: Style.lowColor
        }

        ListView {
            id: _chainSequence

            model: _root.action.getActions(index.toString())

            Layout.fillWidth: true
            implicitHeight: contentHeight

            delegate: ActionNode {
                action: modelData
                parentAction: _root.action
                containerName: index.toString()

                width: _chainSequence.width
            }
        }
    }
}
