// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Compact as Compact
import Gremlin.Style


Item {
    property var comparator : null
    // Prefix of the value boxes' objectNames (13 S129); the caller makes it unique per condition.
    property string namePrefix: "comparator"
    // Stick-button and key tests also offer Toggled on (05 S161).
    property bool canSwitch : false

    implicitWidth: _content.implicitWidth
    implicitHeight: _content.implicitHeight

    RowLayout {
        id: _content

        Loader {
            active: comparator && comparator.typeName === "pressed"

            Layout.preferredWidth: active ? implicitWidth : 0

            sourceComponent: RowLayout {
                Compact.ButtonStateSelector {
                    visible: !canSwitch
                    isPressed: comparator.isPressed
                    onStateModified: (isPressed) => {
                        comparator.isPressed = isPressed
                    }
                }

                // Press / Release as before, or the program's on/off for
                // the button or key (Switched on, 02 S41a).
                Compact.ComboBox {
                    objectName: "comparatorTestSelector"
                    visible: canSwitch
                    model: ["Press", "Release", "Toggled on"]
                    currentIndex: comparator.test === "switched"
                        ? 2 : (comparator.isPressed ? 0 : 1)
                    onActivated: (index) => {
                        if (index === 2) {
                            comparator.test = "switched"
                        } else {
                            comparator.test = "pressed"
                            comparator.isPressed = index === 0
                        }
                    }
                }
            }
        }

        Loader {
            active: comparator && comparator.typeName === "range"

            Layout.preferredWidth: active ? implicitWidth : 0

            sourceComponent: RowLayout {
                Label { text: "between" }

                Compact.FloatSpinBox {
                    objectName: namePrefix + "Lower"
                    id: _lower

                    minValue: -1.0
                    maxValue: _upper.value
                    stepSize: 0.05
                    decimals: Style.decimalsPrecise
                    value: active ? comparator.lowerLimit : 0.0

                    onValueModified: (newValue) => {
                        comparator.lowerLimit = newValue
                    }
                }

                Label { text: "and" }

                Compact.FloatSpinBox {
                    objectName: namePrefix + "Upper"
                    id: _upper

                    minValue: _lower.value
                    maxValue: 1.0
                    stepSize: 0.05
                    decimals: Style.decimalsPrecise
                    value: active ? comparator.upperLimit : 0.0

                    onValueModified: (newValue) => {
                        comparator.upperLimit = newValue
                    }
                }
            }
        }

        Loader {
            active: comparator && comparator.typeName === "direction"

            Layout.preferredWidth: active ? implicitWidth : 0

            sourceComponent: RowLayout {
                Compact.HatDirectionSelectorV2 {
                    directions: active ? comparator.model : null
                }
            }
        }
    }
}