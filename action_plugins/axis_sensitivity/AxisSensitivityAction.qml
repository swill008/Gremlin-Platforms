// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Axis Sensitivity editor (05 S151).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds

Item {
    id: _root

    property AxisSensitivityModel action

    Component.onCompleted: ActionKinds.attach(_root, "axisSensitivity", [
        ActionKinds.choice("editor.axisSensitivity.set.shape.center", "Center", "shape", "center"),
        ActionKinds.choice("editor.axisSensitivity.set.shape.oneEnd", "One end", "shape", "one-end"),
        ActionKinds.choice("editor.axisSensitivity.set.gentleEnd.start", "Start", "gentleEnd", "start"),
        ActionKinds.choice("editor.axisSensitivity.set.gentleEnd.end", "End", "gentleEnd", "end"),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "axisSensitivity")

    implicitHeight: _content.height

    readonly property string curvatureTip: "0 is unchanged. Above 0: gentler near the center (or the gentle end); below 0: quicker. ±100 is the strongest."

    // Whole numbers of any size are accepted while typing; the box and the
    // model set them to the nearest end of the range (S151).
    component RangeBox: JGSpinBox {
        validator: RegularExpressionValidator { regularExpression: /-?\d{0,4}/ }
    }

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(8)

        GridLayout {
            Layout.fillWidth: true
            columns: 3
            columnSpacing: Style.dp(8)

            // Control style
            Label { text: "Control style" }
            RowLayout {
                Layout.columnSpan: 2
                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "Center"
                    actionId: "editor.axisSensitivity.set.shape.center"
                    checked: _root.action.shape === "center"
                    onClicked: ActionKinds.run(_root, actionId)
                }
                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "One end"
                    actionId: "editor.axisSensitivity.set.shape.oneEnd"
                    checked: _root.action.shape === "one-end"
                    onClicked: ActionKinds.run(_root, actionId)
                }
            }

            // Gentle at (One end only)
            Label {
                visible: _root.action.shape === "one-end"
                text: "Gentle at"
            }
            RowLayout {
                visible: _root.action.shape === "one-end"
                Layout.columnSpan: 2
                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "Start"
                    actionId: "editor.axisSensitivity.set.gentleEnd.start"
                    checked: _root.action.gentleEnd === "start"
                    onClicked: ActionKinds.run(_root, actionId)
                }
                RadioButton {
                    autoExclusive: false
                    checkable: false
                    text: "End"
                    actionId: "editor.axisSensitivity.set.gentleEnd.end"
                    checked: _root.action.gentleEnd === "end"
                    onClicked: ActionKinds.run(_root, actionId)
                }
            }

            // Curvature
            Label { text: "Curvature" }
            Slider {
                objectName: "axisSensitivityCurvatureSlider"
                Layout.fillWidth: true
                Layout.minimumWidth: Style.dp(60)
                Layout.preferredWidth: Style.dp(60)
                from: -100
                to: 100
                stepSize: 1
                snapMode: Slider.SnapAlways
                value: _root.action.curvature
                onMoved: _root.action.curvature = Math.round(value)
                ToolTip.visible: hovered
                ToolTip.text: _root.curvatureTip
            }
            RangeBox {
                objectName: "axisSensitivityCurvature"
                from: -100
                to: 100
                value: _root.action.curvature
                onValueModified: _root.action.curvature = value
                ToolTip.visible: hovered
                ToolTip.text: _root.curvatureTip
            }

            // Output range
            Label { text: "Output range" }
            Slider {
                objectName: "axisSensitivityRangeSlider"
                Layout.fillWidth: true
                Layout.minimumWidth: Style.dp(60)
                Layout.preferredWidth: Style.dp(60)
                from: 10
                to: 100
                stepSize: 1
                snapMode: Slider.SnapAlways
                value: _root.action.outputRange
                onMoved: _root.action.outputRange = Math.round(value)
            }
            RowLayout {
                RangeBox {
                    objectName: "axisSensitivityRange"
                    from: 10
                    to: 100
                    value: _root.action.outputRange
                    onValueModified: _root.action.outputRange = value
                }
                Label { text: "%" }
            }
            Label {
                Layout.columnSpan: 3
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: Style.fgMuted
                text: "Full deflection gives this much output."
            }
        }

        SensitivityGraph {
            size: Style.dp(160)
            values: _root.action.graphValues
        }
    }
}
