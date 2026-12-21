// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// Under the step line: the picks and Gentle at
// (Basic) or the editor's curve-type row (Advanced),
// in the same height, so the chart never moves.
Item {
    required property var win
    readonly property var _model: win._model
    id: _curveTools
    objectName: "sensitivityCurveTools"
    Layout.fillWidth: true
    Layout.leftMargin: win._indent
    implicitHeight: Math.max(_basicTools.implicitHeight,
        _typePart.item ? _typePart.item.implicitHeight : 0)

    Item {
        anchors.fill: parent
        visible: win._basicNow
        ColumnLayout {
            id: _basicTools
            width: parent.width
            enabled: win._editable
            spacing: Style.dp(12)

            // Start from (S155; code still says quick
            // picks): the pick these values match is lit.
            Flow {
                objectName: "sensitivityStartFrom"
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.leftMargin: win._choicesX - win._indent
                spacing: Style.dp(8)
                Repeater {
                    model: ["Linear", "Gentle", "Very gentle", "Half speed"]
                    Button {
                        actionId: "sensitivity.pick"
                        required property string modelData
                        objectName: "sensitivity_" + win._which + "Pick_" + modelData.replace(" ", "_")
                        text: modelData
                        highlighted: (win._which === "precision"
                            ? _model.precisionPick : _model.normalPick) === modelData
                        onClicked: win.act("pick", {row: modelData})
                    }
                }
            }
            // None for either style; Center for Center,
            // Start and End for One end. A pick above
            // Linear turns None off (S155).
            RowLayout {
                spacing: 0
                Label {
                    Layout.preferredWidth: win._choicesX - win._indent
                    text: "Gentle at"
                    color: Style.fgMuted
                }
                RowLayout {
                    id: _gentleRow
                    objectName: "sensitivityGentleAt"
                    spacing: Style.dp(40)
                    Repeater {
                        model: [
                            { key: "none", text: "None", style: "" },
                            { key: "center", text: "Center", style: "center" },
                            { key: "start", text: "Start", style: "one-end" },
                            { key: "end", text: "End", style: "one-end" }
                        ]
                        SensitivityChoice {
                            required property var modelData
                            objectName: "sensitivityGentle" + modelData.text
                            visible: modelData.style === "" || modelData.style === _model.shape
                            text: modelData.text
                            checked: _model.gentle === modelData.key
                            actionId: "sensitivity.gentle.set"
                            onClicked: win.act("gentle.set", { at: modelData.key })
                        }
                    }
                }
            }
        }
    }

    SensitivityCurveEditor {
        win: _curveTools.win
        id: _typePart
        objectName: "sensitivityCurveEditorType"
        parts: "type"
        visible: !win._basicNow
        enabled: win._editable
        x: win._choicesX - win._indent
        width: Math.max(0, parent.width - x)
        height: item ? item.implicitHeight : 0
        editor: win._advancedEditor
    }
}
