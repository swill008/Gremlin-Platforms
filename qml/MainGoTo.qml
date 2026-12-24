// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's Search: opening the Search window, and showing a Search result where it
// lives (the open profile, another profile, the Device Library, a device's own page).
// Part of Main.qml (_mainGoTo); names it uses are the window's, found through the window's context.

import QtQuick

import "helpers.js" as Helpers
import "control_menu.js" as ControlMenu

QtObject {
    // Search (D-01-SEARCH-INDEX): the one Search window, raised when open,
    // with textOrQuery in its box: text as it is ('vjoy:"2 button 30"'), or
    // an old-style query dict as prefix text (control_menu.js searchTextOf).
    // Nothing (null): the window as it was left.
    function openSearch(textOrQuery) {
        var win = Helpers.createComponent("DialogSearch.qml")
        var text = ControlMenu.searchTextOf(textOrQuery)
        if (win && text.length) {
            if (typeof win.searchFor === "function")
                win.searchFor(text)
            else if (typeof win.fill === "function")
                win.fill(text)
        }
        return win
    }

    // The device's name as Search knows it (device:"<name>"), by guid.
    function searchDeviceName(guid) {
        if (uiState && _mainDevices.plainGuid(guid) === _mainDevices.plainGuid(uiState.logicalDeviceGuid))
            return "Logical Device"
        return _mainDevices.cardDeviceName(_cardForGuid(guid))
    }

    // A Search result (a SearchRow's fields, core search_index.rs) shown
    // where it lives: "open" in the open profile (goToBinding); "profile",
    // another profile file: unsaved changes asked about first (Save /
    // Discard / Cancel), then that file opened and the row shown; "library":
    // the Device Library on that device's setup. False when nothing is done.
    function goToSearchRow(row) {
        if (!row)
            return false
        var source = String(row.source || "")
        var title = String(row.custom_name || row.input_label || "")
        var go = function() {
            goToBinding(row.device_guid, row.mode, row.input_type, row.input_id,
                        row.binding_index, title, row.device_name)
        }
        if (source === "library") {
            openDeviceLibrary(String(row.device_name || ""), String(row.device_guid || ""), "")
            return true
        }
        if (source === "open") {
            go()
            return true
        }
        if (source !== "profile" || !backend)
            return false
        var path = String(row.source_path || "")
        if (!path.length)
            return false
        if (_mainSearch.samePath(path, backend.profilePath())) {
            go()
            return true
        }
        askBoxSettings(function() {
            leaveDisplayThen(function() {
                guardUnsavedChanges(function() {
                    // An old-layout file goes to the update window first (16 Q69).
                    loadProfileByPerson(path)
                    // Only once that file is the open profile (a file that
                    // didn't load leaves the old one, and its error).
                    if (_mainSearch.samePath(path, backend.profilePath()))
                        Qt.callLater(go)
                })
            })
        })
        return true
    }

    // title: the row's name (kept for the callers; the row is shown and flashed, not opened).
    // deviceName (optional): the result's device name, for a device with no
    // card on Home (stub cards hidden, so it has no input module).
    function goToBinding(deviceGuid, mode, inputType, inputId, bindingIndex, title, deviceName) {
        if (!uiState)
            return
        var guid = String(deviceGuid || "")
        var kind = _mainDevices.deviceKindOf(guid)
        if (!kind.length) {
            var named = String(deviceName || "").trim()
            if (named.length)
                _tellNoInputModule({ "rawName": named, "guid": guid })
            return
        }
        var open = goToHandlers[kind]
        if (!open)
            return
        var card = kind === "logical" ? null : _cardForGuid(guid)
        // No input module (a stub card): its page has no rows to show, so
        // say so (gap SEARCH-NO-MODULE, S166).
        var bare = !!(card && card.isStub)
        leaveDisplayThen(function() {
            var name = String(mode || "")
            if (name.length) {
                if (backend)
                    backend.selectMode(name)
                else
                    uiState.setCurrentMode(name)
            }
            open(card, guid)
            if (bare) {
                _tellNoInputModule(card)
                return
            }
            _goTo = { key: _mainSearch.rowKeyOf(inputType, inputId), mode: name,
                      tries: 0, shown: 0 }
            _goToTimer.restart()
        })
    }

    // A Search result's device has no input module (a stub card, or no
    // card at all): says so, with Open Device Mapping Editor on that device.
    function _tellNoInputModule(card) {
        var name = _mainDevices.cardDeviceName(card) || "This device"
        _dialogs.noModuleGate.confirmThen("No Input Module",
            name + " has no input module, so its bindings can't be shown here.",
            "Open Device Mapping Editor",
            function() {
                openDeviceMappingEditorForCard({ "name": name, "guid": String(card.guid || "") })
            })
        _dialogs.noModuleGate.cancelText = "Close"
    }
}
