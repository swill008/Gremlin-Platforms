// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The open ids of the main window's pages and editors (13 S143, setting 28 a): the list beside
// main_commands.js's one command list. Each page (Home, the Keyboard, Output View, Logical Device,
// OSC and Device Bindings pages and the Xbox Output View) and each editor (Sensitivity)
// has one entry: its id, what it is, the arguments it needs and how to open it. The menu, the shortcuts and the command palette never read this list; only the
// control API does, through its own two Backend calls (Main.qml's _apiOpenIdList /
// _apiOpenIdRun, handed to backend.setOpenIdBridge; `commands` lists the ids as open_ids,
// `window.open {id, args?}` opens one and answers when it shows). They are never menu
// commands, so `command.run` on one is not_found. The Device Mapping Editor and Calibration
// keep their window ids (tools.deviceMappingEditor, tools.calibration).
//
// A page that has a page file in MainPageHost.qml must have an entry whose `file` names it
// (test/unit/test_open_ids.py fails on a page with no open id).
// Code-behind for Main.qml (imported without .pragma library): it uses the window's ids and
// functions directly, as main_commands.js does.

.import "helpers.js" as Helpers
.import "sensitivity_open.js" as SensitivityOpen

function _onTab(tab) {
    return !!uiState && uiState.currentRoom === "configuration" && uiState.currentTab === tab
}

// A device's card among the source cards or the destination cards, by its id (guid, any case,
// braces or not) or its shown name without case (13 S124: the key first, then the name), as
// bindings.list and the Binding Flow Editor's open take the device.
function _deviceCard(direction, device) {
    var list = _mainDevices.deviceStepList(direction)
    var guid = _mainDevices.plainGuid(device)
    for (var i = 0; i < list.length; ++i) {
        if (guid.length && _mainDevices.plainGuid(list[i].card.guid) === guid)
            return list[i].card
    }
    var want = String(device || "").toLowerCase()
    for (var j = 0; j < list.length; ++j) {
        if (String(list[j].label).toLowerCase() === want)
            return list[j].card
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

// The open ids as Backend.open_id_list reads them: [{id, kind, args}] in this list's order.
function list() {
    return _entries.map(function(e) {
        return { id: e.id, kind: e.kind, args: e.args.slice() }
    })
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
