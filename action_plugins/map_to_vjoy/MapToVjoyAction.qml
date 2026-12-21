// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Profile
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style


Item {
    id: _root

    property MapToVjoyModel action

    Component.onCompleted: ActionKinds.attach(_root, "mapToVjoy", [
        ActionKinds.choice("editor.mapToVjoy.set.axisMode.absolute", "Absolute", "axisMode", "absolute"),
        ActionKinds.choice("editor.mapToVjoy.set.axisMode.relative", "Relative", "axisMode", "relative"),
        ActionKinds.toggle("editor.mapToVjoy.set.buttonInverted", "Invert activation", "buttonInverted"),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "mapToVjoy")

    implicitHeight: _content.height

    // Used on a button, the output may also be a hat direction (05 S185) or
    // one end of an axis (05 S186).
    readonly property bool _onButton: _root.action.actionBehavior == "button"


    // The picker, then its options on their own lines (EW-2): the axis
    // choices wrap when the pane is narrow, "Invert activation" sits under
    // the picker as in Map to Xbox.
    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        VJoySelector {
            objectName: "vjoyTarget"
            Layout.fillWidth: true
            Layout.minimumWidth: Style.dp(160)
            validTypes: _root._onButton ? ["button", "axis", "hat"]
                                        : [_root.action.actionBehavior]

            // Propagate internal changes to the external interface.
            onSelectionChanged: (vjoyId, inputType, inputId) => {
                _root.action.vjoyDeviceId = vjoyId
                _root.action.vjoyInputType = inputType
                _root.action.vjoyInputId = inputId

            }

            Component.onCompleted: {
                initialize(
                    _root.action.vjoyDeviceId,
                    _root._onButton ? _root.action.vjoyInputType
                                    : _root.action.actionBehavior,
                    _root.action.vjoyInputId
                )
            }
        }

        // UI for a physical axis behaving as an axis
        Loader {
            active: _root.action.vjoyInputType == "axis"
            visible: active
            Layout.fillWidth: true

            sourceComponent: Flow {
                spacing: Style.dp(8)

                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "Absolute"
                    actionId: "editor.mapToVjoy.set.axisMode.absolute"
                    checked: _root.action.axisMode == "absolute"

                    onClicked: ActionKinds.run(_root, actionId)
                }
                RadioButton {
                    id: _relativeMode
                    autoExclusive: false
                    checkable: false
                    text: "Relative"
                    actionId: "editor.mapToVjoy.set.axisMode.relative"
                    checked: _root.action.axisMode == "relative"

                    onClicked: ActionKinds.run(_root, actionId)
                }

                // "Speed" wraps with its box, never apart from it.
                Row {
                    visible: _relativeMode.checked
                    spacing: Style.dp(8)

                    Label {
                        text: "Speed"
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    FloatSpinBox {
                        objectName: "vjoyAxisScaling"
                        minValue: 0
                        maxValue: 100
                        stepSize: 0.1
                        value: _root.action.axisScaling

                        onValueModified: (newValue) => {
                            _root.action.axisScaling = newValue
                        }
                    }
                }
            }
        }
        // A button on one end of an axis in Absolute mode (05 S186).
        Loader {
            active: _root._onButton && _root.action.vjoyInputType == "axis"
                    && _root.action.axisMode == "absolute"
            visible: active

            sourceComponent: RowLayout {
                spacing: Style.dp(8)

                Label { text: "Button moves the axis to" }
                ComboBox {
                    objectName: "vjoyButtonMovesAxis"
                    implicitContentWidthPolicy: ComboBox.WidestText
                    textRole: "label"
                    valueRole: "value"
                    model: [
                        { value: "upper", label: "Upper end" },
                        { value: "lower", label: "Lower end" },
                        { value: "", label: "Not set" }
                    ]
                    currentIndex: Math.max(0, indexOfValue(_root.action.axisButtonEnd))
                    onActivated: {
                        _root.action.axisButtonEnd = currentValue
                    }
                }
            }
        }
        // A button on a hat direction (05 S185).
        Loader {
            active: _root._onButton && _root.action.vjoyInputType == "hat"
            visible: active

            sourceComponent: RowLayout {
                spacing: Style.dp(8)

                Label { text: "Direction" }
                ComboBox {
                    objectName: "vjoyHatDirection"
                    implicitContentWidthPolicy: ComboBox.WidestText
                    textRole: "label"
                    valueRole: "value"
                    model: [
                        { value: "north", label: "North" },
                        { value: "north-east", label: "North-East" },
                        { value: "east", label: "East" },
                        { value: "south-east", label: "South-East" },
                        { value: "south", label: "South" },
                        { value: "south-west", label: "South-West" },
                        { value: "west", label: "West" },
                        { value: "north-west", label: "North-West" },
                        { value: "", label: "Not set" }
                    ]
                    currentIndex: Math.max(0, indexOfValue(_root.action.vjoyHatDirection))
                    onActivated: {
                        _root.action.vjoyHatDirection = currentValue
                    }
                }
            }
        }
        // UI for a button input
        Loader {
            active: _root.action.vjoyInputType == "button"
            visible: active

            sourceComponent: Switch {
                text: "Invert activation"
                actionId: "editor.mapToVjoy.set.buttonInverted"
                checked: _root.action.buttonInverted

                onToggled: ActionKinds.run(_root, actionId, {value: checked})
            }
        }
    }
}
