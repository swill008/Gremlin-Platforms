// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import QtQuick.Controls.Universal as U

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Profile
import Gremlin.Style
import "../../qml"


Item {
    id: _root

    property SmartToggleModel action

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // Wraps onto two lines when the pane is narrow.
        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(10)

            RowLayout {
                Label {
                    text: "Hold time (sec)"
                }
                FloatSpinBox {
                    objectName: "smartToggleDelay"
                    minValue: 0
                    maxValue: 10
                    value: _root.action.delay
                    stepSize: 0.05

                    onValueModified: (newValue) => {
                        _root.action.delay = newValue
                    }
                }
            }
        }

        FormPointsNote {
            line: "This box has one connection point: connect it on the chart."
        }
    }
}
