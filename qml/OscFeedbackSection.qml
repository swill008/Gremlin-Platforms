// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Config
import Gremlin.Style
import Gremlin.UI
import "control_menu.js" as ControlMenu


// OSC's Module Setup "Feedback" section (D-09-OSC-FEEDBACK): what Gremlin
// sends back to OSC devices. Each change is checked and written to OSC's
// file at once. It is the Feedback tab's body in OSC Setup (OscSetupTabs).
// The rows are listed read-only here; they are added and edited on the OSC
// page (09 S154). Only the Custom variable template stays (S120).
// It sits straight on its tab's card, as the other tabs do (osc_style.md):
// no card of its own inside it.
Item {
    id: _root
    objectName: "oscFeedbackSection"
    implicitWidth: _column.implicitWidth
    implicitHeight: _column.implicitHeight

    readonly property OscFeedbackModel model: _model

    // The text of a {value, text} choice.
    function _choiceText(choices, value) {
        for (var i = 0; choices && i < choices.length; i++)
            if (choices[i].value === value)
                return choices[i].text
        return String(value || "")
    }

    // "Edit on the OSC page": the main window shows the OSC page.
    function openOscPage() {
        if (typeof signal !== "undefined" && signal && signal.openOscPage) {
            signal.openOscPage()
            return true
        }
        return false
    }

    // A box still being typed in when the window closes is saved too.
    function commit() {
        _syncAddress.save()
        _rate.save()
    }
    // The action list (13 S119): this part's actions, declared under the
    // window's token (the window sets `_actions`); gone when it unloads.
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_root.Window.window, "moduleSetup.osc.feedback", [
            { id: "moduleSetup.osc.feedback.enable", text: "Send feedback to OSC devices", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return !!_model.feedbackEnabled },
              run: function(a) { _model.setSetting("feedback_enabled", !!a.on) } },
            { id: "moduleSetup.osc.feedback.resendRun", text: "Run start", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return !!_model.resendRun },
              run: function(a) { _model.setSetting("resend_run", !!a.on) } },
            { id: "moduleSetup.osc.feedback.resendMode", text: "Mode change", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return !!_model.resendMode },
              run: function(a) { _model.setSetting("resend_mode", !!a.on) } },
            { id: "moduleSetup.osc.feedback.resendProfile", text: "Profile switch", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return !!_model.resendProfile },
              run: function(a) { _model.setSetting("resend_profile", !!a.on) } },
            { id: "moduleSetup.osc.feedback.syncEnabled", text: "Send everything again when a message comes to", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return !!_model.syncEnabled },
              run: function(a) { _model.setSetting("sync_enabled", !!a.on) } },
            { id: "moduleSetup.osc.feedback.editOnPage", text: "Edit on the OSC page", page: "moduleSetup",
              run: function() { openOscPage() } },
            { id: "moduleSetup.osc.feedback.companionVariable", text: "Companion custom variable…", page: "moduleSetup",
              run: function() { _template.ask("companion_variable") } },
            { id: "moduleSetup.osc.feedback.templateAdd", text: "Add Row", page: "moduleSetup",
              args: [{ name: "name", type: "string", required: false, about: "The variable's name (else the box's text)." }],
              enabled: function() { return _template.opened },
              reason: function() { return "The Companion custom variable box is not open." },
              run: function(a) {
                  if (a.name !== undefined)
                      _varName.text = String(a.name)
                  _template.add()
              } },
            { id: "moduleSetup.osc.feedback.templateCancel", text: "Cancel", page: "moduleSetup",
              enabled: function() { return _template.opened },
              reason: function() { return "The Companion custom variable box is not open." },
              run: function() { _template.close() } }
        ])
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onCompleted: _declareActions()
    Component.onDestruction: {
        ControlMenu.undeclare(_actionOwner)
        commit()
    }

    // The Rust OscFeedbackModel (Gremlin.Backend); lives as long as this section.
    readonly property OscFeedbackModel _model: OscFeedbackModel {}
    Connections {
        target: _model
        function onMessageChanged() {
            if (_model.message.length)
                _message.show(_model.message, true)
            else
                _message.clear()
        }
    }

    component SettingField: TextField {
        id: _field
        property string key: ""
        property string saved: ""
        // Set in code, not bound: typing would break a binding anyway.
        Component.onCompleted: text = saved
        selectByMouse: true
        function save() {
            if (text !== saved)
                _model.setSetting(key, text)
        }
        onEditingFinished: save()
        onSavedChanged: text = saved
    }

    // The Custom variable template (S120): asks the variable's name, then
    // adds a row that sends the current mode's name to it.
    Dialog {
        id: _template
        objectName: "oscFeedbackTemplateDialog"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        title: "Companion custom variable"

        function ask(which) {
            _varName.text = "gremlin_mode"
            open()
        }

        function add() {
            var said = _model.addTemplateRow("companion_variable", { name: _varName.text })
            if (_model.message.length)
                return   // refused: the message line says why; the dialog stays
            close()
            if (said.length)
                _message.show(said, false)
        }

        ColumnLayout {
            spacing: Style.dp(10)

            RowLayout {
                spacing: Style.dp(6)
                Label { text: "Variable name"; color: Style.fgSoft }
                JGTextField {
                    id: _varName
                    objectName: "oscTemplateVariable"
                    selectByMouse: true
                    Layout.preferredWidth: Style.dp(180)
                }
            }
            Label {
                text: "Create the custom variable in Companion first, then come back here."
                font.pixelSize: Style.dp(11)
                color: Style.fgMuted
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Style.dp(8)
                Item { Layout.fillWidth: true }
                Button {
                    actionId: "moduleSetup.osc.feedback.templateAdd"
                    objectName: "oscTemplateAdd"
                    text: "Add Row"
                    highlighted: true
                    onClicked: _template.add()
                }
                Button {
                    actionId: "moduleSetup.osc.feedback.templateCancel"
                    text: "Cancel"
                    onClicked: _template.close()
                }
            }
        }
    }

    ColumnLayout {
        id: _column
        anchors { left: parent.left; right: parent.right; top: parent.top }
        spacing: Style.dp(6)

        SectionHeading {
            text: "Feedback"
            Layout.fillWidth: true
        }

        CheckBox {
            actionId: "moduleSetup.osc.feedback.enable"
            objectName: "oscFeedbackEnabled"
            text: "Send feedback to OSC devices"
            checked: _model.feedbackEnabled
            onClicked: _model.setSetting("feedback_enabled", checked)
        }

        RowLayout {
            spacing: Style.dp(8)
            Label { text: "Send everything again at:" }
            CheckBox {
                actionId: "moduleSetup.osc.feedback.resendRun"
                objectName: "oscFeedbackResendRun"
                text: "Run start"
                checked: _model.resendRun
                onClicked: _model.setSetting("resend_run", checked)
            }
            CheckBox {
                actionId: "moduleSetup.osc.feedback.resendMode"
                objectName: "oscFeedbackResendMode"
                text: "Mode change"
                checked: _model.resendMode
                onClicked: _model.setSetting("resend_mode", checked)
            }
            CheckBox {
                actionId: "moduleSetup.osc.feedback.resendProfile"
                objectName: "oscFeedbackResendProfile"
                text: "Profile switch"
                checked: _model.resendProfile
                onClicked: _model.setSetting("resend_profile", checked)
            }
        }

        RowLayout {
            spacing: Style.dp(8)
            Layout.fillWidth: true
            CheckBox {
                actionId: "moduleSetup.osc.feedback.syncEnabled"
                objectName: "oscFeedbackSyncEnabled"
                text: "Send everything again when a message comes to"
                checked: _model.syncEnabled
                onClicked: _model.setSetting("sync_enabled", checked)
            }
            SettingField {
                id: _syncAddress
                objectName: "oscFeedbackSyncAddress"
                key: "sync_address"
                saved: _model.syncAddress
                enabled: _model.syncEnabled
                Layout.fillWidth: true
            }
        }

        RowLayout {
            spacing: Style.dp(8)
            Label { text: "At most" }
            SettingField {
                id: _rate
                objectName: "oscFeedbackRate"
                key: "feedback_rate"
                saved: _model.feedbackRate
                Layout.preferredWidth: Style.dp(70)
                inputMethodHints: Qt.ImhDigitsOnly
            }
            Label { text: "messages per second per address" }
        }

        // The rows, read-only (09 S154): they are added and edited on the
        // OSC page, under their inputs.
        Label {
            objectName: "oscFeedbackNone"
            visible: _rows.count === 0
            text: "No feedback rows yet. To add one, go to the OSC page, right-click an input and choose Add Feedback."
            color: Style.fgMuted
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        ColumnLayout {
            objectName: "oscFeedbackRows"
            visible: _rows.count > 0
            spacing: Style.dp(2)
            Layout.fillWidth: true

            Repeater {
                id: _rows
                model: _model.rows

                delegate: RowLayout {
                    objectName: "oscFeedbackRow"
                    required property var modelData
                    spacing: Style.dp(8)
                    Layout.fillWidth: true
                    Label {
                        text: parent.modelData.enabled ? "On" : "Off"
                        color: parent.modelData.enabled ? Style.okText : Style.fgMuted
                        Layout.preferredWidth: Style.dp(28)
                    }
                    Label {
                        text: parent.modelData.address
                        color: Style.fg
                        font.bold: true
                    }
                    Label {
                        text: _root._choiceText(_model.kindChoices, parent.modelData.kind)
                              + " → " + _root._choiceText(_model.targetChoices, parent.modelData.target)
                        color: Style.fgMuted
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
            }
        }

        RowLayout {
            spacing: Style.dp(8)
            Button {
                actionId: "moduleSetup.osc.feedback.editOnPage"
                objectName: "oscFeedbackEditOnPage"
                text: "Edit on the OSC page"
                onClicked: _root.openOscPage()
            }
            Button {
                actionId: "moduleSetup.osc.feedback.companionVariable"
                objectName: "oscAddCompanionVariable"
                text: "Companion custom variable…"
                onClicked: _template.ask("companion_variable")
                PointerTip {
                    text: "Adds a row that sends the current mode's name to a Companion custom variable."
                    show: parent.hovered
                }
            }
        }

        MessageLine {
            id: _message
            objectName: "oscFeedbackMessage"
            Layout.fillWidth: true
        }
    }
}
