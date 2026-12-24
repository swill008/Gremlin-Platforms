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

    property SplitAxisModel action

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        RowLayout {
            Label {
                text: "Split axis at"
            }

            FloatSpinBox {
                objectName: "splitAxisValue"
                minValue: -1.0
                maxValue: 1.0
                stepSize: 0.05
                decimals: Style.decimalsPrecise
                value: _root.action.splitValue

                onValueModified: (newValue) => {
                    _root.action.splitValue = newValue
                }
            }
        }

        FormPointsNote {
            line: "Lower and Upper are this box's two connection points: connect them on the chart."
        }
    }
}
