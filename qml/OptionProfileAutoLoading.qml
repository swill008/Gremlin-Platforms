// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm
import QtQuick.Window
import Gremlin.Menus
import "window_actions.js" as WindowActions

Item {
    id: _root

    // A program path as the chooser writes it: backslashes (gripe 78).
    function backslashed(path) {
        return String(path).replace(/\//g, "\\")
    }

    // Removes row index; an entry with a profile or program asks first
    // (01 S140). Settings changes are in History.
    function askRemove(index, profile, program) {
        if (!profile && !program) {
            _model.removeEntry(index)
            return
        }
        var name = function(path) {
            var s = String(path)
            return s.substring(Math.max(s.lastIndexOf("/"), s.lastIndexOf("\\")) + 1)
        }
        var what = profile && program
            ? "Profile " + name(profile) + " won't load for " + name(program) + " anymore."
            : profile ? "Profile " + name(profile) + " is removed from the list."
            : "Program " + name(program) + " is removed from the list."
        Confirm.ask(_root, {
            title: "Remove auto-load entry?",
            text: what,
            undoable: true,
            action: "Remove Entry",
            onAccept: function() { _model.removeEntry(index) }
        })
    }

    // The Rust ProfileAutoLoadingModel (Gremlin.Backend); it lives as long as this row.

    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionAutoLoad" : ""
    readonly property var _runs: ({
        "options.autoLoad.new": function(a) { _model.newEntry() },
        "options.autoLoad.enable": function(a) {
            var e = _root._entry(a.row)
            e.isEnabled = !!a.on
            e.setEnabled(!!a.on)
        },
        "options.autoLoad.remove": function(a) {
            var e = _root._entry(a.row)
            _root.askRemove(e.entryIndex, e.profile, e.executable)
        },
        "options.autoLoad.chooseProgram": function(a) {
            var e = _root._entry(a.row)
            if (a.path) {
                e.setExecutable(String(a.path))
                return
            }
            _executableFileDialog.associatedField = e.executableField
            _executableFileDialog.open()
        },
        "options.autoLoad.chooseProfile": function(a) {
            var e = _root._entry(a.row)
            if (a.path) {
                e.setProfile(String(a.path))
                return
            }
            _profileFileDialog.associatedField = e.profileField
            _profileFileDialog.open()
        },
        "options.autoLoad.runningPrograms": function(a) {
            _executableSelectorDialog.associatedField = _root._entry(a.row).executableField
            _executableSelectorDialog.open()
        },
        "options.autoLoad.processOk": function(a) { _executableSelectorDialog.accept() },
        "options.autoLoad.processCancel": function(a) { _executableSelectorDialog.reject() },
        "options.autoLoad.pickProcess": function(a) {
            var model = _processListViee.model
            for (var i = 0; i < model.rowCount(); i++) {
                var shown = _root.backslashed(model.data(model.index(i, 0)))
                if (shown.toLowerCase() === String(a.row).toLowerCase()) {
                    _executableSelectorDialog.selectedIndex = i
                    _executableSelectorDialog.selectedValue = shown
                    return
                }
            }
            throw new Error("not_found: No running program called '" + a.row + "'.")
        }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "options.autoLoad.new", text: "New Entry",
                  run: _runs["options.autoLoad.new"] },
                { id: "options.autoLoad.enable", text: "Turn an entry on or off",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The entry's program path, its profile path, or #1, #2 ... by position.",
                           choices: function() { return _root._entryNames() } }, { name: "on", type: "bool", required: true,
                           about: "True to turn the entry on." }],
                  enabled: function(a) { return !!_root._entry(a.row) },
                  reason: function(a) { return "No entry called " + a.row + "." },
                  run: _runs["options.autoLoad.enable"] },
                { id: "options.autoLoad.remove", text: "Remove Entry",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The entry's program path, its profile path, or #1, #2 ... by position.",
                           choices: function() { return _root._entryNames() } }],
                  enabled: function(a) { return !!_root._entry(a.row) },
                  reason: function(a) { return "No entry called " + a.row + "." },
                  destructive: true, undoable: true,
                  run: _runs["options.autoLoad.remove"] },
                { id: "options.autoLoad.chooseProgram", text: "Choose program file",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The entry's program path, its profile path, or #1, #2 ... by position.",
                           choices: function() { return _root._entryNames() } }, { name: "path", type: "string", required: false,
                           about: "The program's path; without it the file picker opens." }],
                  enabled: function(a) { return !!_root._entry(a.row) },
                  reason: function(a) { return "No entry called " + a.row + "." },
                  run: _runs["options.autoLoad.chooseProgram"] },
                { id: "options.autoLoad.chooseProfile", text: "Choose profile file",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The entry's program path, its profile path, or #1, #2 ... by position.",
                           choices: function() { return _root._entryNames() } }, { name: "path", type: "string", required: false,
                           about: "The profile's path; without it the file picker opens." }],
                  enabled: function(a) { return !!_root._entry(a.row) },
                  reason: function(a) { return "No entry called " + a.row + "." },
                  run: _runs["options.autoLoad.chooseProfile"] },
                { id: "options.autoLoad.runningPrograms", text: "Running Programs",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The entry's program path, its profile path, or #1, #2 ... by position.",
                           choices: function() { return _root._entryNames() } }],
                  enabled: function(a) { return !!_root._entry(a.row) },
                  reason: function(a) { return "No entry called " + a.row + "." },
                  run: _runs["options.autoLoad.runningPrograms"] },
                { id: "options.autoLoad.pickProcess", text: "Pick a running program",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The running program's shown path." }],
                  run: _runs["options.autoLoad.pickProcess"] },
                { id: "options.autoLoad.processOk", text: "OK in the running programs list",
                  enabled: function() { return _executableSelectorDialog.opened },
                  reason: function() { return "The running programs list is not open." },
                  run: _runs["options.autoLoad.processOk"] },
                { id: "options.autoLoad.processCancel", text: "Cancel the running programs list",
                  enabled: function() { return _executableSelectorDialog.opened },
                  reason: function() { return "The running programs list is not open." },
                  run: _runs["options.autoLoad.processCancel"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    // The entry (an AutoLoadEntry) for a row name: its program or profile path
    // (any case), or "#N" by position; null when none.
    function _entry(row) {
        var n = String(row || "").toLowerCase()
        for (var i = 0; i < _entries.count; i++) {
            var e = _entries.itemAt(i)
            if (!e)
                continue
            if (n === "#" + (i + 1) || String(e.executable).toLowerCase() === n
                    || String(e.profile).toLowerCase() === n)
                return e
        }
        return null
    }
    // The name a row action uses for the entry at this position.
    function _rowName(i) {
        var e = _entries.itemAt(i)
        return e && (e.executable || e.profile) ? (e.executable || e.profile) : "#" + (i + 1)
    }
    function _entryNames() {
        var out = []
        for (var i = 0; i < _entries.count; i++) {
            var e = _entries.itemAt(i)
            out.push(e && (e.executable || e.profile) ? (e.executable || e.profile) : "#" + (i + 1))
        }
        return out
    }

    readonly property ProfileAutoLoadingModel _model: ProfileAutoLoadingModel {}

    // The choosers open in the last folder used (01 S143): profiles in the
    // profiles folder at first, programs anywhere.
    FilePicker {
        id: _profileFileDialog
        objectName: "autoLoadProfilePicker"

        property var associatedField

        kind: "profile"
        nameFilters: ["Profile files (*.xml)"]
        title: "Choose Profile"
        folder: backend.profilesFolderUrl()

        onPicked: (selected) => {
            associatedField.text =
                _profileFileDialog.localPath(selected)
        }
    }

    FilePicker {
        id: _executableFileDialog
        objectName: "autoLoadProgramPicker"

        property var associatedField

        kind: "other"
        nameFilters: ["Executable files (*.exe)"]
        title: "Choose Program"

        onPicked: (selected) => {
            associatedField.text =
                _executableFileDialog.localPath(selected)
        }
    }

    Dialog {
        id: _executableSelectorDialog

        property int selectedIndex: -1
        property string selectedValue: ""
        property var associatedField

        title: "Choose Program"
        modal: true

        // The program's own OK and Cancel (actions), not Qt's stock buttons.
        footer: RowLayout {
            Item { Layout.fillWidth: true }
            Button {
                objectName: "autoLoadProcessCancel"
                actionId: "options.autoLoad.processCancel"
                text: "Cancel"
                Layout.margins: Style.dp(8)
                onClicked: WindowActions.act(_root._own, _root._runs, "options.autoLoad.processCancel")
            }
            Button {
                objectName: "autoLoadProcessOk"
                actionId: "options.autoLoad.processOk"
                text: "OK"
                highlighted: true
                Layout.margins: Style.dp(8)
                onClicked: WindowActions.act(_root._own, _root._runs, "options.autoLoad.processOk")
            }
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: parent.width * 0.8
        height: parent.height * 0.8

        ColumnLayout {
            id: _dialogContent

            anchors.fill: parent

            JGListView {
                id: _processListViee

                Layout.fillWidth: true
                Layout.fillHeight: true

                spacing: Style.dp(5)

                // The Rust ProcessListModel (Gremlin.Backend).
                readonly property ProcessListModel _processes: ProcessListModel {}
                model: _processes

                delegate: Button {
                    actionId: "options.autoLoad.pickProcess"
                    width: ListView.view.width

                    contentItem: Label {
                        text: _root.backslashed(model.display)
                        horizontalAlignment: Text.AlignLeft
                    }

                    highlighted: index === _executableSelectorDialog.selectedIndex

                    onClicked: () => WindowActions.act(_root._own, _root._runs, "options.autoLoad.pickProcess",
                        { row: _root.backslashed(model.display) })
                }
            }
        }

        onAccepted: () => {
            if (selectedIndex != -1) {
                associatedField.text = selectedValue
            }
        }

        onAboutToShow: () => {
            _processListViee.model.refresh()
        }
    }

    implicitHeight: _content.implicitHeight
    implicitWidth: _content.implicitWidth

    ColumnLayout {
        id: _content
        anchors.fill: parent

        Repeater {
            id: _entries
            model: _model

            delegate: AutoLoadEntry {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignRight

                profile: model.profile
                executable: model.executable
                isEnabled: model.isEnabled
            }
        }

        Button {
            actionId: "options.autoLoad.new"
            Layout.alignment: Qt.AlignCenter

            text: "New Entry"

            onClicked: () => WindowActions.act(_root._own, _root._runs, "options.autoLoad.new")
        }
    }

    component AutoLoadEntry : Item {
        property alias profile: _profile.text
        property alias executable: _executable.text
        property alias isEnabled: _isEnabled.checked
        readonly property int entryIndex: index
        readonly property alias executableField: _executable
        readonly property alias profileField: _profile
        function setEnabled(on) { model.isEnabled = on }
        function setExecutable(path) { _executable.text = path }
        function setProfile(path) { _profile.text = path }

        implicitHeight: _item.implicitHeight

        ColumnLayout {
            id: _item

            anchors.fill: parent

            // The switch and the red remove button (01 S140; asks first when the
            // row holds anything), then one line per file: "Program" and "Profile"
            // (gripe 78).
            RowLayout {
                spacing: Style.dp(4)

                LayoutHorizontalSpacer {}

                Switch {
                    id: _isEnabled
                    actionId: "options.autoLoad.enable"

                    text: checked ? "On" : "Off"

                    onToggled: () => WindowActions.act(_root._own, _root._runs, "options.autoLoad.enable",
                        { row: _root._rowName(entryIndex), on: checked })
                }

                DangerButton {
                    objectName: "autoLoadRemove"
                    actionId: "options.autoLoad.remove"
                    horizontalPadding: Style.dp(4)
                    text: bsi.icons.remove
                    font.family: Style.iconFont
                    font.pixelSize: Style.dp(17)
                    ToolTip.visible: hovered
                    ToolTip.text: "Remove this entry"

                    onClicked: () => WindowActions.act(_root._own, _root._runs, "options.autoLoad.remove", { row: _root._rowName(entryIndex) })
                }
            }

            // Program path field with a button to enable editing, to support
            // usage of regular expressions.
            RowLayout {
                spacing: Style.dp(4)

                Label {
                    Layout.preferredWidth: Style.dp(64)
                    text: "Program"
                }

                JGTextField {
                    id: _executable

                    objectName: "autoLoadProgramField"
                    Layout.fillWidth: true

                    readOnly: true
                    onTextChanged: () => { model.executable = text }
                }

                Button {
                    objectName: "autoLoadProgramEdit"
                    noAction: "Only unlocks the program field for typing; the setting changes when the text does."
                    text: bsi.icons.edit
                    font.family: Style.iconFont

                    checkable: true

                    onToggled: () => { _executable.readOnly = !checked }
                }

                Button {
                    objectName: "autoLoadProgramChoose"
                    actionId: "options.autoLoad.chooseProgram"
                    horizontalPadding: Style.dp(4)
                    text: "Choose File\u2026"
                    onClicked: () => WindowActions.act(_root._own, _root._runs, "options.autoLoad.chooseProgram", { row: _root._rowName(entryIndex) })
                }

                Button {
                    objectName: "autoLoadProgramRunning"
                    actionId: "options.autoLoad.runningPrograms"
                    horizontalPadding: Style.dp(4)
                    text: "Running Programs\u2026"

                    onClicked: () => WindowActions.act(_root._own, _root._runs, "options.autoLoad.runningPrograms", { row: _root._rowName(entryIndex) })
                }
            }

            RowLayout {
                spacing: Style.dp(4)

                Label {
                    Layout.preferredWidth: Style.dp(64)
                    text: "Profile"
                }

                JGTextField {
                    id: _profile

                    objectName: "autoLoadProfileField"
                    Layout.fillWidth: true

                    readOnly: true
                    onTextChanged: () => { model.profile = text }
                }

                Button {
                    objectName: "autoLoadProfileChoose"
                    actionId: "options.autoLoad.chooseProfile"
                    horizontalPadding: Style.dp(4)
                    text: "Choose File\u2026"
                    onClicked: () => WindowActions.act(_root._own, _root._runs, "options.autoLoad.chooseProfile", { row: _root._rowName(entryIndex) })
                }
            }

            LayoutVerticalSpacer {
                Layout.preferredHeight: Style.dp(10)
            }
        }
    }
}
