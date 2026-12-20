// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus
import Gremlin.Style
import "helpers.js" as Helpers
import "confirm.js" as Confirm
import "control_menu.js" as ControlMenu
import Gremlin.UI

// The OSC page (09 S129-S140): the Logical Device page on the shared base
// (ControlFindBar, ControlTree, ActionPane) with OSC's own pieces: the
// address is the input's identity, the Add window, Import and Listen, OSC
// Setup, and the OSC Monitor docked at the bottom. No footer and no
// Appearance panel. Feedback rows (09 S153-S156) sit under their input,
// after its actions, or in "Feedback not tied to an input"; they open in
// the same pane (OscFeedbackEditor) and stay editable while a profile runs.
Item {
    id: _root

    property string mode: "Default"
    readonly property bool actionOpen: _pane.open
    readonly property string paneKey: _pane.paneKey
    readonly property string paneTitle: _pane.paneTitle
    readonly property OscLayoutModel layout: _layout
    readonly property alias monitorPanel: _monitor
    readonly property OscDeviceManagementModel deviceModel: _devices
    // The page's Appearance part (PageAppearance.qml, to-do 91).
    property alias displayOpen: _appear.displayOpen
    readonly property Component pageBar: _appear.pageBar
    function toggleAppearance() { _appear.toggleAppearance() }
    function requestCloseDisplay() { _appear.requestCloseDisplay() }
    // The leave / unsaved-changes functions live in the pane (to-do 91).
    property alias actionPane: _pane
    // The list's open parents, folded groups and selection (ControlTree.qml).
    property alias _picked: _tree.picked

    // The one edit lock (06 S13, S82): nothing is edited while the profile runs.
    // Made by ModelFactory (PYSIDE-1407); each lives as long as this page.
    readonly property EditLock _lock: EditLock {}
    readonly property bool editorLocked: _lock.locked

    readonly property bool _undoKeys: visible && !editorLocked && !actionOpen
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

    function setMode(next) {
        mode = next || "Default"
        _layout.setMode(mode)
        _devices.setMode(mode)
    }

    function _openPane(key, seq, title) { _pane.openAt(key, seq, title) }

    function _openNewPane(key, title) { _pane.openNew(key, title) }

    // +---------------------------------------------------------------------
    // | The docked OSC Monitor (09 S137-S139)

    // Shown (the × hides it; Monitor shows it again).
    property bool monitorShown: true
    // Height of the unfolded panel, dragged with the grip.
    property int monitorUnits: 300

    // The Monitor's state and height are kept between pages and sessions
    // (S137, D-09-MONITOR-REMEMBERED): "open", "folded" or "closed"; folded
    // until set once. Popping out is never kept: a popped-out Monitor is
    // saved as "open", so it comes back docked and unfolded.
    readonly property WindowPlacement _monitorPlace:
        WindowPlacement {}
    property bool _monitorLoaded: false

    function _monitorState() {
        if (_popWin || (monitorShown && !_monitor.folded))
            return "open"
        return monitorShown ? "folded" : "closed"
    }

    function _loadMonitor() {
        var state = {}
        try {
            state = JSON.parse(_monitorPlace.toolRowState("oscPage"))
        } catch (e) {
            state = {}
        }
        if (state && state.monitorUnits > 0)
            monitorUnits = state.monitorUnits
        var kept = state ? state.monitor : ""
        monitorShown = kept !== "closed"
        _monitor.folded = kept !== "open"
        // A pop-out still open from before the page was left takes over again.
        var win = Helpers.windowOf("WindowOscMonitor.qml")
        if (win)
            _adoptPopOut(win)
        _monitorLoaded = true
    }

    function _saveMonitor() {
        if (!_monitorLoaded)
            return
        _monitorPlace.saveToolRowState("oscPage", JSON.stringify({
            monitorUnits: monitorUnits,
            monitor: _monitorState()
        }))
    }

    onMonitorShownChanged: _saveMonitor()

    property var _popWin: null

    // Tools > OSC Monitor: the page with the Monitor shown, unfolded.
    function showMonitor() {
        if (_popWin) {
            _popWin.raise()
            _popWin.requestActivate()
            return
        }
        monitorShown = true
        _monitor.folded = false
    }

    function toggleMonitor() {
        if (_popWin) {
            _popWin.raise()
            _popWin.requestActivate()
            return
        }
        if (!monitorShown || _monitor.folded)
            showMonitor()
        else
            _monitor.folded = true
    }

    // Pop out: the same panel in its own window; the dock steps aside
    // while it is open (only one of them holds the port). Closing the
    // window brings the Monitor back docked and open.
    function popOutMonitor() {
        var win = Helpers.createComponent("WindowOscMonitor.qml")
        if (win)
            _adoptPopOut(win)
    }

    function _adoptPopOut(win) {
        _popWin = win
        monitorShown = false
        win.closing.connect(function() {
            try {
                if (_root._popWin !== win)
                    return
                _root._popWin = null
                _root.monitorShown = true
                _monitor.folded = false
                _root._saveMonitor()
            } catch (e) {
                // The page was left and destroyed: nothing to bring back.
            }
        })
    }

    // +---------------------------------------------------------------------
    // | OSC's own actions

    // The Add window, empty.
    function openAdd() {
        if (editorLocked)
            return false
        _addDialog.resetFields()
        _addDialog.open()
        return true
    }

    // The Add window filled in from a settings map (the OSC Monitor's
    // "Add as Input…", OscMonitorModel.addSettings): adds, never edits.
    function openAddWith(settings) {
        if (editorLocked || !settings || !settings.address)
            return false
        _addDialog.openWith(settings)
        _addDialog.lastParameters = settings.values || ""
        return true
    }

    // Add Inputs > Listen: the Add window, listening straight away.
    function listen() {
        if (!openAdd())
            return false
        _addDialog.startListen()
        return true
    }

    function openImport() {
        if (editorLocked)
            return false
        _importDialog.resetFields()
        _importDialog.open()
        return true
    }

    // Add Inputs > From TouchOSC Layout… (S162): the Import window, choosing
    // a .tosc file straight away.
    function openTouchOsc() {
        if (!openImport())
            return false
        _importDialog.chooseFile()
        return true
    }

    // OSC's Module Setup (D-09-OSC-TABS), as Options' OSC line opens it.
    function openSetup() {
        if (typeof signal !== "undefined" && signal && signal.openOscModuleSetup) {
            signal.openOscModuleSetup()
            return true
        }
        return false
    }

    // Page menu "Feedback settings…": OSC Setup on its Feedback tab.
    function openFeedbackSettings() {
        if (typeof signal !== "undefined" && signal && signal.openOscModuleSetupAt) {
            signal.openOscModuleSetupAt("Feedback")
            return true
        }
        return openSetup()
    }

    // +---------------------------------------------------------------------
    // | Feedback rows (09 S153-S156)

    property string _fbKey: ""
    property string _fbTitle: ""
    property bool _fbEnabled: false
    // A feedback row waiting for the open action editor's unsaved question.
    property var _pendingOpen: null

    function _showFeedbackMessage() {
        var text = String(_layout.feedbackMessage || "")
        if (text.length)
            _message.show(text, false)
    }

    function _openParent(parentKey) {
        var next = Object.assign({}, _tree.opened)
        next[parentKey] = true
        _tree.opened = next
    }

    // The row's editor in the shared pane (S155: also while running).
    function openFeedback(key, title) {
        if (_pane.open && _pane.paneKey === key)
            return true
        if (_pane.hasUnsaved()) {
            _pendingOpen = { key: key, title: title }
            _pane.askLeave("You have unsaved changes in the action editor.")
            return false
        }
        if (_pane.open)
            _pane.closeNow()
        var draft = _layout.beginFeedback(key)
        if (!draft || !draft.key)
            return false
        _pane.openCustom(key, title, _feedbackEditor, {
            dirty: function() { return _layout.feedbackDirty() },
            commit: function() { return _layout.commitFeedback() },
            discard: function() { _layout.discardFeedback() },
            end: function() { _layout.endFeedback() },
            lockExempt: true
        })
        return true
    }

    function addFeedback(parentKey) {
        var key = String(_layout.addFeedback(parentKey) || "")
        if (!key.length) {
            _message.show(String(_layout.feedbackMessage || "The feedback couldn't be added."), true)
            return ""
        }
        _openParent(parentKey)
        return key
    }

    function addCompanionFeedback(parentKey, kind) {
        var key = String(_layout.addCompanionFeedback(parentKey, kind) || "")
        if (!key.length) {
            _message.show(String(_layout.feedbackMessage || "The feedback couldn't be added."), true)
            return ""
        }
        _openParent(parentKey)
        _showFeedbackMessage()
        return key
    }

    // Deleting a feedback row asks first (01 S140); Undo puts it back.
    function deleteFeedbackAsked(key, title) {
        Confirm.ask(_root, {
            title: "Delete this feedback?",
            text: "The program stops sending " + title + ".",
            undoable: true,
            action: "Delete Feedback",
            onAccept: function() {
                if (_pane.open && _pane.paneKey === key)
                    _pane.finishClose()
                _layout.deleteFeedback(key)
            }
        })
    }

    // An address with OSC pattern characters (S147).
    function isPattern(text) {
        return /[*?\[\]{}]/.test(String(text || ""))
    }

    // Change Address…'s live lines (S152): why the address is refused, and
    // how many of the Monitor's recent addresses a pattern matches.
    function _checkAddress(value) {
        var text = String(value || "").trim()
        _addressDialog.errorText = text.length ? String(_layout.addressError(text) || "") : ""
        if (!text.length || _addressDialog.errorText.length || !isPattern(text)) {
            _addressDialog.hintText = ""
            return
        }
        var n = Number(_layout.matchesSeen(text) || 0)
        _addressDialog.hintText = "Matches " + n + " of the addresses seen so far"
    }

    // Change Address… (one Undo step); the model's error shows on the message line.
    function changeAddress(key, value) {
        var err = _layout.changeAddress(key, value)
        if (err && String(err).length) {
            _message.show(String(err), true)
            return false
        }
        _message.clear()
        return true
    }

    function _askChangeAddress(key) {
        _addressDialog.errorText = ""
        _addressDialog.hintText = ""
        _addressDialog.key = key
        _addressDialog.text = String(_layout.addressOf(key) || "")
        _addressDialog.visible = true
    }

    // Edit Settings… on one input, or on every selected input (OX6, 09 S146):
    // what they share is filled in, what differs is blank; OK applies only
    // what was changed, as one Undo step.
    function editSettings(keys) {
        if (editorLocked || !keys || keys.length === 0)
            return false
        return _addDialog.openForKeys(keys, _layout.editSettingsFor(keys))
    }

    // Copy for Companion (D-09-OSC-COMPANION): Generic OSC settings and the
    // key actions for one input, on the clipboard.
    function copyForCompanion(key) {
        var text = String(_layout.copyForCompanion(key) || "")
        if (text.length) {
            _message.show("Copied. Paste it where you set up Companion.", false)
            return true
        }
        _message.show("There's nothing to copy.", true)
        return false
    }

    // Send Test Press / Send Test Value (OX5, 09 S145): the live value
    // always; the actions only while the profile runs.
    function sendTestPress(key) {
        return _layout.sendTest(key, "press", 1.0)
    }

    function sendTestValue(key, value) {
        return _layout.sendTest(key, "value", Number(value))
    }

    // Clear: the shared question (01 S140).
    function askClear() {
        var n = _devices.rowCount()
        return Confirm.ask(_root, {
            title: "Clear OSC inputs?",
            text: n === 1 ? "This removes the OSC input and its actions from the OSC list, which every profile shares."
                : "This removes all " + n + " OSC inputs and their actions from the OSC list, which every profile shares.",
            undoable: true,
            action: "Clear OSC Inputs",
            onAccept: function() {
                if (!editorLocked)
                    _layout.clearAll()
            }
        })
    }

    // 01 S140: deleting rows asks first (the page's Undo puts them back).
    function _askDeleteRows(keys, title) {
        var n = keys.length
        Confirm.ask(_root, {
            title: n === 1 ? "Delete " + title + "?" : "Delete " + n + " OSC inputs?",
            text: n === 1 ? "This removes the OSC input and its actions."
                          : "This removes the OSC inputs and their actions.",
            undoable: true,
            action: n === 1 ? "Delete Input" : "Delete " + n + " Inputs",
            onAccept: function() { _layout.deleteParents(keys) }
        })
    }

    function _askDeleteGroup(name) {
        Confirm.ask(_root, {
            title: "Delete group " + name + "?",
            text: "Its inputs stay and move to Ungrouped.",
            undoable: true,
            action: "Delete Group",
            onAccept: function() { _layout.removeGroup(name) }
        })
    }

    function _askClearName(key, title, user) {
        Confirm.ask(_root, {
            title: "Clear the name of " + title + "?",
            text: "This removes your name “" + user + "”. The address itself stays.",
            undoable: true,
            action: "Clear Name",
            onAccept: function() { _layout.setUserName(key, "") }
        })
    }

    // 01 S140: deleting an action asks first. It closes the editor open
    // on its input; that editor's unsaved changes are named too.
    function deleteActionAsked(parentKey, seq, title) {
        var editing = actionOpen && paneKey === parentKey
        var dirty = editing && _layout.paneDirty()
        Confirm.ask(_root, {
            title: title ? "Delete action " + title + "?" : "Delete this action?",
            text: dirty
                ? "The action editor has unsaved changes for this input."
                  + " Deleting the action closes the editor and drops them."
                : "This removes the action from this input in this mode.",
            undoable: true,
            action: "Delete Action",
            onAccept: function() {
                if (editing)
                    _pane.finishClose()
                _layout.deleteAction(parentKey, seq)
            }
        })
    }

    function _applyFind() {
        _layout.setFilter(
            _find.text,
            _find.typeValue,
            _find.isChecked("ungrouped"),
            false,
            _find.isChecked("noAction")
        )
        _layout.setPatternsOnly(_find.isChecked("patterns"))
    }

    // The page's rows: the Rust OscLayoutModel (Gremlin.Backend).
    readonly property OscLayoutModel _layout: OscLayoutModel {}
    Connections {
        target: _layout
        function onPaneLost() { _pane.closeNow() }
        // A button pressed while stopped: show its row (D-09-OSC-ROW-FOLLOW;
        // the model checks Run, the setting and the holds).
        function onFollowInput(key) {
            if (_root.visible)
                _tree.showKey(key)
        }
        // A feedback row that is gone (deleted, Undo) closes its editor.
        function onFeedbackEditorChanged() {
            if (_pane.open && _layout.isFeedbackKey(_pane.paneKey) && !(_layout.feedbackEditor || {}).key)
                _pane.closeNow()
        }
    }

    // The Add window, Import, Listen and the input's settings work on OSC's
    // list through this model (shared with every profile).
    readonly property OscDeviceManagementModel _devices:
        ModelFactory.create("OscDeviceManagementModel", _root)
    // A new input from Add / Listen / one import line is selected (S12).
    Connections {
        target: _devices
        ignoreUnknownSignals: true
        function onInputAdded(uid) {
            Qt.callLater(function() {
                var key = String(_layout.keyOfUid(uid) || "")
                if (key.length)
                    _tree.select(key, false)
            })
        }
    }

    // The action list (13 S119): this page's actions, declared under the
    // window's token (the window sets `_actions`) as "osc"; gone when the
    // page unloads.
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        var specs = ControlMenu.standardActions(_root, "osc", {
            layout: _layout, tree: _tree, sortSystemLabel: "By Address",
            addAction: function() { _openNewPane(_menuKey, _menuTitle) },
            openAction: function(key, seq, title) { _openPane(key, seq, title) },
            clearNameEnabled: function(r) { return r.userName.length > 0 }
        })
        var rowArg = { name: "row", type: "string", required: true, about: "The input's shown name.",
                       choices: function() { return _tree.rowTitles(["parent"]) } }
        var fbArg = { name: "feedback", type: "string", required: true, about: "The feedback row's shown name.",
                      choices: function() { return _tree.rowTitles(["feedback"]) } }
        var unlocked = function() { return !editorLocked }
        var why = function() { return "The profile is running; stop it to edit." }
        var fb = function(a) { return _tree.rowNamed(a.feedback, ["feedback"]) }
        specs.push(
            { id: "osc.row.addFeedback", text: "Add Feedback", page: "osc", args: [rowArg],
              enabled: unlocked, reason: why,
              run: function(a) { addFeedback(ControlMenu.aim(_root, _tree, a.row).key) } },
            { id: "osc.row.companionFeedback", text: "Add Companion feedback", page: "osc",
              args: [rowArg, { name: "kind", type: "choice", required: true, choices: ["text", "color"],
                               about: "Key text or key color." }],
              enabled: unlocked, reason: why,
              run: function(a) { addCompanionFeedback(ControlMenu.aim(_root, _tree, a.row).key, String(a.kind)) } },
            { id: "osc.row.changeAddress", text: "Change Address…", page: "osc",
              args: [rowArg, { name: "address", type: "string", required: false,
                               about: "The new address; without it the address box opens, as a click does." }],
              enabled: unlocked, reason: why,
              run: function(a) {
                  var r = ControlMenu.aim(_root, _tree, a.row)
                  if (a.address === undefined)
                      _askChangeAddress(r.key)
                  else if (!changeAddress(r.key, String(a.address).trim()))
                      throw new Error("failed: The address was refused.")
              } },
            { id: "osc.row.editSettings", text: "Edit Settings…", page: "osc", args: [rowArg],
              enabled: unlocked, reason: why,
              run: function(a) { ControlMenu.aim(_root, _tree, a.row); editSettings(_selectedKeys()) } },
            { id: "osc.row.copyForCompanion", text: "Copy for Companion", page: "osc", args: [rowArg],
              run: function(a) { copyForCompanion(ControlMenu.aim(_root, _tree, a.row).key) } },
            { id: "osc.row.sendTestPress", text: "Send Test Press", page: "osc", args: [rowArg],
              run: function(a) { sendTestPress(ControlMenu.aim(_root, _tree, a.row).key) } },
            { id: "osc.row.sendTestValue", text: "Send Test Value", page: "osc",
              args: [rowArg, { name: "value", type: "number", required: true, about: "The value, -1 to 1." }],
              run: function(a) { sendTestValue(ControlMenu.aim(_root, _tree, a.row).key, a.value) } },
            { id: "osc.row.invert", text: "Invert", page: "osc",
              args: [rowArg, { name: "inverted", type: "bool", required: true, about: "Invert on or off." }],
              enabled: unlocked, reason: why,
              run: function(a) { _layout.setInverted(ControlMenu.aim(_root, _tree, a.row).key, !!a.inverted) } },
            { id: "osc.row.delete", text: "Delete…", page: "osc", args: [rowArg],
              destructive: true, undoable: true, enabled: unlocked, reason: why,
              run: function(a) {
                  var r = ControlMenu.aim(_root, _tree, a.row)
                  _askDeleteRows(_selectedKeys(), r.title)
              } },
            { id: "osc.feedbackSettings", text: "Feedback settings…", page: "osc",
              run: function() { openFeedbackSettings() } },
            { id: "osc.setup", text: "OSC Setup…", page: "osc", run: function() { openSetup() } },
            { id: "osc.add", text: "Add…", page: "osc", enabled: unlocked, reason: why,
              run: function() { openAdd() } },
            { id: "osc.import", text: "Import…", page: "osc", enabled: unlocked, reason: why,
              run: function() { openImport() } },
            { id: "osc.importTouchOsc", text: "From TouchOSC Layout…", page: "osc",
              enabled: unlocked, reason: why, run: function() { openTouchOsc() } },
            { id: "osc.listen", text: "Listen", page: "osc", enabled: unlocked, reason: why,
              run: function() { listen() } },
            { id: "osc.clear", text: "Clear…", page: "osc", destructive: true, undoable: true,
              enabled: function() { return !editorLocked && _devices.rowCount() > 0 },
              reason: function() { return editorLocked ? why() : "There are no OSC inputs." },
              run: function() { askClear() } },
            { id: "osc.monitor.toggle", text: "Monitor", page: "osc",
              checked: function() { return !!_popWin || (monitorShown && !_monitor.folded) },
              run: function() { toggleMonitor() } },
            { id: "osc.monitor.resize", text: "Size the Monitor", page: "osc",
              args: [{ name: "units", type: "int", required: true, about: "The unfolded Monitor's height, in layout units (140 and up)." }],
              enabled: function() { return _monitor.visible && !_monitor.folded },
              reason: function() { return "The Monitor is not open on this page." },
              run: function(a) { monitorUnits = Math.max(140, Math.round(Number(a.units))); _saveMonitor() } },
            { id: "osc.feedback.open", text: "Open the feedback", page: "osc", args: [fbArg],
              run: function(a) { var f = fb(a); openFeedback(f.key, f.title) } },
            { id: "osc.feedback.enable", text: "Turn feedback on or off", page: "osc",
              args: [fbArg, { name: "enabled", type: "bool", required: true, about: "On or off." }],
              run: function(a) { _layout.setFeedbackEnabled(fb(a).key, !!a.enabled) } },
            { id: "osc.feedback.duplicate", text: "Duplicate", page: "osc", args: [fbArg],
              run: function(a) { _layout.duplicateFeedback(fb(a).key) } },
            { id: "osc.feedback.delete", text: "Delete…", page: "osc", args: [fbArg],
              destructive: true, undoable: true,
              run: function(a) { var f = fb(a); deleteFeedbackAsked(f.key, f.title) } }
        )
        specs = specs.concat(ControlMenu.findActions("osc", _find))
        _actionOwner = ControlMenu.declare(_root.Window.window, "osc", specs)
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    Component.onCompleted: {
        _layout.setMode(mode)
        _devices.setMode(mode)
        _loadMonitor()
        _declareActions()
    }

    onModeChanged: _layout.setMode(mode)

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumWidth: Style.dp(360)
                spacing: Style.dp(6)

                ControlFindBar {
                    id: _find
                    layout: _layout
                    actionKey: "osc"
                    namePrefix: "osc"
                    placeholder: "Address, custom name, or group"
                    typeChoices: [
                        { label: "All types", value: "all" },
                        { label: "Buttons", value: "button" },
                        { label: "Axes", value: "axis" }
                    ]
                    filters: [
                        { label: "Ungrouped", name: "ungrouped" },
                        { label: "No bindings in this mode", name: "noAction" },
                        { label: "Patterns", name: "patterns" }
                    ]
                    locked: _root.editorLocked
                    paneOpen: _root.actionOpen
                    onChanged: _root._applyFind()
                    buttons: [
                        Button {
                            actionId: "osc.setup"
                            objectName: "oscSetup"
                            Layout.alignment: Qt.AlignTop
                            text: "OSC Setup…"
                            onClicked: _root.openSetup()
                        },
                        Button {
                            actionId: "osc.monitor.toggle"
                            objectName: "oscMonitor"
                            Layout.alignment: Qt.AlignTop
                            text: "Monitor"
                            highlighted: !!_root._popWin || (_root.monitorShown && !_monitor.folded)
                            onClicked: _root.toggleMonitor()
                        }
                    ]
                }

                ControlTree {
                    id: _tree
                    objectName: "oscTree"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    layout: _layout
                    // A pressed button input's row tints (D-09-OSC-ROW-FOLLOW);
                    // a fader's row has the live bar, as a stick axis on the
                    // Device Bindings page (D-05-FOLLOW-ALL-PAGES). The model
                    // is the live state (stamp, kindAt, valueAt).
                    liveDecoration: true
                    liveState: _layout
                    liveBars: true
                    locked: _root.editorLocked
                    namePrefix: "osc"
                    actionPrefix: "osc"
                    dragMime: "application/x-gremlin-osc"
                    dragLayer: _root
                    emptyText: "No OSC inputs yet. Right-click here to add some."
                    filtering: _find.filtering
                    rowExtras: _rowExtras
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
                    targetFont: _appear.targetFont
                    colorActionTarget: _appear.colorActionTarget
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
                    onPageMenu: (item, x, y) => _root._openLayoutMenu(false, false, item, x, y)
                    onParentMenu: (key, title, userName, groupName, item, x, y) => {
                        _root._menuKey = key
                        _root._menuTitle = title
                        _root._menuUser = userName
                        _root._menuGroup = groupName
                        _root._openLayoutMenu(true, false, item, x, y)
                    }
                    onGroupMenu: (groupName, item, x, y) => {
                        _root._groupName = groupName
                        _root._openLayoutMenu(false, true, item, x, y)
                    }
                    onActionMenu: (parentKey, seq, title, item, x, y) => {
                        _root._actionParent = parentKey
                        _root._actionSeq = seq
                        _root._actionTitle = title
                        _actionMenu.openAt(item, x, y)
                    }
                    onActionClicked: (parentKey, seq, title) => _root._openPane(parentKey, seq, title)
                    onFeedbackClicked: (key, title) => _root.openFeedback(key, title)
                    onFeedbackMenu: (key, title, enabled, item, x, y) => {
                        _root._fbKey = key
                        _root._fbTitle = title
                        _root._fbEnabled = enabled
                        _feedbackMenu.openAt(item, x, y)
                    }
                }

                MessageLine {
                    id: _message
                    Layout.fillWidth: true
                    Layout.leftMargin: Style.dp(10)
                    Layout.rightMargin: Style.dp(10)
                }
            }

            ActionPane {
                id: _pane
                layout: _layout
                mode: _root.mode
                locked: _root.editorLocked
                namePrefix: "osc"
                onLeaveDone: (resolved) => {
                    var next = _root._pendingOpen
                    _root._pendingOpen = null
                    if (next && resolved)
                        _root.openFeedback(next.key, next.title)
                }
            }

            // This page's own list Appearance (05 S125, AP2).
            PageAppearance {
                id: _appear
                objectName: "oscAppearance"
                pageKey: "osc"
                buttonName: "oscAppearanceButton"
                title: "OSC — Appearance"
            }
        }

        // The grip: drag to size the unfolded Monitor.
        Rectangle {
            objectName: "oscMonitorGrip"
            visible: _monitor.visible && !_monitor.folded
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(6)
            color: _dockGrip.containsMouse || _dockGrip.pressed ? Style.info : Style.line
            Row {
                anchors.centerIn: parent
                spacing: Style.dp(3)
                Repeater {
                    model: 5
                    Rectangle {
                        width: Style.dp(3)
                        height: Style.dp(2)
                        color: Style.fgMuted
                    }
                }
            }
            MouseArea {
                id: _dockGrip
                property string actionId: "osc.monitor.resize"
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.SplitVCursor
                property int originH: 0
                property real originY: 0
                onPressed: (mouse) => {
                    originH = _monitor.height
                    originY = mapToItem(_root, mouse.x, mouse.y).y
                }
                onPositionChanged: (mouse) => {
                    if (!pressed)
                        return
                    var y = mapToItem(_root, mouse.x, mouse.y).y
                    var px = Math.max(Style.dp(140), Math.min(_root.height - Style.dp(200), originH - (y - originY)))
                    _root.monitorUnits = Math.round(px * 100 / Style.uiScale)
                }
                onReleased: _root._saveMonitor()
            }
        }

        OscMonitorPanel {
            id: _monitor
            visible: _root.monitorShown
            Layout.fillWidth: true
            Layout.preferredHeight: folded ? foldedHeight : Style.dp(_root.monitorUnits)
            docked: true
            folded: true
            // The port is held only while the OSC page is the page shown (OP8).
            pageOpen: _root.visible
            onPopOutRequested: _root.popOutMonitor()
            onCloseRequested: _root.monitorShown = false
            onFoldedChanged: _root._saveMonitor()
            onAddAsInputRequested: (settings) => _root.openAddWith(settings)
        }
    }

    // The input's live value and when it was last seen (OX1, 09 S141), at
    // the right of its row. Last seen ticks once a second while shown.
    property int _tick: 0
    Timer {
        interval: 1000
        repeat: true
        running: _root.visible
        onTriggered: _root._tick++
    }

    // Right end of a row: the live value and, on an axis input, Invert
    // (S161, Logical's writer-row Invert); the on/off box on a feedback row
    // (S153; usable while running, S155).
    Component {
        id: _rowExtras
        Loader {
            readonly property var rowModel: parent ? parent.rowModel : null
            readonly property bool feedback: !!rowModel && rowModel.rowKind === "feedback"
            readonly property bool wanted: !!item && item.wanted === true
            sourceComponent: feedback ? _feedbackOn : _inputExtras
        }
    }

    Component {
        id: _inputExtras
        RowLayout {
            id: _inputRow
            readonly property var rowModel: parent ? parent.rowModel : null
            readonly property bool canInvert: !!rowModel && rowModel.rowKind === "parent"
                                              && rowModel.canInvert === true
            readonly property bool wanted: canInvert || (!!_live.item && _live.item.wanted === true)
            spacing: Style.dp(10)
            Loader {
                id: _live
                readonly property var rowModel: _inputRow.rowModel
                visible: !!item && item.wanted === true
                Layout.alignment: Qt.AlignVCenter
                sourceComponent: _liveValue
            }
            CheckBox {
                actionId: "osc.row.invert"
                property bool ownsPress: true
                objectName: "oscRowInvert"
                visible: _inputRow.canInvert
                enabled: !_root.editorLocked
                Layout.alignment: Qt.AlignVCenter
                text: "Invert"
                checked: !!_inputRow.rowModel && _inputRow.rowModel.inverted === true
                onClicked: {
                    if (_inputRow.rowModel)
                        _layout.setInverted(_inputRow.rowModel.key, checked)
                }
            }
        }
    }

    Component {
        id: _feedbackOn
        CheckBox {
            actionId: "osc.feedback.enable"
            objectName: "oscFeedbackRowOn"
            readonly property var row: parent ? parent.rowModel : null
            readonly property bool wanted: true
            checked: !!row && !!row.enabled
            padding: 0
            onClicked: {
                if (row)
                    _layout.setFeedbackEnabled(row.key, checked)
            }
            PointerTip {
                text: "Send this feedback"
                show: parent.hovered
            }
        }
    }

    Component {
        id: _feedbackEditor
        OscFeedbackEditor {
            layout: _layout
        }
    }

    // "Released · last seen: never" until a message comes, then e.g.
    // "Pressed · last seen 3 s ago" (S141, D-OSC-ROW-NUMBERS); every input
    // row shows it. The text is the model's (liveLine); the live roles and
    // the tick re-read it.
    Component {
        id: _liveValue
        Label {
            objectName: "oscLiveValue"
            readonly property var row: parent ? parent.rowModel : null
            readonly property bool wanted: !!row && row.rowKind === "parent"
            text: {
                _root._tick
                if (!wanted)
                    return ""
                row.liveValue; row.lastSeenAt; row.liveSynthetic
                return String(_layout.liveLine(row.uid))
            }
            horizontalAlignment: Text.AlignRight
            color: Style.fgMuted
            font.pixelSize: Style.dp(12)
        }
    }

    // +---------------------------------------------------------------------
    // | Right-click menus

    property string _menuKey: ""
    property string _menuTitle: ""
    property string _menuUser: ""
    property string _menuGroup: ""
    property string _pendingGroup: ""
    property string _groupName: ""
    property bool _menuOnRow: false
    property bool _menuOnGroup: false
    property string _actionParent: ""
    property int _actionSeq: -1
    property string _actionTitle: ""

    function _openLayoutMenu(onRow, onGroup, item, px, py) {
        _menuOnRow = onRow
        _menuOnGroup = onGroup
        _pageMenu.openAt(item, px, py)
    }

    function _sameGroup(first, second) {
        var clean = (text) => String(text || "").split(/\s+/).filter(Boolean).join(" ").toLowerCase()
        return clean(first) === clean(second)
    }

    function _groupAs(name) {
        if (_picked.length === 1 && _menuGroup.length > 0 && !_sameGroup(_menuGroup, name)) {
            _pendingGroup = name
            _moveWarn.confirm(
                "Already in a Group",
                _menuTitle + " is already in " + _menuGroup + ". Move it to " + name + "?",
                "Move"
            )
            return
        }
        _layout.moveSelected(name)
    }

    function _renameRow() {
        _nameDialog.lastAccepted = _menuUser
        _nameDialog.text = _menuUser
        _nameDialog.visible = true
    }

    function _renameGroup() {
        _groupDialog.text = _groupName
        _groupDialog.visible = true
    }

    // Tools > History, only this input's saved changes ("parent:button:3").
    function _openHistory() {
        var parts = String(_menuKey).split(":")
        if (parts.length < 3)
            return
        Helpers.createComponent("DialogHistory.qml", {
            filter: JSON.stringify({
                device: "OSC",
                inputType: parts[1],
                inputId: parts[2],
                mode: uiState ? uiState.currentMode : "Default"
            })
        })
    }

    function _selectedKeys() {
        return _picked.length > 0 ? _picked.slice() : [_menuKey]
    }

    function _layoutMenuModel() {
        return ControlMenu.standardMenu(_root, {
            layout: _layout, kind: "osc", actionKey: "osc", pageTitle: "OSC", manyNoun: "inputs", rowSingleOnly: true,
            addAction: function() { _openNewPane(_menuKey, _menuTitle) },
            quickAfterAdd: function(st) {
                return st.many ? [] : [ControlMenu.actionRow(_root, "osc.row.addFeedback", "Add Feedback",
                                                             undefined, null, { row: _menuKey })]
            },
            quickBeforeHistory: function(st) {
                var q = []
                if (!st.many)
                    q.push(ControlMenu.actionRow(_root, "osc.row.changeAddress", "Change Address…",
                                                 undefined, null, { row: _menuKey }))
                q.push(ControlMenu.actionRow(_root, "osc.row.editSettings",
                                             st.many ? "Edit Settings of " + st.count + " Inputs…" : "Edit Settings…",
                                             undefined, null, { row: _menuKey }))
                if (!st.many) {
                    q.push(ControlMenu.actionRow(_root, "osc.row.copyForCompanion", "Copy for Companion",
                                                 undefined, null, { row: _menuKey }))
                    var key = _menuKey
                    if (_menuKey.indexOf(":axis:") >= 0)
                        q.push(MenuModel.number("Send Test Value", 0.5, -1, 1, "", function(v) {
                            Commands.runOwn(_root._actionOwner, "osc.row.sendTestValue", { row: key, value: v })
                        }, true, { step: 0.1, go: "Send", actionId: "osc.row.sendTestValue" }))
                    else
                        q.push(ControlMenu.actionRow(_root, "osc.row.sendTestPress", "Send Test Press",
                                                     undefined, null, { row: _menuKey }))
                }
                return q
            },
            quickEnd: function(st) {
                return st.onEmpty ? [ControlMenu.actionRow(_root, "osc.feedbackSettings", "Feedback settings…")] : []
            },
            clearNameEnabled: function(st) { return _menuUser.length > 0 && !st.many },
            rowItems: function(st) {
                return [ControlMenu.actionRow(_root, "osc.row.delete",
                                              st.many ? "Delete " + st.count + " inputs…" : "Delete…", true,
                                              { danger: true }, { row: _menuKey })]
            },
            sortSystemLabel: "By Address",
            extraSections: function(st) {
                return [
                    { at: "start", section: st.onRow && !st.many ? MenuModel.section("companion", "Companion feedback", [
                        ControlMenu.actionRow(_root, "osc.row.companionFeedback", "Key text", undefined, null,
                                              { row: _menuKey, kind: "text" }),
                        ControlMenu.actionRow(_root, "osc.row.companionFeedback", "Key color", undefined, null,
                                              { row: _menuKey, kind: "color" })
                    ]) : null },
                    { at: "afterGroup", section: st.locked ? null : MenuModel.section("add", "Add Inputs", [
                        ControlMenu.actionRow(_root, "osc.add", "Add…"),
                        ControlMenu.actionRow(_root, "osc.import", "Import…"),
                        ControlMenu.actionRow(_root, "osc.importTouchOsc", "From TouchOSC Layout…"),
                        ControlMenu.actionRow(_root, "osc.listen", "Listen"),
                        ControlMenu.actionRow(_root, "osc.clear", "Clear…", _devices.rowCount() > 0,
                                              { danger: true })
                    ]) }
                ]
            }
        })
    }

    ContextMenu {
        id: _pageMenu
        build: _root._layoutMenuModel
    }

    ContextMenu {
        id: _actionMenu
        menuWidth: Style.dp(220)
        build: function() {
            return ControlMenu.actionMenu({ kind: "osc", title: _root._actionTitle,
                page: _root, key: "osc", row: _root._actionParent, seq: _root._actionSeq })
        }
    }

    // A feedback row's menu: offered while running too (S155).
    ContextMenu {
        id: _feedbackMenu
        menuWidth: Style.dp(220)
        build: function() {
            var key = _root._fbKey
            return MenuModel.menu("osc-feedback", _root._fbTitle, [
                ControlMenu.actionRow(_root, "osc.feedback.open", "Open", undefined, null, { feedback: key }),
                ControlMenu.actionRow(_root, "osc.feedback.enable", _root._fbEnabled ? "Turn Off" : "Turn On",
                                      undefined, null, { feedback: key, enabled: !_root._fbEnabled }),
                ControlMenu.actionRow(_root, "osc.feedback.duplicate", "Duplicate", undefined, null, { feedback: key }),
                ControlMenu.actionRow(_root, "osc.feedback.delete", "Delete…", true, { danger: true },
                                      { feedback: key })
            ])
        }
    }

    // +---------------------------------------------------------------------
    // | Windows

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

    TextInputDialog {
        id: _addressDialog
        objectName: "oscAddressDialog"
        property string key: ""
        visible: false
        width: Style.dp(360)
        clearOnClick: false
        heading: "OSC address"
        validator: function(value) { return value.trim().length > 0 }
        onEdited: (value) => _root._checkAddress(value)
        onAccepted: (value) => {
            if (!_root.editorLocked)
                _root.changeAddress(key, value.trim())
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

    OscImportDialog {
        id: _importDialog
        deviceModel: _devices
        onAccepted: (text) => {
            if (!_root.editorLocked) {
                var result = _devices.importInputs(text)
                _message.show(result ? String(result) : "", false)
            }
        }
        onChooseFileRequested: _importPicker.open()
        // A TouchOSC layout's ticked controls (S162): the same add path.
        onTouchOscAccepted: (path, chosen) => {
            if (!_root.editorLocked) {
                var result = _devices.importTouchOsc(path, chosen)
                _message.show(result ? String(result) : "", false)
            }
        }
    }

    // Import's file: a .txt fills the box, a .tosc shows the preview (S162).
    FilePicker {
        id: _importPicker
        kind: "other"
        mode: "open"
        title: "Import OSC Inputs"
        nameFilters: ["OSC messages or TouchOSC layouts (*.txt *.tosc)",
                      "TouchOSC layouts (*.tosc)", "Text files (*.txt)", "All files (*)"]
        onPicked: (selected) => _importDialog.loadFile(selected.toString())
    }

    OscAddDialog {
        id: _addDialog
        objectName: "oscAdd"
        deviceModel: _devices
        applySettings: function(keys, changed) { return _layout.applySettings(keys, changed) }
        onAccepted: (settings) => {
            if (!_root.editorLocked)
                _devices.createConfiguredInput(settings)
        }
    }
}
