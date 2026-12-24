// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import QtQuick.Controls.Universal as U

import Gremlin.Backend
import Gremlin.Base as Base
import Gremlin.Compact as Compact
import Gremlin.Profile
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import Gremlin.Style


Item {
    id: _root

    property MapToMouseModel action
    property bool useCompact: false

    property int limitLow: 0
    property int limitHigh: 100000

    Component.onCompleted: ActionKinds.attach(_root, "mapToMouse", [
        ActionKinds.choice("editor.mapToMouse.set.mode.button", "Button", "mode", "Button"),
        ActionKinds.choice("editor.mapToMouse.set.mode.motion", "Motion", "mode", "Motion"),
        ActionKinds.choice("editor.mapToMouse.set.direction.xAxis", "X Axis", "direction", 90),
        ActionKinds.choice("editor.mapToMouse.set.direction.yAxis", "Y Axis", "direction", 0),
    ])
    Component.onDestruction: ActionKinds.detach(_root)

    implicitHeight: _content.height

    // The part of the settings for an input type: the type the box takes from its
    // connections, which the model answers as actionBehavior. A box with no type yet
    // answers "" (L6) and shows every part, so its saved settings can be seen and changed
    // before it is connected (U3).
    function showsPart(type) {
        var behavior = _root.action.actionBehavior
        // Only "button", "axis" and "hat" name a type (L6); "" or anything else shows all.
        if (behavior !== "button" && behavior !== "axis" && behavior !== "hat")
            return true
        return behavior === type
    }

    // Templates: each use is named by its Loader (mapToMouse...), so these names never show.
    Component { id: _baseSpinBox;         Base.SpinBox         { objectName: "mapToMouseSpinBoxTemplate" } }
    Component { id: _compactSpinBox;      Compact.SpinBox      { objectName: "mapToMouseSpinBoxTemplate" } }
    Component { id: _baseFloatSpinBox;    Base.FloatSpinBox    { objectName: "mapToMouseFloatTemplate" } }
    Component { id: _compactFloatSpinBox; Compact.FloatSpinBox { objectName: "mapToMouseFloatTemplate" } }

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        RowLayout {
            Label {
                id: _label

                Layout.preferredWidth: Style.dp(50)

                text: "<B>Mode</B>"
            }

            // Radio buttons to select the desired mapping mode.
            RadioButton {
                autoExclusive: false
                checkable: false
                id: _mode_button

                text: "Button"
                actionId: "editor.mapToMouse.set.mode.button"
                visible: _root.showsPart("button")

                checked: _root.action.mode === "Button"
                onClicked: ActionKinds.run(_root, actionId)
            }

            RadioButton {
                autoExclusive: false
                checkable: false
                id: _mode_motion

                Layout.fillWidth: true

                text: "Motion"

                actionId: "editor.mapToMouse.set.mode.motion"
                checked: _root.action.mode === "Motion"
                onClicked: ActionKinds.run(_root, actionId)
            }
        }

        // Button configuration.
        RowLayout {
            visible: _mode_button.checked

            Label {
                text: "Mouse Button"
            }

            InputListener {
                callback: (inputs) => { _root.action.updateInputs(inputs) }
                multipleInputs: false
                eventTypes: ["mouse"]

                text: _root.action.button
            }

        }

        // Motion configuration for button-like inputs.
        GridLayout {
            visible: _mode_motion.checked && _root.showsPart("button")

            // Label and box pairs: two pairs a line when they fit, else one,
            // else each box under its label.
            readonly property real _pair: Math.max(_btnMinLabel.implicitWidth,
                _btnMaxLabel.implicitWidth, _btnTimeLabel.implicitWidth,
                _btnDirLabel.implicitWidth) + Style.dp(150) + columnSpacing

            columns: _content.width >= 2 * _pair + columnSpacing ? 4
                : _content.width >= _pair ? 2 : 1

            Label {
                id: _btnMinLabel

                text: "Minimum speed (px/s)"
            }

            Loader {
                id: _min_speed_button

                Layout.preferredWidth: Style.dp(150)

                sourceComponent: _root.useCompact ? _compactSpinBox : _baseSpinBox

                onLoaded: {
                    item.objectName = "mapToMouseButtonMinSpeed"
                    item.from  = _root.limitLow
                    item.to    = Qt.binding(() => _max_speed_button.item ? _max_speed_button.item.value : _root.limitHigh)
                    item.value = Qt.binding(() => _root.action.minSpeed)
                    item.onValueModified.connect(() => { _root.action.minSpeed = item.value })
                }
            }

            Label {
                id: _btnMaxLabel

                text: "Maximum speed (px/s)"
            }

            Loader {
                id: _max_speed_button

                Layout.preferredWidth: Style.dp(150)

                sourceComponent: _root.useCompact ? _compactSpinBox : _baseSpinBox

                onLoaded: {
                    item.objectName = "mapToMouseButtonMaxSpeed"
                    item.from  = Qt.binding(() => _min_speed_button.item ? _min_speed_button.item.value : _root.limitLow)
                    item.to    = _root.limitHigh
                    item.value = Qt.binding(() => _root.action.maxSpeed)
                    item.onValueModified.connect(() => { _root.action.maxSpeed = item.value })
                }
            }

            Label {
                id: _btnTimeLabel

                text: "Time to maximum speed (sec)"
            }

            Loader {
                Layout.preferredWidth: Style.dp(150)

                sourceComponent: _root.useCompact ? _compactFloatSpinBox : _baseFloatSpinBox

                onLoaded: {
                    item.objectName = "mapToMouseButtonTime"
                    item.minValue = 0
                    item.maxValue = 60
                    item.stepSize = 1.0
                    item.decimals = 1
                    item.value    = Qt.binding(() => _root.action.timeToMaxSpeed)
                    item.onValueModified.connect((newValue) => { _root.action.timeToMaxSpeed = newValue })
                }
            }

            Label {
                id: _btnDirLabel

                text: "Direction (degrees)"
            }

            Loader {
                Layout.preferredWidth: Style.dp(150)

                sourceComponent: _root.useCompact ? _compactSpinBox : _baseSpinBox

                onLoaded: {
                    item.objectName = "mapToMouseButtonDirection"
                    item.from     = 0
                    item.to       = 360
                    item.stepSize = 15
                    item.value    = Qt.binding(() => _root.action.direction)
                    item.onValueModified.connect(() => { _root.action.direction = item.value })
                }
            }
        }

        // Motion configuration for axis inputs.
        ColumnLayout {
            visible: _mode_motion.checked && _root.showsPart("axis")

            RowLayout {
                Label {
                    text: "Control motion of"
                }

                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "X Axis"
                    actionId: "editor.mapToMouse.set.direction.xAxis"

                    checked: _root.action.direction === 90
                    onClicked: ActionKinds.run(_root, actionId)
                }

                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "Y Axis"
                    actionId: "editor.mapToMouse.set.direction.yAxis"

                    checked: _root.action.direction === 0
                    onClicked: ActionKinds.run(_root, actionId)
                }
            }

            // Label and box pairs, one per line, so they fit a narrow pane.
            GridLayout {
                columns: 2

                Label {
                    text: "Minimum speed (px/s)"
                }

                Loader {
                    id: _min_speed_axis

                    Layout.preferredWidth: Style.dp(150)

                    sourceComponent: _root.useCompact ? _compactSpinBox : _baseSpinBox

                    onLoaded: {
                        item.objectName = "mapToMouseAxisMinSpeed"
                        item.from  = _root.limitLow
                        item.to    = Qt.binding(() => _max_speed_axis.item ? _max_speed_axis.item.value : _root.limitHigh)
                        item.value = Qt.binding(() => _root.action.minSpeed)
                        item.onValueModified.connect(() => { _root.action.minSpeed = item.value })
                    }
                }

                Label {
                    text: "Maximum speed (px/s)"
                }

                Loader {
                    id: _max_speed_axis

                    Layout.preferredWidth: Style.dp(150)

                    sourceComponent: _root.useCompact ? _compactSpinBox : _baseSpinBox

                    onLoaded: {
                        item.objectName = "mapToMouseAxisMaxSpeed"
                        item.from  = Qt.binding(() => _min_speed_axis.item ? _min_speed_axis.item.value : _root.limitLow)
                        item.to    = _root.limitHigh
                        item.value = Qt.binding(() => _root.action.maxSpeed)
                        item.onValueModified.connect(() => { _root.action.maxSpeed = item.value })
                    }
                }
            }
        }

        // Motion configuration for hat inputs.
        GridLayout {
            visible: _mode_motion.checked && _root.showsPart("hat")

            // Label and box pairs, one per line; labels keep their text width.
            // Too narrow for a label beside its box, each box goes under its
            // label.
            columns: _content.width >= _hatTimeLabel.implicitWidth + Style.dp(150)
                + columnSpacing ? 2 : 1

            Label {
                text: "Minimum speed (px/s)"
            }

            Loader {
                id: _min_speed_hat

                Layout.preferredWidth: Style.dp(150)

                sourceComponent: _root.useCompact ? _compactSpinBox : _baseSpinBox

                onLoaded: {
                    item.objectName = "mapToMouseHatMinSpeed"
                    item.from  = _root.limitLow
                    item.to    = Qt.binding(() => _max_speed_hat.item ? _max_speed_hat.item.value : _root.limitHigh)
                    item.value = Qt.binding(() => _root.action.minSpeed)
                    item.onValueModified.connect(() => { _root.action.minSpeed = item.value })
                }
            }

            Label {
                text: "Maximum speed (px/s)"
            }

            Loader {
                id: _max_speed_hat

                Layout.preferredWidth: Style.dp(150)

                sourceComponent: _root.useCompact ? _compactSpinBox : _baseSpinBox

                onLoaded: {
                    item.objectName = "mapToMouseHatMaxSpeed"
                    item.from  = Qt.binding(() => _min_speed_hat.item ? _min_speed_hat.item.value : _root.limitLow)
                    item.to    = _root.limitHigh
                    item.value = Qt.binding(() => _root.action.maxSpeed)
                    item.onValueModified.connect(() => { _root.action.maxSpeed = item.value })
                }
            }

            Label {
                id: _hatTimeLabel

                text: "Time to maximum speed (sec)"
            }

            Loader {
                sourceComponent: _root.useCompact ? _compactFloatSpinBox : _baseFloatSpinBox

                onLoaded: {
                    item.objectName = "mapToMouseHatTime"
                    item.minValue = 0
                    item.maxValue = 30
                    item.stepSize = 1.0
                    item.decimals = 1
                    item.value    = Qt.binding(() => _root.action.timeToMaxSpeed)
                    item.onValueModified.connect((newValue) => { _root.action.timeToMaxSpeed = newValue })
                }
            }
        }
    }
}
