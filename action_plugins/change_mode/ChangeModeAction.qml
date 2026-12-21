// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import QtQuick.Controls.Universal as U

import Gremlin.Profile
import Gremlin.Backend
import Gremlin.Base
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style
import Gremlin.UI


Item {
    id: _root

    property ChangeModeModel action

    // Made through ModelFactory (PYSIDE-1407): freed with this item.
    readonly property ModeHierarchyModel _modeHierarchyModel:
        ModelFactory.create("ModeHierarchyModel", _root, {})

    Component.onCompleted: ActionKinds.attach(_root, "changeMode", [
        ActionKinds.press("editor.changeMode.add.mode", "Add Mode",
            function(n, a) { n.action.addTargetMode() }),
        ActionKinds.press("editor.changeMode.remove.mode", "Remove",
            function(n, a) { n.action.deleteTargetMode(a.row - 1) },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The mode's number in the cycle list, counting from 1." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "changeMode")

    implicitHeight: _content.height

    RowLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right


        ComboBox {
            objectName: "changeModeType"
            id: _changeType

            Layout.alignment: Qt.AlignTop

            model: ["Switch", "Previous", "Unwind", "Cycle", "Temporary"]

            Component.onCompleted: function() {
                currentIndex = find(_root.action.changeType)
            }

            onActivated: function() {
                _root.action.changeType = currentValue
            }
        }

        // Mode switch selection UI
        RowLayout {
            visible: _changeType.currentValue === "Switch"

            Label {
                text: "Switch to mode"
            }

            TooltipComboBox {
                objectName: "changeModeSwitchTarget"
                id: _switch_combo

                readonly property ModeListModel _modes:
                    ModelFactory.create("ModeListModel", _switch_combo, {})

                Layout.preferredWidth: Style.dp(200)

                model: _modes
                textRole: "name"
                valueRole: "name"

                Component.onCompleted: function() {
                    currentIndex = find(_root.action.targetModes[0])
                }

                onActivated: function() {
                    _root.action.setTargetMode(currentValue, 0)
                }

                Connections {
                    target: _changeType
                    function onActivated() {
                        if(visible)
                        {
                            _switch_combo.currentIndex = _switch_combo.find(
                                _root.action.targetModes[0]
                            )
                        }
                    }
                }
            }
        }

        // Switch to previous mode UI
        RowLayout {
            visible: _changeType.currentValue === "Previous"

            Label {
                text: "Change to the previously active mode"
            }
        }

        // Unwind one mode from the stack UI
        RowLayout {
            visible: _changeType.currentValue === "Unwind"

            Label {
                text: "Unwind one mode in the stack"
            }
        }

        // Mode cycle setup UI
        RowLayout {
            visible: _changeType.currentValue === "Cycle"

            Label {
                Layout.alignment: Qt.AlignTop

                text: "Cycle through these modes"
            }

            ColumnLayout {
                Layout.fillWidth: true

                Repeater {
                    model: _root.action.targetModes

                    RowLayout {
                        id: _cycleRow

                        required property int index

                        // Belongs to the delegate root, never the Repeater.
                        readonly property ModeListModel _modes:
                            ModelFactory.create("ModeListModel", _cycleRow, {})

                        TooltipComboBox {
                            objectName: "changeModeCycleTarget_" + _cycleRow.index
                            Layout.preferredWidth: Style.dp(200)

                            model: _cycleRow._modes
                            textRole: "name"
                            valueRole: "name"

                            Component.onCompleted: function() {
                                currentIndex = find(_root.action.targetModes[index])
                            }

                            onActivated: function() {
                                _root.action.setTargetMode(currentValue, index)
                            }
                        }

                        IconButton {
                            text: bsi.icons.remove
                            actionId: "editor.changeMode.remove.mode"

                            onClicked: ActionKinds.run(_root, actionId, {row: index + 1})
                        }
                    }
                }

                Button {
                    text: "Add Mode"
                    actionId: "editor.changeMode.add.mode"

                    onClicked: ActionKinds.run(_root, actionId)
                }

            }
        }

        // Temporary mode switch UI
        RowLayout {
            visible: _changeType.currentValue === "Temporary"

            Label {
                text: "Temporarily switch to mode"
            }

            TooltipComboBox {
                objectName: "changeModeTemporaryTarget"
                id: temporary_combo

                readonly property ModeListModel _modes:
                    ModelFactory.create("ModeListModel", temporary_combo, {})

                Layout.preferredWidth: Style.dp(200)

                model: _modes
                textRole: "name"
                valueRole: "name"

                Component.onCompleted: function() {
                    currentIndex = find(_root.action.targetModes[0])
                }

                onActivated: function() {
                    _root.action.setTargetMode(currentValue, 0)
                }

                Connections {
                    target: _changeType
                    function onActivated() {
                        if(visible)
                        {
                            temporary_combo.currentIndex = temporary_combo.find(
                                _root.action.targetModes[0]
                            )
                        }
                    }
                }
            }
        }

        LayoutHorizontalSpacer {}
    }
}
