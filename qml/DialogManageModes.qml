// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Profile
import Gremlin.Menus as Menus
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm
import "control_menu.js" as ControlMenu

ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _root

    // Opens at the size it was left at (capped to the screen).
    ToolWindowMemory {
        host: _root
        name: "manageModes"
        defaultWidth: _root.minimumWidth
        defaultHeight: _root.minimumHeight
    }

    EscapeCloses { host: _root }

    // Undo and Redo, the rules of the two buttons (04 S46a). A name being typed
    // keeps its own Ctrl+Z. On Windows StandardKey.Redo is Ctrl+Y and
    // Ctrl+Shift+Z; listing either again makes that key ambiguous and it never fires.
    Shortcut {
        enabled: _undoBar.canUndo
        sequences: [StandardKey.Undo]
        onActivated: _root._act("modes.undo")
    }
    Shortcut {
        enabled: _undoBar.canRedo
        sequences: [StandardKey.Redo]
        onActivated: _root._act("modes.redo")
    }
    // Declared actions (13 S119-S125): this window's key is "modes".
    property string _actions: ""
    function _act(id, args) { return Menus.Commands.runOwn(_actions, id, args || {}) }
    function _modeNames() {
        var out = []
        for (var i = 0; i < _modesView.count; i++) {
            var it = _modesView.itemAtIndex(i)
            if (it)
                out.push(it.name)
        }
        return out
    }
    function _mode(row) {
        var n = String(row || "").toLowerCase()
        var names = _modeNames()
        for (var i = 0; i < names.length; i++)
            if (String(names[i]).toLowerCase() === n)
                return names[i]
        return ""
    }
    function _askText(heading, text, validator, callback) {
        _textInput.heading = heading
        _textInput.text = text
        _textInput.validator = validator
        _textInput.callback = callback
        _textInput.visible = true
    }
    Component.onCompleted: {
        _actions = Menus.Commands.openWindow(_root, "modes")
        var rowArg = { name: "row", type: "string", required: true, about: "The mode's name.",
                       choices: function() { return _root._modeNames() } }
        var noMode = function(a) { return "No mode called " + a.row + "." }
        var editable = function(a) { return !_root._locked && _root._mode(a.row) !== "" }
        var whyEdit = function(a) { return _root._locked ? Style.stopToEdit : noMode(a) }
        Menus.Commands.defineActions(_actions, [
            // The mode's right-click menu (S124): Find uses… in the Search window.
            { id: "modes.findUses", text: "Find uses…", args: [rowArg],
              enabled: function(a) { return _root._mode(a.row) !== "" }, reason: noMode,
              run: function(a) { ControlMenu.openSearch("mode:" + ControlMenu.quoted(_root._mode(a.row))) } },
            { id: "modes.add", text: "Add Mode",
              args: [{ name: "name", type: "string", required: false,
                       about: "The new mode's name; without it the name box opens." }],
              enabled: function() { return !_root._locked },
              reason: function() { return Style.stopToEdit },
              run: function(a) {
                  if (a.name) {
                      if (modeHierarchy.nameTaken(String(a.name), ""))
                          return { added: false, reason: "That name is taken." }
                      modeHierarchy.newMode(String(a.name))
                      return { added: true }
                  }
                  _root._askText("Add new mode", "New mode",
                      function(value) { return !modeHierarchy.nameTaken(value, "") },
                      function(name) { modeHierarchy.newMode(name) })
              } },
            { id: "modes.rename", text: "Rename Mode",
              args: [rowArg, { name: "to", type: "string", required: false,
                               about: "The new name; without it the name box opens." }],
              enabled: editable, reason: whyEdit,
              run: function(a) {
                  var name = _root._mode(a.row)
                  if (a.to) {
                      if (modeHierarchy.nameTaken(String(a.to), name))
                          return { renamed: false, reason: "That name is taken." }
                      modeHierarchy.renameMode(name, String(a.to))
                      return { renamed: true }
                  }
                  _root._askText("Rename existing mode", name,
                      function(value) { return !modeHierarchy.nameTaken(value, name) },
                      function(value) { modeHierarchy.renameMode(name, value) })
              } },
            { id: "modes.delete", text: "Delete Mode", destructive: true, undoable: true,
              args: [rowArg],
              enabled: function(a) { return editable(a) && _modesView.count > 1 },
              reason: function(a) { return editable(a) ? "A profile keeps at least one mode." : whyEdit(a) },
              run: function(a) { _root.confirmDelete(_root._mode(a.row)) } },
            { id: "modes.undo", text: "Undo",
              enabled: function() { return _undoBar.canUndo },
              reason: function() { return _root._locked ? Style.stopToEdit : "Nothing to undo." },
              run: function() { modeHierarchy.undo() } },
            { id: "modes.redo", text: "Redo",
              enabled: function() { return _undoBar.canRedo },
              reason: function() { return _root._locked ? Style.stopToEdit : "Nothing to redo." },
              run: function() { modeHierarchy.redo() } }
        ])
    }
    Component.onDestruction: Menus.Commands.closeWindow(_actions)
    onClosing: Menus.Commands.closeWindow(_actions)


    minimumWidth: Style.fitWidth(Style.dp(900), Screen)
    minimumHeight: Style.fitHeight(Style.dp(500), Screen)

    color: Style.background
    U.Universal.theme: Style.theme

    title: "Manage Modes"

    // Made through ModelFactory (PYSIDE-1407): freed with the window.
    readonly property ModeHierarchyModel modeHierarchy:
        ModelFactory.create("ModeHierarchyModel", _root, {})
    readonly property ModeListModel modeList:
        ModelFactory.create("ModeListModel", _root, {})

    // Modes are not edited while the profile runs (04 S49): the controls
    // that edit are greyed out; the model refuses the edit as well.
    readonly property bool _locked: !!(backend && backend.gremlinActive)

    // A mode's right-click menu: Find uses… (D-01-SEARCH), Search on the
    // bindings that switch to it or run in it.
    property string _menuMode: ""

    function openModeMenu(mode, item, x, y) {
        _menuMode = mode
        _modeMenu.openAt(item, x, y)
    }

    Menus.ContextMenu {
        id: _modeMenu
        build: function() {
            return ControlMenu.findUsesMenu("mode", _root._menuMode,
                                            "mode:" + ControlMenu.quoted(_root._menuMode),
                                            { owner: _root._actions, id: "modes.findUses",
                                              args: { row: _root._menuMode } })
        }
    }

    // The open delete question (01 S140), for tests.
    property var _question: null

    // 04 S45: names the mode and how many bindings go with it; Undo
    // (04 S46a) can bring it back.
    function confirmDelete(mode) {
        var n = modeHierarchy.bindingCount(mode)
        var what = n === 0 ? "It has no bindings."
            : (n === 1 ? "1 binding goes" : n + " bindings go") + " with it."
        _question = Confirm.ask(_content, {
            title: "Delete mode " + mode + "?",
            text: what + " Modes under it move up one level.",
            undoable: true,
            action: "Delete Mode",
            onAccept: function() {
                _root._question = null
                modeHierarchy.deleteMode(mode)
            },
            onCancel: function() { _root._question = null }
        })
    }

    TextInputDialog {
        id: _textInput

        visible: false
        width: Style.dp(500)
        allowBlank: false

        property var callback: null

        onAccepted: (value) => {
            callback(value)
            visible = false
        }
    }

    ColumnLayout {
        id: _content

        anchors.fill: parent
        anchors.topMargin: Style.dp(10)

        // Modes are not edited while the profile runs (04 S49,
        // D-04-NO-PROFILE-EDITS-RUNNING): the editing controls are greyed out.
        RunningNote {
            Layout.leftMargin: Style.dp(12)
        }

        Label {
            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(12)
            Layout.rightMargin: Style.dp(12)
            wrapMode: Text.WordWrap
            color: Style.fg
            text: "The modes you edit here are the ones that run. Modes are stored in the profile."
        }

        Label {
            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(12)
            Layout.rightMargin: Style.dp(12)
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            text: "A mode uses its parent's actions for any input that has none in this mode."
        }

        JGListView  {
            id: _modesView
            Layout.fillWidth: true
            Layout.fillHeight: true

            scrollbarAlwaysVisible: true
            spacing: Style.dp(10)

            model: modeList
            delegate: _delegate

            // Column headings, laid out like a row so they line up with it.
            header: RowLayout {
                width: ListView.view.width
                height: implicitHeight + Style.dp(6)

                Label {
                    Layout.fillWidth: true
                    Layout.leftMargin: Style.dp(10)
                    padding: Style.dp(4)
                    text: "Mode"
                    color: Style.fgMuted
                }
                IconButton {
                    noAction: "Invisible spacer that lines the header up with the rows."
                    text: bsi.icons.edit
                    Layout.leftMargin: Style.dp(10)
                    opacity: 0
                    enabled: false
                }
                Label {
                    Layout.preferredWidth: Style.dp(200)
                    Layout.leftMargin: Style.dp(10)
                    Layout.rightMargin: Style.dp(10)
                    text: "Inherits from"
                    color: Style.fgMuted
                }
                IconButton {
                    noAction: "Invisible spacer that lines the header up with the rows."
                    text: bsi.icons.trash
                    Layout.rightMargin: Style.dp(10)
                    opacity: 0
                    enabled: false
                }
            }
        }

        RowLayout {
            Layout.alignment: Qt.AlignHCenter
            spacing: Style.dp(10)

            Button {
                id: _addMode
                actionId: "modes.add"
                text: "Add Mode"
                enabled: !_root._locked

                onClicked: () => _root._act("modes.add")
            }
            DisabledReason { target: _addMode; reason: Style.stopToEdit }
        }

        // Undo and Redo of every edit made here (04 S46a): add, rename,
        // Inherits from and delete; the shared pair (01 S143).
        UndoBar {
            id: _undoBar
            objectName: "modesUndoBar"
            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(12)
            Layout.rightMargin: Style.dp(12)
            Layout.bottomMargin: Style.dp(6)
            canUndo: modeHierarchy.undoTip.length > 0 && !_root._locked
            canRedo: modeHierarchy.redoTip.length > 0 && !_root._locked
            undoTip: modeHierarchy.undoTip
            redoTip: modeHierarchy.redoTip
            lastChange: modeHierarchy.lastChange
            undone: modeHierarchy.undone
            undoActionId: "modes.undo"
            redoActionId: "modes.redo"
            onUndo: _root._act("modes.undo")
            onRedo: _root._act("modes.redo")
        }
    }

    Component {
        id: _delegate

        RowLayout {
            required property string name
            required property string parentName
            readonly property int modeCount: ListView.view ? ListView.view.count : 0

            width: ListView.view.width
            height: _parentMode.height

            Label {
                Layout.fillWidth: true
                Layout.leftMargin: Style.dp(10)

                padding: Style.dp(4)

                text: name

                MouseArea {
                    id: _nameArea
                    objectName: "modeNameMenu"
                    property string noAction: "A right-click only opens the Find uses menu, whose items hold the actions."
                    anchors.fill: parent
                    acceptedButtons: Qt.RightButton
                    onClicked: (mouse) => _root.openModeMenu(name, _nameArea, mouse.x, mouse.y)
                }
            }

            IconButton {
                id: _renameButton
                actionId: "modes.rename"
                text: bsi.icons.edit
                enabled: !_root._locked

                Layout.leftMargin: Style.dp(10)

                onClicked: () => _root._act("modes.rename", { row: name })
            }
            DisabledReason { target: _renameButton; reason: Style.stopToEdit }

            ComboBox {
                id: _parentMode
                objectName: "modesParent"
                enabled: !_root._locked

                Layout.preferredWidth: Style.dp(200)
                Layout.leftMargin: Style.dp(10)
                Layout.rightMargin: Style.dp(10)

                model: modeHierarchy.validParents(name)

                textRole: "value"
                valueRole: "value"
                // "" means no parent.
                displayText: currentIndex < 0 || currentValue === "" ? "(none)" : currentText

                background: Rectangle {
                    implicitWidth: Style.dp(120)
                    implicitHeight: Style.dp(32)
                    border.width: Style.dp(1)
                    border.color: _parentMode.down || _parentMode.hovered
                            ? _parentMode.U.Universal.baseMediumColor
                            : _parentMode.U.Universal.baseMediumLowColor
                    color: _parentMode.down
                            ? _parentMode.U.Universal.listMediumColor
                            : (Style.isDarkMode ? _parentMode.U.Universal.altMediumLowColor : Style._light.item)
                }

                delegate: Menus.DropdownRow {
                    noAction: "Picks a value of its combo box; the combo box value is set as data."
                    combo: _parentMode
                    // "" means no parent.
                    labelFor: (i) => _parentMode.textAt(i) === "" ? "(none)" : _parentMode.textAt(i)
                }

                onActivated: (index) => {
                    modeHierarchy.setParent(name, currentValue)
                }

                Component.onCompleted: () => {
                    currentIndex = indexOfValue(parentName)
                }
            }
            DisabledReason { target: _parentMode; reason: Style.stopToEdit }

            IconButton {
                id: _deleteButton
                actionId: "modes.delete"
                text: bsi.icons.trash
                // A profile keeps at least one mode.
                enabled: modeCount > 1 && !_root._locked

                Layout.rightMargin: Style.dp(10)

                onClicked: () => _root._act("modes.delete", { row: name })
            }
            DisabledReason {
                target: _deleteButton
                reason: _root._locked ? Style.stopToEdit : "A profile keeps at least one mode."
            }
        }
    }
}
