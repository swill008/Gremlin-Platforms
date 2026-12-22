// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The open ids of the main window's pages and editors (13 S143, setting 28 a): the list beside
// main_commands.js's one command list. Each page (Home, the Keyboard, Output View, Logical Device,
// OSC and Device Bindings pages and the Xbox Output View) and each editor (a binding's action
// editor, Sensitivity) has one entry: its id, what it is, the arguments it needs and how to
// open it. The menu, the shortcuts and the command palette never read this list; only the
// control API does (Main.qml's _apiCommandList / _apiRunCommand: `commands` lists the ids,
// `window.open {id, args?}` opens one and answers when it shows). The Device Mapping Editor
// and Calibration keep their window ids (tools.deviceMappingEditor, tools.calibration).
//
// A page that has a page file in MainPageHost.qml must have an entry whose `file` names it
// (test/unit/test_open_ids.py fails on a page with no open id).
// Code-behind for Main.qml (imported without .pragma library): it uses the window's ids and
// functions directly, as main_commands.js does.

.import "helpers.js" as Helpers
.import "sensitivity_open.js" as SensitivityOpen

// The group the control API's command list gives these rows (app/src/shell/window_calls.rs
// OPEN_GROUP); the run id of one is OPEN_GROUP + JSON {id, args}.
var OPEN_GROUP = "open-id:"

function _onTab(tab) {
    return !!uiState && uiState.currentRoom === "configuration" && uiState.currentTab === tab
}

// A device's card by its shown name, among the source cards or the destination cards.
function _deviceCard(direction, name) {
    var list = _mainDevices.deviceStepList(direction)
    var want = String(name || "").toLowerCase()
    for (var i = 0; i < list.length; ++i) {
        if (String(list[i].label).toLowerCase() === want)
            return list[i].card
    }
    return null
}

// True when the device page of this card is the page shown.
function _cardShows(card) {
    return !!card && _onTab(card.tab || "physical")
        && _mainDevices.cardDeviceName(card) === configTitleName
}

// The open ids: page = the page's file in MainPageHost.qml ("" for an editor); args = the
// argument names, all required; open(a) acts, shows(a) says whether it now shows.
var _entries = [
    { id: "page.home", kind: "page", file: "StatusPage.qml", args: [],
      open: function(a) { _mainPages.showPage("home") },
      shows: function(a) { return !uiState || uiState.currentRoom === "status" } },
    { id: "page.keyboard", kind: "page", file: "KeyboardPage.qml", args: [],
      open: function(a) { _mainPages.showPage("keyboard") },
      shows: function(a) { return _onTab("keyboard") } },
    { id: "page.osc", kind: "page", file: "OscPage.qml", args: [],
      open: function(a) { _mainPages.showPage("osc") },
      shows: function(a) { return _onTab("osc") } },
    { id: "page.logicalDevice", kind: "page", file: "LogicalPage.qml", args: [],
      open: function(a) { _mainPages.openLogicalDevice() },
      shows: function(a) { return _onTab("logical") } },
    { id: "page.deviceBindings", kind: "page", file: "DeviceBindingsPage.qml", args: ["device"],
      open: function(a) { _mainPages.openDeviceBindingsForCard(_deviceCard("source", a.device)) },
      shows: function(a) { return _cardShows(_deviceCard("source", a.device)) } },
    { id: "page.outputView", kind: "page", file: "OutputModuleView.qml", args: ["device"],
      open: function(a) { _mainPages.openOutputViewForCard(_deviceCard("dest", a.device)) },
      shows: function(a) { return _cardShows(_deviceCard("dest", a.device)) } },
    { id: "page.xboxOutputView", kind: "page", file: "XboxDevice.qml", args: [],
      open: function(a) { _mainPages.showPage("xboxView") },
      shows: function(a) { return _onTab("xbox") } },
    { id: "editor.bindingAction", kind: "editor", file: "", args: ["device", "binding"],
      open: function(a) { return _openBindingAction(a) },
      shows: function(a) { return _bindingActionShows(a) } },
    { id: "editor.sensitivity", kind: "editor", file: "", args: ["device"],
      open: function(a) { _openSensitivity(a) },
      shows: function(a) { return _sensitivityShows() } }
]

function _entry(id) {
    for (var i = 0; i < _entries.length; ++i) {
        if (_entries[i].id === id)
            return _entries[i]
    }
    return null
}

// The rows the control API's command list carries beside the menu commands: the argument
// names are the row's text.
function rows() {
    return _entries.map(function(e) {
        return { id: e.id, text: e.args.join(","), group: OPEN_GROUP + e.kind, window: false }
    })
}

// A binding's action editor: the device's page first, then the input's row opened in the
// page's action pane. A page that is not showing yet answers false (the caller may try again).
function _openBindingAction(a) {
    var card = _deviceCard("source", a.device)
    if (!card)
        return false
    if (!_cardShows(card)) {
        _mainPages.openDeviceBindingsForCard(card)
        if (!_cardShows(card))
            return false
    }
    var page = currentPageItem
    var tree = page ? _mainSearch.treeIn(page) : null
    if (!tree || !page.actionPane)
        return false
    var found = tree.rowsNamed(a.binding, ["parent"])
    if (found.length !== 1)
        return false
    page.actionPane.openAt(found[0].key, -1, found[0].title)
    return true
}

function _bindingActionShows(a) {
    var card = _deviceCard("source", a.device)
    var page = currentPageItem
    if (!_cardShows(card) || !page || !page.actionPane)
        return false
    var tree = _mainSearch.treeIn(page)
    var found = tree ? tree.rowsNamed(a.binding, ["parent"]) : []
    return found.length === 1 && page.actionPane.paneKey === found[0].key
}

// Sensitivity for every axis of the device (sensitivity_open.js; one window, re-used).
function _openSensitivity(a) {
    var card = _deviceCard("source", a.device)
    if (card)
        SensitivityOpen.forDevice(String(card.guid || ""), _mainDevices.cardDeviceName(card))
}

function _sensitivityShows() {
    var win = Helpers.windowOf("SensitivityWindow.qml")
    return !!win && win.visible === true
}

// Opens one by id with its arguments ({id, args}, as the control API sends them); true once it
// shows. A device that has no card, or an id that is not here, is false.
function run(spec) {
    var e = _entry(String(spec && spec.id || ""))
    if (!e)
        return false
    var a = (spec && spec.args) || {}
    if (e.args.some(function(n) { return String(a[n] === undefined ? "" : a[n]).length === 0 }))
        return false
    var opened = e.open(a)
    if (opened === false)
        return false
    return e.shows(a) === true
}
