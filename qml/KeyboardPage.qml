// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Keyboard page in the Logical Device style (05 S128, CF-Q7): Find bar and
// the shared list of keys with their small paths. A click selects; a
// double-click, Enter or Ctrl+E opens the Binding Flow Editor on the key
// (16 S115, S136); the right-click menu holds Edit in Flow Editor, Insert,
// Rename, History, Delete and Add Key.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus
import Gremlin.Style
import "helpers.js" as Helpers
import "confirm.js" as Confirm
import "control_menu.js" as ControlMenu
import Gremlin.UI
import "value_helpers.js" as ValueHelpers

Item {
    id: _root

    property string mode: "Default"
    readonly property var layoutModel: _layout

    // The page's Appearance part (PageAppearance.qml, to-do 91).
    property alias displayOpen: _appear.displayOpen
    readonly property Component pageBar: _appear.pageBar
    function toggleAppearance() { _appear.toggleAppearance() }
    function requestCloseDisplay() { _appear.requestCloseDisplay() }

    // The one edit lock (06 S13): nothing is edited while the profile runs.
    readonly property EditLock _lock: EditLock {}
    readonly property bool editorLocked: _lock.locked

    // The model says what can be undone, also while the profile runs.
    readonly property bool _undoKeys: visible && !_listen.visible
    Shortcut {
        enabled: _root._undoKeys && _layout.canUndo
        sequences: [StandardKey.Undo]
        onActivated: _layout.undo()
    }
    Shortcut {
        enabled: _root._undoKeys && _layout.canRedo
        sequences: [StandardKey.Redo]
        onActivated: _layout.redo()
    }

    // Ctrl+E opens the Binding Flow Editor on the first picked key (16 S115,
    // S137), also while the profile runs (S147).
    Shortcut {
        enabled: _root.visible && _tree.firstPickedKey.length > 0
        sequences: ["Ctrl+E"]
        onActivated: ControlMenu.openRow(_root, "keyboard", _tree.firstPickedKey)
    }

    function setMode(next) {
        mode = next || "Default"
    }

    // Add Key (S73): listens for one key, adds it to the mode shown and
    // selects it.
    function addKey() {
        if (editorLocked)
            return
        _listen.open()
    }

    function _keyAdded(inputs) {
        var key = _layout.addKey(inputs.map(function(i) { return i.identifier }), mode)
        if (!key.length)
            return
        _tree.select(key, false)
        _tree.showKey(key)
    }

    // The Rust model (Gremlin.Backend), made here; it goes with the page.
    readonly property KeyboardLayoutModel _layout: KeyboardLayoutModel {}
    Connections {
        target: _layout
        // An input pressed while stopped: show its row (D-05-FOLLOW-ALL-PAGES,
        // 05 S131; the model checks Run, the setting and the holds).
        function onFollowInput(key) {
            if (_root.visible)
                _tree.showKey(key)
        }
    }
    Connections {
        target: typeof uiState !== "undefined" ? uiState : null
        ignoreUnknownSignals: true
        function onModeChanged() { _root.setMode(uiState.currentMode) }
    }

    // The action list (13 S119): this page's actions, declared under the
    // window's token (the window sets `_actions`) as "keyboard"; gone when
    // the page unloads.
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        var specs = ControlMenu.standardActions(_root, "keyboard", {
            layout: _layout, tree: _tree, sortSystemLabel: "By Key Name",
            renameGroup: function() {
                _groupDialog.text = _groupName
                _groupDialog.visible = true
            },
            clearName: function() { _layout.setUserName(_menuKey, "") }
        })
        specs.push(
            { id: "keyboard.addKey", text: "Add Key…", page: "keyboard",
              enabled: function() { return !editorLocked },
              reason: function() { return "The profile is running." },
              run: function() { addKey() } },
            { id: "keyboard.row.delete", text: "Delete", page: "keyboard",
              args: [{ name: "row", type: "string", required: true, about: "The key's shown name.",
                       choices: function() { return _tree.rowTitles(["parent"]) } }],
              destructive: true, undoable: true,
              enabled: function(a) { return !editorLocked },
              reason: function() { return "The profile is running." },
              run: function(a) {
                  var r = ControlMenu.aim(_root, _tree, a.row)
                  var doomed = _deletable()
                  if (doomed.length === 0)
                      throw new Error("not_ready: That key cannot be deleted.")
                  _askDelete(doomed, r.title)
              } },
            { id: "keyboard.listen.cancel", text: "Cancel", page: "keyboard",
              enabled: function() { return _listen.opened },
              reason: function() { return "Add Key is not listening." },
              run: function() { _listen.close() } }
        )
        specs = specs.concat(ControlMenu.findActions("keyboard", _find))
        _actionOwner = ControlMenu.declare(_root.Window.window, "keyboard", specs)
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    Component.onCompleted: {
        if (typeof uiState !== "undefined" && uiState)
            mode = uiState.currentMode
        _layout.setMode(mode)
        _declareActions()
    }

    onModeChanged: _layout.setMode(mode)

    RowLayout {
        anchors.fill: parent
        spacing: 0

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: Style.dp(360)
            spacing: Style.dp(6)

            ControlFindBar {
                id: _find
                layout: _layout
                actionKey: "keyboard"
                namePrefix: "keyboard"
                placeholder: "Key name, custom name, or group"
                typeChoices: [{ label: "All keys", value: "all" }]
                filters: [
                    { label: "Ungrouped", name: "ungrouped" },
                    { label: "No bindings in this mode", name: "noAction" }
                ]
                locked: _root.editorLocked
                onChanged: _root._applyFind()
                buttons: [
                    Button {
                        actionId: "keyboard.addKey"
                        objectName: "keyboardAddKey"
                        Layout.alignment: Qt.AlignTop
                        text: "Add Key…"
                        enabled: !_root.editorLocked
                        onClicked: _root.addKey()
                    }
                ]
            }

            ControlTree {
                id: _tree
                objectName: "keyboardTree"
                // A held input's row tints (05 S131,
                // D-05-FOLLOW-ALL-PAGES); the model is the live state.
                liveDecoration: true
                liveState: _layout
                liveBars: false
                liveLeds: _appear.showLeds
                colorLive: _appear.colorLive
                Layout.fillWidth: true
                Layout.fillHeight: true
                layout: _layout
                locked: _root.editorLocked
                namePrefix: "keyboard"
                actionPrefix: "keyboard"
                dragMime: "application/x-gremlin-keyboard"
                dragLayer: _root
                emptyText: "No keys yet. Choose Add Key…, or right-click here and press a key to add it."
                filtering: _find.filtering
                parentHeight: _appear.parentHeight
                childHeight: _appear.childHeight
                rowSpacing: _appear.rowSpacing
                groupInside: _appear.groupInside
                parentAlign: _appear.parentAlign
                parentWidthPct: _appear.parentWidthPct
                childAlign: _appear.childAlign
                childWidthPct: _appear.childWidthPct
                groupSpacing: _appear.groupSpacing
                listPadShape: _appear.listPadShape
                listPad: _appear.listPad
                listPadTop: _appear.listPadTop
                listPadRight: _appear.listPadRight
                listPadBottom: _appear.listPadBottom
                listPadLeft: _appear.listPadLeft
                groupPadShape: _appear.groupPadShape
                groupPad: _appear.groupPad
                groupPadTop: _appear.groupPadTop
                groupPadRight: _appear.groupPadRight
                groupPadBottom: _appear.groupPadBottom
                groupPadLeft: _appear.groupPadLeft
                groupRadius: _appear.groupRadius
                colorGroup: _appear.colorGroup
                parentPadShape: _appear.parentPadShape
                parentPad: _appear.parentPad
                parentPadTop: _appear.parentPadTop
                parentPadRight: _appear.parentPadRight
                parentPadBottom: _appear.parentPadBottom
                parentPadLeft: _appear.parentPadLeft
                parentRadius: _appear.parentRadius
                colorParent: _appear.colorParent
                parentIndent: _appear.parentIndent
                childIndent: _appear.childIndent
                childPadShape: _appear.childPadShape
                childPad: _appear.childPad
                childPadTop: _appear.childPadTop
                childPadRight: _appear.childPadRight
                childPadBottom: _appear.childPadBottom
                childPadLeft: _appear.childPadLeft
                childRadius: _appear.childRadius
                colorChild: _appear.colorChild
                showChildren: _appear.showChildren
                showSummary: _appear.showSummary
                showBindings: _appear.showBindings
                bindingsWordSize: _appear.bindingsWordSize
                bindingsWordColor: _appear.bindingsWordColor
                bindingsNumberSize: _appear.bindingsNumberSize
                bindingsNumberMono: _appear.bindingsNumberMono
                bindingsNumberColor: _appear.bindingsNumberColor
                bindingsBrackets: _appear.bindingsBrackets
                bindingTargetSize: _appear.bindingTargetSize
                bindingTargetMono: _appear.bindingTargetMono
                bindingTargetTextColor: _appear.bindingTargetTextColor
                bindingTargetBgColor: _appear.bindingTargetBgColor
                bindingTargetBorderColor: _appear.bindingTargetBorderColor
                bindingTargetBorderWidth: _appear.bindingTargetBorderWidth
                bindingTargetRounded: _appear.bindingTargetRounded
                bindingTargetRadius: _appear.bindingTargetRadius
                bindingTargetSpacing: _appear.bindingTargetSpacing
                groupControlsByType: _appear.groupControlsByType
                groupBindingsByType: _appear.groupBindingsByType
                groupNoBindings: _appear.groupNoBindings
                groupOutputNotFound: _appear.groupOutputNotFound
                groupOutputDevices: _appear.groupOutputDevices
                groupActionTypes: _appear.groupActionTypes
                groupCustomNames: _appear.groupCustomNames
                groupOtherModes: _appear.groupOtherModes
                groupWrapDetails: _appear.groupWrapDetails
                groupHideEmpty: _appear.groupHideEmpty
                rowActionTypes: _appear.rowActionTypes
                rowOutputNotFound: _appear.rowOutputNotFound
                rowOtherModes: _appear.rowOtherModes
                rowSystemName: _appear.rowSystemName
                rowHasCondition: _appear.rowHasCondition
                rowNoBindings: _appear.rowNoBindings
                rowWrapDetails: _appear.rowWrapDetails
                summaryFont: _appear.summaryFont
                parentFont: _appear.parentFont
                groupFont: _appear.groupFont
                childFont: _appear.childFont
                parentBold: _appear.parentBold
                colorText: _appear.colorText
                colorMuted: _appear.colorMuted
                colorSelected: _appear.colorSelected
                colorSelectBorder: _appear.colorSelectBorder
                colorBorder: _appear.colorBorder
                caretSize: _appear.caretSize
                colorCaret: _appear.colorCaret
                gripWidth: _appear.gripWidth
                gripHeight: _appear.gripHeight
                gripRadius: _appear.gripRadius
                colorGrip: _appear.colorGrip

                onClearFilters: _find.clear()
                onPageMenu: (item, x, y) => _root._openMenu(false, false, item, x, y)
                onParentMenu: (key, title, userName, groupName, item, x, y) => {
                    _root._menuKey = key
                    _root._menuTitle = title
                    _root._menuUser = userName
                    _root._menuGroup = groupName
                    _root._openMenu(true, false, item, x, y)
                }
                onGroupMenu: (groupName, item, x, y) => {
                    _root._groupName = groupName
                    _root._openMenu(false, true, item, x, y)
                }
                onOpenRequested: (key) => ControlMenu.openRow(_root, "keyboard", key)
                onLibraryItemDropped: (key, item) => ControlMenu.dropItem(_root, "keyboard", key, item)
            }
        }


        // The list Appearance (05 S125), this page's own (AP2).
        PageAppearance {
            id: _appear
            objectName: "keyboardAppearance"
            pageKey: "keyboard"
            hasRowsUnderInput: false
            buttonName: "keyboardAppearanceButton"
            title: "Keyboard — Appearance"
        }
    }

    property string _menuKey: ""
    property string _menuTitle: ""
    property string _menuUser: ""
    property string _menuGroup: ""
    property string _groupName: ""
    property string _pendingGroup: ""
    property bool _menuOnRow: false
    property bool _menuOnGroup: false

    function _applyFind() {
        _layout.setFilter(_find.text, "all", _find.isChecked("ungrouped"), false,
                          _find.isChecked("noAction"))
    }

    function _openMenu(onRow, onGroup, item, px, py) {
        _menuOnRow = onRow
        _menuOnGroup = onGroup
        _pageMenu.openAt(item, px, py)
    }


    function _groupAs(name) {
        if (_tree.picked.length === 1 && _menuGroup.length > 0 && !ValueHelpers.sameGroup(_menuGroup, name)) {
            _pendingGroup = name
            _moveWarn.confirm("Already in a Group",
                _menuTitle + " is already in " + _menuGroup + ". Move it to " + name + "?", "Move")
            return
        }
        _layout.moveSelected(name)
    }

    // Delete (S75): this mode's actions of the key; Undo puts them back.
    function _askDelete(keys, title) {
        var n = keys.length
        Confirm.ask(_root, {
            title: n === 1 ? "Delete key " + title + "?" : "Delete " + n + " keys?",
            text: n === 1 ? "This also removes its actions in this mode."
                          : "This also removes their actions in this mode.",
            undoable: true,
            action: n === 1 ? "Delete Key" : "Delete " + n + " Keys",
            onAccept: function() { _layout.deleteParents(keys) }
        })
    }

    function _askDeleteGroup(name) {
        Confirm.ask(_root, {
            title: "Delete group " + name + "?",
            text: "Its keys stay and move to Ungrouped.",
            undoable: true,
            action: "Delete Group",
            onAccept: function() { _layout.removeGroup(name) }
        })
    }

    // Rename (S129): the key's friendly name in the Keyboard's input module
    // file, the one Module Setup edits; saved with File > Save.
    function _renameRow() {
        _nameDialog.lastAccepted = _menuUser
        _nameDialog.text = _menuUser
        _nameDialog.visible = true
    }

    function _openHistory() {
        Helpers.createComponent("DialogHistory.qml", {
            filter: JSON.stringify({
                device: "Keyboard",
                mode: typeof uiState !== "undefined" && uiState ? uiState.currentMode : "Default"
            })
        })
    }

    function _deletable() {
        var keys = _tree.picked.length > 0 ? _tree.picked.slice() : [_menuKey]
        return keys.filter(function(k) { return _layout.canDelete(k) })
    }

    function _layoutMenuModel() {
        return ControlMenu.standardMenu(_root, {
            layout: _layout, tree: _tree, kind: "keyboard", actionKey: "keyboard", pageTitle: "Keyboard", manyNoun: "keys",
            picked: _tree.picked,
            renameGroup: function() {
                _groupDialog.text = _groupName
                _groupDialog.visible = true
            },
            clearName: function() { _layout.setUserName(_menuKey, "") },
            sortSystemLabel: "By Key Name",
            rowItems: function(st) {
                // Only where it does something (S75): this mode's actions,
                // or a key with none in any mode.
                var doomed = _deletable()
                return [ControlMenu.actionRow(_root, "keyboard.row.delete",
                                              doomed.length > 1 ? "Delete " + doomed.length + " keys" : "Delete",
                                              doomed.length > 0, { danger: true }, { row: _menuKey })]
            },
            extraSections: function(st) {
                return [{ at: "afterGroup", section: MenuModel.section("add", "Add Inputs", [
                    MenuModel.action("Add Key… (press the key)", function() {
                        Qt.callLater(function() { Commands.runOwn(_root._actionOwner, "keyboard.addKey", {}) })
                    }, !st.locked, { actionId: "keyboard.addKey" })
                ]) }]
            }
        })
    }

    ContextMenu {
        id: _pageMenu
        build: _root._layoutMenuModel
    }

    TextInputDialog {
        id: _nameDialog
        visible: false
        width: Style.dp(320)
        clearOnClick: false
        heading: "Your name"
        onAccepted: (value) => {
            _layout.setUserName(_root._menuKey, value)
            visible = false
        }
    }

    TextInputDialog {
        id: _groupDialog
        visible: false
        width: Style.dp(320)
        clearOnClick: false
        heading: "Rename group"
        validator: function(value) { return value.trim().length > 0 }
        onAccepted: (value) => {
            _layout.renameGroup(_root._groupName, value.trim())
            visible = false
        }
    }

    DismissibleDialog {
        id: _moveWarn
        onConfirmed: {
            if (_root._pendingGroup.length)
                _layout.moveSelected(_root._pendingGroup)
            _root._pendingGroup = ""
        }
        onCancelled: _root._pendingGroup = ""
    }

    // Add Key: waits for one key press (hold Esc to stop).
    readonly property InputListenerModel _listener: InputListenerModel {
        objectName: "keyboardAddKeyListener"
        eventTypes: ["key"]
        multipleInputs: false
    }
    Connections {
        target: _listener
        function onListeningTerminated(inputs) {
            _listener.enabled = false
            _listen.close()
            if (inputs && inputs.length)
                _root._keyAdded(inputs)
        }
    }

    Popup {
        id: _listen
        objectName: "keyboardListen"
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        dim: true
        modal: true
        focus: true
        closePolicy: Popup.NoAutoClose
        onOpened: _listener.enabled = true
        onClosed: _listener.enabled = false
        ColumnLayout {
            RowLayout {
                Label { text: "Press a key. Hold Esc to stop." }
                Label { text: _listener.currentInput }
            }
            Button {
                actionId: "keyboard.listen.cancel"
                objectName: "keyboardListenCancel"
                text: "Cancel"
                Layout.alignment: Qt.AlignHCenter
                // Closing the popup ends the listening; nothing is added.
                onClicked: _listen.close()
            }
        }
    }
}
