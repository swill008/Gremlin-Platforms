// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Profile
import Gremlin.Style

// The settings of the control box in the Binding Flow Editor (16 S85; 05 S43, S193): Treat as,
// the virtual button of an axis or a hat treated as a button, and the Note. The model holds the
// edits until the dialog's OK (it writes them in one Undo step); Cancel drops them. OK and Cancel
// belong to the dialog's frame (FlowBoxSettings.qml), not to this item.
Item {
    id: _root

    // The control box's binding model (`editor.controlBoxModel()`).
    property InputItemBindingModel inputBinding

    implicitWidth: _layout.implicitWidth
    implicitHeight: _layout.implicitHeight

    ColumnLayout {
        id: _layout

        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(8)

        // Treat as: a button or a key has no choice, so the row is not shown.
        InputBehavior {
            id: _behavior

            visible: hasChoice
            Layout.preferredWidth: visible ? implicitWidth : 0
            Layout.maximumWidth: visible ? implicitWidth : 0
            inputBinding: _root.inputBinding
        }

        // UI for an axis behaving like a button.
        Loader {
            active: _root.inputBinding
                && _root.inputBinding.behavior == "button"
                && _root.inputBinding.inputType == "axis"
            visible: active

            sourceComponent: RowLayout {
                Label {
                    Layout.leftMargin: Style.dp(20)

                    text: "Activate between"
                }
                NumericalRangeSlider {
                    objectName: "bindingActivateBetween"
                    from: -1.0
                    to: 1.0
                    firstValue: _root.inputBinding.virtualButton.lowerLimit
                    secondValue: _root.inputBinding.virtualButton.upperLimit
                    stepSize: 0.1
                    decimals: 3

                    onFirstEdited: (value) => {
                        _root.inputBinding.virtualButton.lowerLimit = value
                    }
                    onSecondEdited: (value) => {
                        _root.inputBinding.virtualButton.upperLimit = value
                    }
                }
                Label {
                    text: "when entered from"
                }
                ComboBox {
                    objectName: "bindingEnteredFrom"
                    model: ["Anywhere", "Above", "Below"]

                    // Select the correct entry.
                    Component.onCompleted: () => {
                        currentIndex = find(
                            _root.inputBinding.virtualButton.direction,
                            Qt.MatchFixedString
                        )
                    }

                    onActivated: () => {
                        _root.inputBinding.virtualButton.direction = currentText
                    }
                }
            }
        }

        // UI for a hat behaving like a button.
        Loader {
            active: _root.inputBinding
                && _root.inputBinding.behavior == "button"
                && _root.inputBinding.inputType == "hat"
            visible: active

            sourceComponent: RowLayout {
                Label {
                    Layout.leftMargin: Style.dp(20)

                    text: "Activate on"
                }
                HatDirectionSelector {
                    virtualButton: _root.inputBinding.virtualButton
                }
            }
        }

        // The Note (glossary: "Note"; 05 S43).
        JGTextField {
            id: _note
            objectName: "bindingNote"

            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(20)
            placeholderText: "Note"
            text: _root.inputBinding ? _root.inputBinding.note : ""

            onTextEdited: () => {
                _root.inputBinding.note = text
            }
        }
    }
}
