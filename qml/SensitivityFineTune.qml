// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// Under the chart: Curvature and Output range (Basic).
ColumnLayout {
    required property var win
    readonly property var _model: win._model
    id: _fineTune
    objectName: "sensitivityFineTune"
    Layout.fillWidth: true
    Layout.leftMargin: win._indent
    visible: win._basicNow
    enabled: win._editable
    spacing: Style.dp(8)
    // Curvature is always lit in Basic: moving it turns
    // Gentle at on.
    SensitivitySliderRow {
        win: _fineTune.win
        Layout.fillWidth: true
        label: "Curvature"
        tip: win._curvatureTip
        field: "Curvature"
        from: -100
        to: 100
        value: win._which === "precision"
            ? _model.precisionCurvature : _model.normalCurvature
    }
    SensitivitySliderRow {
        win: _fineTune.win
        Layout.fillWidth: true
        label: "Output range"
        tip: win._outputTip
        field: "Output"
        from: 10
        to: 100
        unit: "%"
        value: win._which === "precision"
            ? _model.precisionOutput : _model.normalOutput
    }
}
