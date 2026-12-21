// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// The chart with the bars, and the Stick Position
// table beside it (always: the window's smallest
// width keeps the room).
Row {
    required property var win
    readonly property var _model: win._model
    property alias graph: _graph
    id: _chartRow
    objectName: "sensitivityChartArea"
    Layout.leftMargin: win._indent
    spacing: win._tableGap

    Item {
        id: _chartBlock
        objectName: "sensitivityChartBlock"
        width: _graph.implicitWidth
        height: _graph.implicitHeight

        SensitivityWindowGraph {
            id: _graph
            objectName: "sensitivityGraphPart"
            // Over the Advanced editor's grid: the live
            // dots show on it too.
            z: 1
            size: win._chartSize
            normalValues: _model.graphNormal
            precisionValues: _model.graphPrecision
            showPrecision: _model.precisionOn
            editing: win._which
            // Advanced: the editor's grid lies on the square.
            chartShown: win._basicNow
            liveValue: _model.liveValue
            outputValue: _model.outputNow
            shape: _model.shape
            dotOnPrecision: _model.precisionLive === "on"
            barsTip: win._previewTip
            outputTip: _model.outputTip
            dotTip: win._dotTip
            // A click on the faint curve edits it.
            onCurveClicked: function(which) { win.editing = which }
        }

        // The chart's tooltip (D-SENS-TOOLTIPS): what the
        // dot is. Only over the square (the bars and
        // dots keep their own).
        Item {
            objectName: "sensitivityChartTip"
            width: win._chartSize
            height: win._chartSize
            z: -1
            HoverHandler { id: _chartHover }
            ToolTip.visible: _chartHover.hovered
            ToolTip.text: "Move the stick and the gold dot shows where it is on the curve."
        }

        // Advanced: the Response Curve editor's grid
        // alone, on the chart square; its other rows are
        // above and under the chart.
        SensitivityCurveEditor {
            win: _chartRow.win
            id: _gridEditor
            objectName: "sensitivityCurveEditorGrid"
            parts: "grid"
            enabled: win._editable
            visible: !win._basicNow
            editor: win._advancedEditor
            x: item && item.gridRect ? -item.gridRect.x : 0
            y: item && item.gridRect ? -item.gridRect.y : 0
            width: item ? item.implicitWidth : 0
            height: item ? item.implicitHeight : 0
        }
        // RestoreNone: the editor is replaced as a whole,
        // so there is nothing to restore.
        // The window's two dots stand for the editor's one.
        Binding {
            target: _gridEditor.item
            property: "liveDotShown"
            restoreMode: Binding.RestoreNone
            value: false
            when: !!_gridEditor.item && _gridEditor.item.liveDotShown !== undefined
        }
        // The window's menu rows after the editor's own (A30).
        Binding {
            target: _gridEditor.item
            property: "extraActions"
            restoreMode: Binding.RestoreNone
            value: win._windowActions
            when: !!_gridEditor.item && _gridEditor.item.extraActions !== undefined
        }
    }

    SensitivityStickReadouts {
        win: _chartRow.win
        graph: _graph
    }
}
