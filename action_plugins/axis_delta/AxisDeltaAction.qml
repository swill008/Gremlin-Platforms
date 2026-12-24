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

Item {
    id: _root

    property AxisDeltaModel action

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // +-------------------------------------------------------------------
        // | Threshold configuration
        // +-------------------------------------------------------------------
        RowLayout {
            Label {
                text: "Change threshold"
            }

            FloatSpinBox {
                objectName: "axisDeltaThreshold"
                minValue: 0.0001
                maxValue: 2.0
                stepSize: 0.05
                decimals: Style.decimalsPrecise
                value: _root.action.changeThreshold

                onValueModified: (newValue) => {
                    _root.action.changeThreshold = newValue
                }
            }

            LayoutHorizontalSpacer {}
        }

        FormPointsNote {
            line: "Positive and Negative are this box's two connection points: connect them on the chart."
        }
    }
}
