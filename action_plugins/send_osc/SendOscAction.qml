// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds

// Send OSC (D-09-OSC-OUTPUT): target, address, the values sent and the
// range "Input value" is scaled to.
Item {
    id: _root

    property SendOscModel action

    readonly property var typeKeys: ["auto", "int", "float", "bool", "text"]
    readonly property var typeNames: ["Auto", "Int", "Float", "Bool", "Text"]

    // Min and Max scale only an "Input value"; with every value Fixed they do nothing.
    readonly property bool sendsInput: {
        let values = action ? action.values : []
        for (let i = 0; i < values.length; i++) {
            if (values[i].source === "input") {
                return true
            }
        }
        return false
    }

    Component.onCompleted: ActionKinds.attach(_root, "sendOsc", [
        ActionKinds.press("editor.sendOsc.add.value", "Add Value",
            function(n, a) { n.action.addValue() }),
        ActionKinds.press("editor.sendOsc.remove.value", "Remove",
            function(n, a) { n.action.removeValue(a.row - 1) },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The value's number, counting from 1." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "sendOsc")

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        RowLayout {
            Layout.fillWidth: true

            Label {
                Layout.preferredWidth: Style.dp(80)
                text: "Target"
            }

            ComboBox {
                id: _target
                objectName: "sendOscTarget"

                Layout.fillWidth: true
                // Never narrower than the shown "⚠ <name>".
                Layout.minimumWidth: Math.max(Style.dp(200), cantSend
                    ? contentItem.contentWidth + contentItem.leftPadding
                      + contentItem.rightPadding + leftPadding + rightPadding : 0)

                model: _root.action ? _root.action.targetChoices : []
                textRole: "name"
                valueRole: "id"
                currentIndex: {
                    if (!_root.action) {
                        return -1
                    }
                    let choices = _root.action.targetChoices
                    for (let i = 0; i < choices.length; i++) {
                        if (choices[i].id === _root.action.target) {
                            return i
                        }
                    }
                    return -1
                }

                onActivated: (index) => {
                    _root.action.target = model[index].id
                }

                // A target that can't be sent to: "⚠ <name>" in red with
                // why as the tooltip (D-05-CANT-SEND-ALL).
                readonly property bool cantSend: !!_root.action && _root.action.cantSendText !== ""
                displayText: cantSend ? "⚠ " + currentText : currentText

                Component.onCompleted: {
                    if (contentItem && contentItem.color !== undefined) {
                        const box = _target
                        contentItem.color = Qt.binding(() =>
                            box.cantSend ? Style.danger
                            : !box.enabled ? box.U.Universal.chromeDisabledLowColor
                            : box.U.Universal.foreground)
                    }
                }

                HoverHandler { id: _targetHover }
                WrappingTooltip {
                    text: _root.action ? _root.action.cantSendText : ""
                    visible: _target.cantSend && _targetHover.hovered
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true

            Label {
                Layout.preferredWidth: Style.dp(80)
                text: "Address"
            }

            JGTextField {
                id: _address
                objectName: "sendOscAddress"

                Layout.fillWidth: true

                text: _root.action ? _root.action.address : ""
                placeholderText: "/fader/1"
                selectByMouse: true

                onTextChanged: () => {
                    if (_root.action && _root.action.address !== text) {
                        _root.action.address = text
                    }
                }
            }
        }

        // Why the address can't be sent to (S149: never a pattern).
        Label {
            objectName: "sendOscAddressError"

            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(80)

            visible: text !== "" && _address.text !== ""
            text: _root.action ? _root.action.addressError : ""
            color: Style.warn
            wrapMode: Text.WordWrap
        }

        Label {
            text: "Values"
        }

        Repeater {
            model: _root.action ? _root.action.values : []

            delegate: RowLayout {
                id: _row

                required property int index
                required property var modelData

                Layout.fillWidth: true

                ComboBox {
                    objectName: "sendOscValueSource_" + _row.index
                    Layout.preferredWidth: Style.dp(130)

                    model: ["Fixed", "Input value"]
                    currentIndex: _row.modelData.source === "input" ? 1 : 0

                    onActivated: (choice) => {
                        _root.action.setValueField(
                            _row.index, "source", choice === 1 ? "input" : "fixed"
                        )
                    }
                }

                JGTextField {
                    objectName: "sendOscValue_" + _row.index
                    Layout.fillWidth: true

                    visible: _row.modelData.source !== "input"
                    text: _row.modelData.value
                    selectByMouse: true

                    onEditingFinished: () => {
                        if (text !== _row.modelData.value) {
                            _root.action.setValueField(_row.index, "value", text)
                        }
                    }
                }

                LayoutHorizontalSpacer {
                    visible: _row.modelData.source === "input"
                }

                ComboBox {
                    objectName: "sendOscValueType_" + _row.index
                    Layout.preferredWidth: Style.dp(90)

                    model: _root.typeNames
                    currentIndex: Math.max(
                        0, _root.typeKeys.indexOf(_row.modelData.type)
                    )

                    onActivated: (choice) => {
                        _root.action.setValueField(
                            _row.index, "type", _root.typeKeys[choice]
                        )
                    }
                }

                IconButton {
                    text: bsi.icons.remove

                    actionId: "editor.sendOsc.remove.value"
                    onClicked: () => ActionKinds.run(_root, actionId, {row: _row.index + 1})
                }
            }
        }

        // Add Value, then the input range (Min, Max); each wraps onto the
        // next line in a narrow pane.
        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(10)

            Button {
                objectName: "sendOscAddValue"
                text: "Add Value"
                actionId: "editor.sendOsc.add.value"
                onClicked: () => ActionKinds.run(_root, actionId)
            }

            RowLayout {
                visible: _root.sendsInput

                Label {
                    text: "Min:"
                }

                FloatSpinBox {
                    objectName: "sendOscInputMin"
                    minValue: -100000
                    maxValue: 100000
                    stepSize: 0.1
                    value: _root.action ? _root.action.inputMin : 0

                    onValueModified: (newValue) => {
                        _root.action.inputMin = newValue
                    }
                }
            }

            RowLayout {
                visible: _root.sendsInput

                Label {
                    text: "Max:"
                }

                FloatSpinBox {
                    objectName: "sendOscInputMax"
                    minValue: -100000
                    maxValue: 100000
                    stepSize: 0.1
                    value: _root.action ? _root.action.inputMax : 1

                    onValueModified: (newValue) => {
                        _root.action.inputMax = newValue
                    }
                }
            }
        }
    }
}
