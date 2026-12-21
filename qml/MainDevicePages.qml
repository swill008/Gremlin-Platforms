// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's device pages: Logical Device, the OSC Monitor, Device Bindings for a card
// or the focused card, the device list under the title, Home, and the Xbox Output View.
// Part of Main.qml (_mainPages); names it uses are the window's, found through the window's context.

import QtQuick
import QtQuick.Controls

QtObject {
    function openLogicalDevice() {
        if (uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "logical")
            return
        // Home has no unsaved device pane. Do not wait on hidden leave dialogs.
        if (!uiState || uiState.currentRoom !== "configuration") {
            _mainDevices.openLogicalDeviceNow()
            return
        }
        leaveDisplayThen(function() { _mainDevices.openLogicalDeviceNow() })
    }

    function openOscMonitor() {
        if (!uiState)
            return
        var card = _cardForGuid(uiState.oscDeviceGuid) || _moduleModel.cardMap("osc")
        var page = _mainPanes.oscPane()
        if (page && uiState.currentRoom === "configuration" && uiState.currentTab === "osc") {
            page.showMonitor()
            return
        }
        _oscMonitorWanted = true
        if (card)
            openDeviceBindingsForCard(card)
    }

    function openDeviceBindingsForCard(card) {
        if (!uiState || !card)
            return
        var name = _mainDevices.cardDeviceName(card)
        var direction = card.direction || "source"
        if (uiState.currentRoom === "configuration" && configTitleName === name && configDirection === direction) {
            _mainDevices.applyDisplayPanel()
            return
        }
        leaveDisplayThen(function() { _mainDevices.openDeviceBindingsNow(card) })
    }

    function openDeviceListData() {
        if (!deviceListOffered)
            return false
        var list = _mainDevices.deviceStepList("source")
        // The pile's leader stands for its members, as < and > count them.
        var current = "logical"
        if (configDirection !== "logical" && list.length)
            current = String(list[_mainDevices.moduleIndex(list.map(function(e) { return e.slug }),
                                                          String(_moduleModel.focusedSlug || ""))].slug)
        // The Logical Device is a choice here; < and > still step through the list only.
        if (!list.some(function(e) { return e.slug === "logical" }))
            list.push({ slug: "logical", card: null, label: "Logical Device" })
        _deviceChoices = list
        _deviceChoiceCurrent = current
        return true
    }

    function openDeviceList() {
        if (!openDeviceListData())
            return
        var anchor = _pageHost.title.configTitle.visible ? _pageHost.title.configTitle : _pageHost.title.deviceListArrow
        _pageHost.title.deviceMenu.popup(anchor, 0, anchor.height)
    }

    // The device chosen in the list under the title.
    function chooseDevice(card) {
        if (!card)
            openLogicalDevice()
        else if (card.slug)
            openDeviceBindingsForCard(card)
    }

    // The same choice by the device's shown name (the action's row argument).
    function chooseDeviceByName(name) {
        if (!openDeviceListData())
            return
        var want = String(name).toLowerCase()
        for (var i = 0; i < _deviceChoices.length; ++i) {
            if (String(_deviceChoices[i].label).toLowerCase() === want) {
                chooseDevice(_deviceChoices[i].card)
                return
            }
        }
    }

    // 13 S119: action.list {page} shows one of this window's pages first, as its own
    // menu command does; false when there is no such page (or it needs a device: an
    // Output View opens from its card's action).
    function showPage(pageKey) {
        switch (String(pageKey)) {
        case "home":
            closeWorkRoom()
            return true
        case "bindings":
            openDeviceBindingsForFocus()
            return true
        case "logical":
            openLogicalDevice()
            return true
        case "keyboard":
        case "osc": {
            var card = _moduleModel ? _moduleModel.cardMap(String(pageKey)) : null
            if (!card)
                return false
            openDeviceBindingsForCard(card)
            return true
        }
        case "xboxView": {
            var pad = _moduleModel ? _moduleModel.cardMap("xbox") : null
            if (!pad || !pad.slug)
                return false
            openXboxOutputView()
            return true
        }
        default:
            return false
        }
    }

    function cycleDeviceBindings(step) {
        _mainDevices.cycleModules("source", step)
    }

    function cycleOutput(step) {
        _mainDevices.cycleModules("dest", step)
    }

    function claimUnclaimedForCard(card) {
        if (!card)
            return
        _homeClaim.deviceName = String(card.rawName || card.name || "")
        _homeClaim.guid = String(card.guid || "")
        _homeClaim.claimNotClaimed()
    }

    function openOutputViewForCard(card) {
        openDeviceBindingsForCard(card)
    }

    // Menu commands act on the selected card (the Home page's focus).
    function openDeviceBindingsForFocus() {
        var card = _moduleModel.focusedCardMap()
        if (card && card.slug)
            openDeviceBindingsForCard(card)
        else if (uiState)
            uiState.setCurrentRoom("configuration")
    }

    function closeWorkRoom() {
        leaveDisplayThen(function() { _mainDevices.closeWorkRoomNow() })
    }
}
