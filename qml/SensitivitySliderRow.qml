// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// A slider with its number box (one Undo step per drag or held arrow).
RowLayout {
    required property var win
    id: _sliderRow
    property string label: ""
    property string tip: ""
    property string field: ""
    property int from: 0
    property int to: 100
    property int value: 0
    property string unit: ""
    spacing: Style.dp(12)
    Label {
        Layout.preferredWidth: win._choicesX - win._indent - Style.dp(54)
        text: _sliderRow.label
    }
    Slider {
        objectName: "sensitivity_" + _sliderRow.field + "Slider"
        Layout.fillWidth: true
        Layout.minimumWidth: Style.dp(80)
        from: _sliderRow.from
        to: _sliderRow.to
        stepSize: 1
        snapMode: Slider.SnapAlways
        value: _sliderRow.value
        onMoved: {
            win._set(win._which + _sliderRow.field, Math.round(value))
            if (!pressed)
                win._commit()
        }
        onPressedChanged: if (!pressed) win._commit()
        ToolTip.visible: hovered && !pressed
        ToolTip.text: _sliderRow.tip
    }
    SpinBox {
        objectName: "sensitivity_" + _sliderRow.field + "Box"
        Layout.preferredWidth: Style.dp(110)
        editable: true
        from: _sliderRow.from
        to: _sliderRow.to
        value: _sliderRow.value
        validator: RegularExpressionValidator { regularExpression: /-?\d{0,4}/ }
        readonly property bool held: up.pressed || down.pressed
        onValueModified: {
            win._set(win._which + _sliderRow.field, value)
            if (!held)
                win._commit()
        }
        onHeldChanged: if (!held) win._commit()
        ToolTip.visible: hovered
        ToolTip.text: _sliderRow.tip
    }
    Label {
        Layout.preferredWidth: Style.dp(16)
        text: _sliderRow.unit
        color: Style.fgSoft
    }
}
