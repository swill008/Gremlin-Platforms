// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Save as Flow box (16 S178, S181; picture 10): Name (one line, 40 characters, required),
// Description, Level (Advanced at first), the line "Saved to ...", the note box, Cancel and
// Save. Every word comes from the editor's saveFlowForm() (made in Rust); this file lays it
// out. A modal message box (13 S117): while it is open the window declares message.save
// {name?, description?, level?} and message.cancel (S123), as TextInputDialog does for its
// OK. Save does not save by itself: it hands what was typed to FlowMakeFlows (saved), which
// asks the store and answers the name question (S183).
// Part of FlowMakeFlows.qml; names it uses are the window's.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style

Popup {
    id: _root
    objectName: "flowSaveAsFlow"

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    closePolicy: Popup.CloseOnEscape
    padding: Style.dp(14)
    width: Math.min(Style.dp(560), parent ? parent.width - Style.dp(40) : Style.dp(560))

    readonly property string popupKind: "message"
    property string _messageOwner: ""

    // saveFlowForm()'s answer: {name, reason, level, saved_to, note: [lines]}.
    property var form: ({})
    // What the user had typed, when the box shows again after Cancel on the name question
    // (C-Q7 a): {name, description, level}; null: start from `form`.
    property var typed: null

    // Save was chosen (by its button, Enter in Name, or message.save).
    signal saved(string name, string description, string level)

    readonly property string level: _simple.checked ? "simple" : "advanced"

    // Opens the box for `formJson` (saveFlowForm()'s text), with `again` (the typed values) when it
    // comes back after Cancel on the name question.
    function show(formJson, again) {
        var f = {}
        try {
            f = JSON.parse(String(formJson || "{}")) || {}
        } catch (e) {
            f = {}
        }
        form = f
        typed = again || null
        open()
    }

    function _name() {
        return _nameField.text.trim()
    }

    function _save() {
        if (_name().length === 0)
            return false
        var name = _name()
        var description = _description.text
        var level = _root.level
        close()
        saved(name, description, level)
        return true
    }

    function _setLevel(level) {
        if (String(level) === "simple")
            _simple.checked = true
        else
            _advanced.checked = true
    }

    function _declareActions() {
        var specs = [
            { id: "message.save", text: "Save",
              args: [ { name: "name", type: "string", required: false,
                        about: "The flow's name (one line, 40 characters), as typed into Name." },
                      { name: "description", type: "string", required: false,
                        about: "What the flow does, as typed into Description." },
                      { name: "level", type: "choice", required: false,
                        about: "Simple or Advanced.", choices: ["simple", "advanced"] } ],
              enabled: function(a) { return a && a.name !== undefined ? true : _saveButton.enabled },
              reason: function() { return "A flow needs a name." },
              run: function(a) {
                  if (a && a.name !== undefined)
                      _nameField.text = String(a.name)
                  if (a && a.description !== undefined)
                      _description.text = String(a.description)
                  if (a && a.level !== undefined)
                      _root._setLevel(a.level)
                  if (!_root._save())
                      return { error: "A flow needs a name.", code: "bad_args" }
              } },
            { id: "message.cancel", text: "Cancel", run: function() { _root.close() } }
        ]
        _messageOwner = Commands.defineMessage(_body.Window.window, specs)
    }

    onOpened: {
        var t = typed
        _nameField.text = t ? String(t.name) : String(form.name || "")
        _description.text = t ? String(t.description) : ""
        _setLevel(t ? t.level : String(form.level || "advanced"))
        _nameField.forceActiveFocus()
        _nameField.selectAll()
        _declareActions()
    }

    onClosed: {
        if (_messageOwner.length)
            Commands.removeOwner(_messageOwner)
        _messageOwner = ""
    }

    background: Rectangle {
        color: Style.background
        border.color: Style.accent
        border.width: Style.dp(1)
        radius: Style.dp(4)
    }

    contentItem: ColumnLayout {
        id: _body
        spacing: Style.dp(10)

        Label {
            text: "Save as Flow"
            font.bold: true
            font.pixelSize: Style.dp(15)
            color: Style.fgStrong
            Layout.fillWidth: true
        }

        GridLayout {
            columns: 2
            columnSpacing: Style.dp(14)
            rowSpacing: Style.dp(10)
            Layout.fillWidth: true

            Label { text: "Name"; color: Style.fg; Layout.alignment: Qt.AlignTop }
            JGTextField {
                id: _nameField
                objectName: "flowSaveName"
                property string noAction: "A field: set it with message.save's name argument."
                maximumLength: 40
                Layout.fillWidth: true
                Keys.onReturnPressed: _root._save()
                Keys.onEnterPressed: _root._save()
            }

            Label { text: "Description"; color: Style.fg; Layout.alignment: Qt.AlignTop }
            ScrollView {
                Layout.fillWidth: true
                Layout.preferredHeight: Style.dp(86)
                TextArea {
                    id: _description
                    objectName: "flowSaveDescription"
                    property string noAction: "A field: set it with message.save's description argument."
                    wrapMode: TextEdit.Wrap
                }
            }

            Label { text: "Level"; color: Style.fg }
            RowLayout {
                spacing: Style.dp(18)
                RadioButton {
                    id: _simple
                    objectName: "flowSaveSimple"
                    property string noAction: "Choose it with message.save's level argument."
                    text: "Simple"
                }
                RadioButton {
                    id: _advanced
                    objectName: "flowSaveAdvanced"
                    property string noAction: "Choose it with message.save's level argument."
                    text: "Advanced"
                    checked: true
                }
            }

            Label { text: "Saved to"; color: Style.fg }
            Label {
                objectName: "flowSaveSavedTo"
                text: String(_root.form.saved_to || "")
                color: Style.fgMuted
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
        }

        Rectangle {
            objectName: "flowSaveNote"
            visible: _noteText.text.length > 0
            color: Style.bgWell
            border.color: Style.line
            border.width: Style.dp(1)
            radius: Style.dp(3)
            Layout.fillWidth: true
            implicitHeight: _noteText.implicitHeight + Style.dp(16)
            Label {
                id: _noteText
                anchors.left: parent.left
                anchors.top: parent.top
                width: parent.width - Style.dp(16)
                anchors.margins: Style.dp(8)
                text: (_root.form.note || []).join("\n")
                color: Style.fgMuted
                wrapMode: Text.Wrap
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(8)
            Item { Layout.fillWidth: true }
            Button {
                id: _cancelButton
                actionId: "message.cancel"
                text: "Cancel"
                onClicked: _root.close()
            }
            Button {
                id: _saveButton
                actionId: "message.save"
                text: "Save"
                highlighted: true
                enabled: _nameField.text.trim().length > 0
                onClicked: _root._save()
            }
        }
    }
}
