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
        onActivated: modeHierarchy.undo()
    }
    Shortcut {
        enabled: _undoBar.canRedo
        sequences: [StandardKey.Redo]
        onActivated: modeHierarchy.redo()
    }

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
                                            "mode:" + ControlMenu.quoted(_root._menuMode))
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
            onlyRunning: true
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
                text: "Add Mode"
                enabled: !_root._locked

                onClicked: () => {
                    _textInput.heading = "Add new mode"
                    _textInput.text = "New mode"
                    // Refuses blank names and look-alikes such as "test mode" next to "Test Mode".
                    _textInput.validator = function(value)
                    {
                        return !modeHierarchy.nameTaken(value, "")
                    }
                    _textInput.callback = function(name) {
                        modeHierarchy.newMode(name)
                    }
                    _textInput.visible = true
                }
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
            onUndo: modeHierarchy.undo()
            onRedo: modeHierarchy.redo()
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
                    anchors.fill: parent
                    acceptedButtons: Qt.RightButton
                    onClicked: (mouse) => _root.openModeMenu(name, _nameArea, mouse.x, mouse.y)
                }
            }

            IconButton {
                id: _renameButton
                text: bsi.icons.edit
                enabled: !_root._locked

                Layout.leftMargin: Style.dp(10)

                onClicked: () => {
                    _textInput.heading = "Rename existing mode"
                    _textInput.text = name
                    _textInput.callback = function(value) {
                        modeHierarchy.renameMode(name, value)
                    }
                    // A mode may change the capitals of its own name.
                    _textInput.validator = function(value) {
                        return !modeHierarchy.nameTaken(value, name)
                    }
                    _textInput.visible = true
                }
            }
            DisabledReason { target: _renameButton; reason: Style.stopToEdit }

            ComboBox {
                id: _parentMode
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
                text: bsi.icons.trash
                // A profile keeps at least one mode.
                enabled: modeCount > 1 && !_root._locked

                Layout.rightMargin: Style.dp(10)

                onClicked: () => { _root.confirmDelete(name) }
            }
            DisabledReason {
                target: _deleteButton
                reason: _root._locked ? Style.stopToEdit : "A profile keeps at least one mode."
            }
        }
    }
}
