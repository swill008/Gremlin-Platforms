// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's device pages: which device a page shows (its title,
// focused card, direction and Appearance panel), the order < and > step
// through, Home's card shown, and the plain going to a page once the open
// panes have had their say (Main.qml's leaveDisplayThen).
// Part of Main.qml (_mainDevices); names it uses are the window's, found through the window's context.

import QtQuick
import Gremlin.Style

QtObject {
    function plainGuid(text) {
        return String(text || "").toUpperCase().replace(/[{}-]/g, "")
    }

    // The card's device name (its folder is found from it and its id).
    function cardDeviceName(card) {
        if (!card)
            return ""
        return card.rawName || card.name || ""
    }

    function panelDeviceId() {
        var guid = uiState ? String(uiState.currentDevice || "") : ""
        if (guid.length)
            return guid
        return configTitleName
    }

    function applyDisplayPanel() {
        var id = panelDeviceId()
        _root._panelDevice = id
        _root._panelReady = false
        if (configDirection === "dest")
            _root.outputViewPanel = id.length ? _windowPlacement.displayPanelOpen("output", id) : true
        _root._panelReady = true
    }

    function openLogicalDeviceNow() {
        if (!uiState)
            return
        _root._panelReady = false
        _root.configTitleName = "Logical Device"
        _root.configDirection = "logical"
        refreshSourceModuleCount()
        uiState.setCurrentDevice(uiState.logicalDeviceGuid)
        uiState.setCurrentTab("logical")
        uiState.setCurrentRoom("configuration")
    }

    function openDeviceBindingsNow(card) {
        if (!uiState || !card)
            return
        _root._panelReady = false
        _moduleModel.setFocus(card.slug)
        _root.configTitleName = cardDeviceName(card)
        refreshDestBound()
        _root.configDirection = card.direction || "source"
        uiState.setCurrentDevice(card.guid)
        uiState.setCurrentTab(card.tab || "physical")
        uiState.setCurrentRoom("configuration")
        applyDisplayPanel()
        refreshSourceModuleCount()
        // The page shows the new device at once, not after the deferred
        // sync (SHAKE-STRESS-09); the later call then changes nothing.
        syncDeviceBindingsPage()
    }

    // The device under the open Device Bindings page can change without a card
    // click: an unplugged stick with no module moves the page to the first
    // stick left, or to the Logical Device when none is (UIState, 02 S33); one
    // with a module keeps the page and any open action draft. The page then
    // belongs to that device: title, focused card, direction and panels
    // (05 S105).
    function followShownDevice() {
        if (!uiState || uiState.currentRoom !== "configuration")
            return
        if (uiState.currentTab === "logical") {
            if (configDirection !== "logical") {
                _root._panelReady = false
                _root.configTitleName = "Logical Device"
                _root.configDirection = "logical"
            }
            return
        }
        if (uiState.currentTab !== "physical")
            return
        var card = _cardForGuid(uiState.currentDevice)
        if (!card || !card.slug)
            return
        var focused = _moduleModel.focusedCardMap()
        if (focused && focused.slug === card.slug && configTitleName === cardDeviceName(card))
            return
        openDeviceBindingsNow(card)
    }

    function closeWorkRoomNow() {
        if (!uiState)
            return
        _root._panelReady = false
        _root.configTitleName = ""
        _root.configDirection = ""
        uiState.setCurrentRoom("status")
        uiState.setCurrentTab("physical")
    }

    function moduleIndex(slugs, focus) {
        var index = 0
        for (var i = 0; i < slugs.length; ++i) {
            if (String(slugs[i]) === focus)
                return i
            var members = _moduleModel.pileMembers(slugs[i]) || []
            for (var m = 0; m < members.length; ++m) {
                if (String(members[m]) === focus)
                    return i
            }
        }
        return index
    }

    // The devices < and > step through, in their order (the Logical Device
    // page is a step of the input cycle, to-do 132), each named as the page
    // title names it (the user's name, 10 S7). The list under the title
    // shows these same entries (to-do 85).
    function deviceStepList(direction) {
        var slugs = _moduleModel ? (_moduleModel.pileLeaders(direction) || []) : []
        var list = []
        for (var i = 0; i < slugs.length; ++i) {
            var card = _moduleModel.cardMap(slugs[i])
            if (card && card.slug)
                list.push({ slug: String(slugs[i]), card: card,
                            label: _moduleModel.shownName(String(card.guid || ""), cardDeviceName(card)) })
        }
        return list
    }

    function cycleModules(direction, step) {
        var shown = configDirection === "logical" ? "source" : configDirection
        if (shown !== direction || !_moduleModel)
            return
        var list = deviceStepList(direction)
        if (list.length < 2)
            return
        var focus = configDirection === "logical" ? "logical"
                                                  : String(_moduleModel.focusedSlug || "")
        var index = moduleIndex(list.map(function(e) { return e.slug }), focus)
        openDeviceBindingsForCard(list[(index + step + list.length) % list.length].card)
    }

    // The device kind of a guid: "logical" or its card's tab; "" when no
    // card shows it.
    function deviceKindOf(guid) {
        if (uiState && plainGuid(guid) === plainGuid(uiState.logicalDeviceGuid))
            return "logical"
        var card = _cardForGuid(guid)
        return card ? String(card.tab || "physical") : ""
    }

    function comeToFront() {
        if (!_root.visible)
            _root.show()
        _root.raise()
        _root.requestActivate()
    }

    // Show on Home: the main window in front, on Home, with that card
    // selected and scrolled into view.
    function showCardOnHome(card) {
        if (uiState && uiState.currentRoom !== "status")
            uiState.setCurrentRoom("status")
        _moduleModel.setFocus(card.slug)
        comeToFront()
        Qt.callLater(function() {
            var page = _pageHost.statusLoader.item
            var item = page && page.cardBySlug ? page.cardBySlug(card.slug) : null
            var flick = item ? item.parent : null
            while (flick && flick.contentY === undefined)
                flick = flick.parent
            if (!flick)
                return
            var at = item.mapToItem(flick.contentItem, 0, 0)
            if (at.y >= flick.contentY && at.y + item.height <= flick.contentY + flick.height)
                return
            var most = Math.max(0, flick.contentHeight - flick.height)
            flick.contentY = Math.min(most, Math.max(0, at.y - Style.dp(12)))
        })
    }
}
