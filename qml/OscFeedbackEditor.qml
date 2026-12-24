// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import "control_menu.js" as ControlMenu

// One Feedback row's editor, the content of the OSC page's Feedback form
// (OscFeedbackForm.qml, 09 S153, S155, S198): source, target, address,
// Min/Max, type, off/on values and where the row is shown. It edits the
// model's draft (OscLayoutModel.feedbackEditor); the form's OK writes it as
// one step on the one Undo list (09 S131, S198). Stays editable while a
// profile runs. A row that names several copies of a box (16 S311) shows the
// first copy's box and "(+n copies)"; picking another action replaces the
// list with that one box.
Item {
    id: _root
    objectName: "oscFeedbackEditor"

    property var layout: null
    readonly property var draft: layout ? layout.feedbackEditor : ({})
    readonly property var choices: draft && draft.choices ? draft.choices : ({})
    readonly property string kind: draft && draft.kind ? String(draft.kind) : ""

    // The action list (13 S119): this part's actions, declared under the
    // window's token (the window sets `_actions`); gone when it unloads.
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_root.Window.window, "osc.feedbackEditor", [
            { id: "osc.feedbackEditor.enable", text: "Send this feedback", page: "osc",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return !!draft.enabled },
              run: function(a) { _set("enabled", !!a.on) } }
        ])
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onCompleted: _declareActions()
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    implicitHeight: _column.implicitHeight

    function _set(name, value) {
        if (layout)
            layout.setFeedbackField(name, value)
    }

    // A picker for one draft field; choices are {value, text}.
    component FieldPicker: ComboBox {
        property string field: ""
        property var saved
        textRole: "text"
        valueRole: "value"
        function _sync() { currentIndex = indexOfValue(saved) }
        Component.onCompleted: _sync()
        onSavedChanged: _sync()
        onModelChanged: _sync()
        // Picking the box already shown changes nothing (a row of copies keeps its list:
        // 16 S311, only another action replaces it).
        onActivated: if (currentValue !== saved) _root._set(field, currentValue)
    }

    // A text box for one draft field, sent when typing ends.
    component FieldText: JGTextField {
        property string field: ""
        property string saved: ""
        text: saved
        selectByMouse: true
        onEditingFinished: if (text !== saved) _root._set(field, text)
    }

    ColumnLayout {
        id: _column
        anchors { left: parent.left; right: parent.right; top: parent.top }
        spacing: Style.dp(8)

        Label {
            objectName: "oscFeedbackNote"
            visible: !!_root.draft.note
            text: _root.draft.note || ""
            color: Style.warn
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        CheckBox {
            actionId: "osc.feedbackEditor.enable"
            objectName: "oscFeedbackOn"
            text: "Send this feedback"
            checked: !!_root.draft.enabled
            onClicked: _root._set("enabled", checked)
        }

        GridLayout {
            columns: 2
            columnSpacing: Style.dp(8)
            rowSpacing: Style.dp(6)
            Layout.fillWidth: true

            Label { text: "Source"; color: Style.fgSoft }
            RowLayout {
                spacing: Style.dp(6)
                Layout.fillWidth: true
                FieldPicker {
                    objectName: "oscFeedbackKind"
                    field: "kind"
                    saved: _root.kind
                    model: _root.choices.kinds || []
                    Layout.preferredWidth: Style.dp(190)
                }
                FieldPicker {
                    objectName: "oscFeedbackVjoy"
                    visible: _root.kind === "vjoy_button" || _root.kind === "vjoy_axis"
                    field: "device"
                    saved: _root.draft.device
                    model: _root.choices.vjoy || []
                    Layout.preferredWidth: Style.dp(100)
                }
                FieldText {
                    objectName: "oscFeedbackNumber"
                    visible: _root.kind === "vjoy_button" || _root.kind === "vjoy_axis"
                    field: "input"
                    saved: _root.draft.input !== undefined ? String(_root.draft.input) : ""
                    placeholderText: _root.kind === "vjoy_axis" ? "Axis" : "Button"
                    inputMethodHints: Qt.ImhDigitsOnly
                    Layout.preferredWidth: Style.dp(70)
                }
                FieldPicker {
                    objectName: "oscFeedbackLogical"
                    visible: _root.kind === "logical"
                    field: "input"
                    saved: _root.draft.input
                    model: _root.choices.logical || []
                    displayText: currentIndex < 0 ? "Pick a control" : currentText
                    Layout.fillWidth: true
                }
                FieldPicker {
                    objectName: "oscFeedbackOsc"
                    visible: _root.kind === "osc_input"
                    field: "input"
                    saved: _root.draft.input
                    model: _root.choices.osc || []
                    displayText: currentIndex < 0 ? "Pick an OSC input" : currentText
                    Layout.fillWidth: true
                }
                FieldPicker {
                    objectName: "oscFeedbackAction"
                    visible: _root.kind === "action_state"
                    field: "action"
                    saved: _root.draft.action
                    model: _root.choices.actions || []
                    displayText: currentIndex < 0
                        ? (count > 0 ? "Pick an action" : "No Smart Toggle or Tempo in this profile")
                        : currentText
                    Layout.fillWidth: true
                }
                Label {
                    objectName: "oscFeedbackCopies"
                    visible: _root.kind === "action_state" && copies > 0
                    readonly property int copies: _root.draft && _root.draft.copies ? Number(_root.draft.copies) : 0
                    text: copies === 1 ? "(+1 copy)" : "(+" + copies + " copies)"
                    color: Style.fgSoft
                }
                Item {
                    visible: _root.kind === "mode" || _root.kind === "paused"
                    Layout.fillWidth: true
                }
            }

            Label { text: "Send to"; color: Style.fgSoft }
            RowLayout {
                spacing: Style.dp(6)
                Layout.fillWidth: true
                FieldPicker {
                    objectName: "oscFeedbackTarget"
                    field: "target"
                    saved: _root.draft.target
                    model: _root.choices.targets || []
                    Layout.preferredWidth: Style.dp(190)
                }
                Label { text: "Type"; color: Style.fgSoft }
                FieldPicker {
                    objectName: "oscFeedbackType"
                    field: "type"
                    saved: _root.draft.type
                    model: _root.choices.types || []
                    Layout.preferredWidth: Style.dp(120)
                }
                Item { Layout.fillWidth: true }
            }

            Label { text: "Address"; color: Style.fgSoft }
            FieldText {
                objectName: "oscFeedbackAddress"
                field: "address"
                saved: _root.draft.address || ""
                placeholderText: "/address"
                Layout.fillWidth: true
            }

            Label { text: "Min"; color: Style.fgSoft }
            RowLayout {
                spacing: Style.dp(6)
                FieldText {
                    objectName: "oscFeedbackMin"
                    field: "min"
                    saved: _root.draft.min || ""
                    Layout.preferredWidth: Style.dp(70)
                }
                Label { text: "Max"; color: Style.fgSoft }
                FieldText {
                    objectName: "oscFeedbackMax"
                    field: "max"
                    saved: _root.draft.max || ""
                    Layout.preferredWidth: Style.dp(70)
                }
            }

            Label { text: "Off"; color: Style.fgSoft }
            RowLayout {
                spacing: Style.dp(6)
                FieldText {
                    objectName: "oscFeedbackOff"
                    field: "offValue"
                    saved: _root.draft.offValue || ""
                    placeholderText: "Off value"
                    Layout.preferredWidth: Style.dp(110)
                }
                Label { text: "On"; color: Style.fgSoft }
                FieldText {
                    objectName: "oscFeedbackOnValue"
                    field: "onValue"
                    saved: _root.draft.onValue || ""
                    placeholderText: "On value"
                    Layout.preferredWidth: Style.dp(110)
                }
            }

            Item { implicitWidth: 1 }
            Label {
                text: "For an on/off source, the program sends Off and On instead of Min and Max. A color (#rrggbb) sent to a key color goes out as three numbers: r g b."
                font.pixelSize: Style.dp(11)
                color: Style.fgMuted
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }

            Label { text: "Show under this input"; color: Style.fgSoft }
            FieldPicker {
                objectName: "oscFeedbackShowUnder"
                field: "showUnder"
                saved: _root.draft.showUnder || ""
                model: _root.choices.showUnder || []
                Layout.fillWidth: true
            }
        }

        Label {
            objectName: "oscFeedbackError"
            visible: !!_root.draft.error
            text: _root.draft.error || ""
            color: Style.dangerText
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
    }
}
