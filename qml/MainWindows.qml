// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's other windows: Module Setup (one at a time), the Device Mapping Editor,
// the Binding Flow Editor,
// Device Library and its row menus, Xbox Setup, Drivers, the Input Tester, Options pages and
// the tool windows; also closing a deleted device's windows.
// Part of Main.qml (_mainWindows); names it uses are the window's, found through the window's context.

import QtQuick

import Gremlin.Menus
import "helpers.js" as Helpers
import "device_library_open.js" as DeviceLibraryOpen

QtObject {
    function toggleVjoyViewer() {
        Helpers.toggleComponent("DialogInputViewer.qml")
    }

    // Left empty, Module Setup is made from DialogConfigureModule.qml; the QML test sets a
    // stand-in window here.
    property url _configureModuleOverride: ""

    // card: the card a card command came from; menu commands leave it out
    // and get the selected card. opener: the window that asked (the Binding Flow
    // Editor's Claim gate, 16 S72); Module Setup then belongs to that window, so it
    // comes forward on its own and the main window stays where it is. Left out, the
    // main window owns it.
    function openConfigureModule(direction, card, opener) {
        if (!card || !card.slug)
            card = _moduleModel.focusedCardMap()
        // Tools > Output (Input) Module Setup on a card of the other kind
        // opens the first device of the asked kind: an input stick's
        // module must not be saved as an output module.
        if (direction && card && card.slug && (card.direction || "source") !== direction)
            card = _moduleModel.firstCardMap(direction)
        // The Xbox output has no Module Setup (it claims nothing): its card
        // opens Xbox Setup instead (03 S38b). The Logical Device has none
        // (GL-146).
        if (card && (card.bus === "XInput" || card.tab === "xbox")) {
            openXboxSetup()
            return
        }
        if (card && card.tab === "logical")
            return
        if (direction && (!card || !card.slug))
            return
        var want = direction
        if (!want && card && card.direction === "dest")
            want = "dest"
        if (!want)
            want = "source"
        var name = card ? _mainDevices.cardDeviceName(card) : ""
        var guid = card ? (card.guid || "") : ""
        if (configureWin) {
            var old = configureWin
            if (old.deviceName === name && old.deviceGuid === guid && old.direction === want) {
                _ownedBy(old, opener)
                old.raise()
                old.requestActivate()
                return
            }
            // Another device: the open window's controls and photo belong to
            // its own device, so close it (it asks about unsaved changes
            // first) and open a fresh one. If it stays open, the user is
            // answering that question; leave it in front and open the asked
            // one once it closes (Discard, or Save then OK). Cancel drops
            // the request (03 S40).
            _setupRequest = { "from": old, "direction": direction, "card": card, "opener": opener }
            old.close()
            if (old.visible) {
                _dropSetupRequestOnCancel(old)
                _ownedBy(old, opener)
                old.raise()
                old.requestActivate()
                return
            }
            _setupRequest = null
            configureWin = null
        }
        // The one window Main.qml makes itself (the others are made by
        // helpers.js createHere): timed the same way (Response Times, 01 S205).
        var timing = typeof windowTrace !== "undefined" && windowTrace
        if (timing) {
            windowTrace.responseMark("window.first_frame", "Module Setup")
            windowTrace.responseBegin("window.open", "Module Setup")
        }
        try {
            _makeConfigureModule(want, name, guid, timing, opener)
        } finally {
            if (timing)
                windowTrace.responseEnd("window.open")
        }
    }

    // Raising a window raises its owner too, so the window that asked owns Module Setup.
    function _ownedBy(win, opener) {
        if (opener && win.transientParent !== opener)
            win.transientParent = opener
    }

    function _makeConfigureModule(want, name, guid, timing, opener) {
        var comp = _configureModuleOverride.toString() !== ""
            ? Qt.createComponent(_configureModuleOverride)
            : Qt.createComponent("DialogConfigureModule.qml")
        if (comp.status !== Component.Ready) {
            if (timing)
                windowTrace.responseDrop("window.first_frame", "Module Setup")
            console.log(comp.errorString())
            return
        }
        if (timing)
            windowTrace.responseBegin("window.create", "")
        var win = comp.createObject(_root, {
            "direction": want,
            "deviceName": name,
            "deviceGuid": guid,
            "moduleModel": _moduleModel
        })
        if (timing)
            windowTrace.responseEnd("window.create")
        if (!win) {
            if (timing)
                windowTrace.responseDrop("window.first_frame", "Module Setup")
            return
        }
        _ownedBy(win, opener)
        configureWin = win
        if (timing) {
            var painted = function() {
                win.frameSwapped.disconnect(painted)
                windowTrace.responseSince("window.first_frame", "Module Setup")
                windowTrace.memoryEvent("window-opened", "Module Setup")
            }
            win.frameSwapped.connect(painted)
        }
        // Runs after the window's own onClosing: a close it held open (to
        // ask about unsaved changes) keeps it.
        win.closing.connect(function(close) {
            if (close && !close.accepted)
                return
            var next = (_root._setupRequest && _root._setupRequest.from === win) ? _root._setupRequest : null
            if (next)
                _root._setupRequest = null
            Qt.callLater(function() {
                if (_root.configureWin === win)
                    _root.configureWin = null
                win.destroy()
                // The Memory row's close line, written after the release (01 S215, S199).
                if (typeof windowTrace !== "undefined" && windowTrace)
                    windowTrace.memoryEvent("window-closed", "Module Setup")
                if (typeof memoryRelease !== "undefined" && memoryRelease)
                    memoryRelease.request()
                if (next)
                    _root.openConfigureModule(next.direction, next.card, next.opener)
            })
        })
        win.show()
        win.raise()
        win.requestActivate()
    }

    // Cancel on the open window's unsaved-changes question keeps it and
    // drops the request for the other device.
    function _dropSetupRequestOnCancel(win) {
        var parts = win.contentData || win.data || []
        for (var i = 0; i < parts.length; i++) {
            var gate = parts[i]
            if (!gate || !gate.visible || typeof gate.ask !== "function" || !gate.cancelled)
                continue
            var drop = function() {
                gate.cancelled.disconnect(drop)
                if (_root._setupRequest && _root._setupRequest.from === win)
                    _root._setupRequest = null
            }
            gate.cancelled.connect(drop)
            return
        }
    }

    // Opens (or brings forward) the card's viewer; it never closes one that
    // is already open (the toolbar's Toggle buttons do that). The Xbox
    // output's live pads are on its Output View.
    function pairingForCard(card) {
        if (!card)
            return
        if (card.bus === "XInput" || card.tab === "xbox" || card.slug === "xbox")
            openOutputViewForCard(card)
        else
            Helpers.createComponent("DialogInputViewer.qml")
    }

    // Xbox Setup (D-XBOX-PADS): the ViGEmBus check and how many Xbox pads
    // are on. From the Xbox card's menu, the palette and the Xbox Output
    // View's "Open Xbox Setup".
    function openXboxSetup() {
        return Helpers.createComponent("DialogXboxSetup.qml")
    }

    // Tools › Drivers (06 S185); finishHidHide opens it on the second half
    // of a HidHide update (06 S186).
    function openDrivers(finishHidHide) {
        return Helpers.createComponent("WindowDrivers.qml",
                                       { finishHidHideOnOpen: finishHidHide === true })
    }

    function offerHidHideFinish() {
        if (!_driversAtStart.pendingHidHide)
            return
        var prompt = Helpers.createComponent("DialogDriverPrompt.qml", {
            title: "Finish the HidHide update, step 2 of 2",
            body: "The program will now install HidHide " + _driversAtStart.pendingVersion
                  + ". Windows will ask for administrator permission.",
            okText: "Install now",
            cancelText: "Later"
        })
        if (prompt)
            prompt.accepted.connect(function() { openDrivers(true) })
    }

    // The Xbox output's Output View (its card is always there).
    function openXboxOutputView() {
        var card = _moduleModel ? _moduleModel.cardMap("xbox") : null
        if (card && card.slug)
            openOutputViewForCard(card)
    }

    function closeDeletedDevice(card) {
        var name = card ? String(card.rawName || card.name || "").trim() : ""
        var guid = card ? String(card.guid || "") : ""
        if (name && (configTitleName === name || (uiState && String(uiState.currentDevice || "") === guid)))
            _mainDevices.closeWorkRoomNow()
        // Its windows close without asking: Save would write the deleted
        // device's module file again (07 Q7).
        var dropped = false
        var map = deviceMappingEditorWindow()
        if (map && (String(map.targetName || "") === name || String(map.targetGuid || "") === guid)) {
            dropped = deviceMappingEditorNeedsLeave()
            map._allowClose = true
            map.close()
        }
        var setup = configureWin
        if (setup && (String(setup.deviceName || "") === name || String(setup.deviceGuid || "") === guid)) {
            dropped = dropped || (typeof setup.hasUnsavedWork === "function" && setup.hasUnsavedWork())
            setup.allowClose = true
            setup.close()
        }
        if (dropped) {
            _notificationDialog.title = "Device Deleted"
            _notificationDialog.text = (name.length ? name : "The device") + " was deleted, so its open windows were closed without saving."
            _notificationDialog.open()
        }
    }

    function deviceMappingEditorWindow() {
        return Helpers.windowOf("DialogDeviceMappingEditor.qml")
    }

    function openDeviceMappingEditorForCard(card) {
        var name = ""
        var guid = ""
        if (card) {
            name = String(card.rawName || card.name || "")
            guid = String(card.guid || "")
        }
        name = name.trim()
        if (!name.length)
            return
        var existing = deviceMappingEditorWindow()
        if (existing && existing.openForDevice) {
            existing.openForDevice(name, guid)
            existing.show()
            existing.raise()
            existing.requestActivate()
            return
        }
        Helpers.createComponent("DialogDeviceMappingEditor.qml", {
            "targetName": name,
            "targetGuid": guid
        })
    }

    // For the command list (main_commands.js), which keeps no window list of
    // its own (helpers.js keeps one list for the whole program).
    function openTool(spec) {
        Helpers.createComponent(spec)
    }

    // The Device Library window (10 S2), on a device and one of its
    // pages ("save", "copy", "swap", "output") or on nothing ("", "", "").
    function openDeviceLibrary(deviceName, guid, action) {
        DeviceLibraryOpen.openDeviceLibrary(String(deviceName || ""), String(guid || ""),
                                            String(action || ""))
    }

    // The Device Library's row menus (10 S15, S44), for target {name, guid,
    // slug} (device_library_open.js toMain): Home's Delete Device, Module
    // Setup, Device Mapping Editor, Show on Home, and Device Bindings (S80).
    // Returns a Result as JSON text.
    function libraryAction(action, target) {
        var name = String(target.name || "")
        var card = _moduleModel.cardMap(String(target.slug || ""))
        if (action === "deleteDevice") {
            var raw = _moduleModel.deleteDevice(name, String(target.guid || ""))
            try {
                if (JSON.parse(raw).ok)
                    _root.closeDeletedDevice(card && card.slug ? card : { "rawName": name, "guid": target.guid })
            } catch (err) {}
            return raw
        }
        if (action === "history") {
            // 10 S56: Tools > History on this device, card or not: its
            // module file's changes (as Module Setup's History, 08 Q15)
            // and the Device Library's changes that list it.
            var guid = String(target.guid || "")
            Helpers.createComponent("DialogHistory.qml", {
                "filter": JSON.stringify({ "ofDevice": {
                    "deviceId": String(_moduleModel.deviceIdFor(guid, name) || ""),
                    "guid": guid,
                    "name": name
                } }),
                "filterLabel": String(target.shown || name)
            })
            return JSON.stringify({ "ok": true })
        }
        if (action === "editBindings" && _mainDevices.deviceKindOf(target.guid) === "logical") {
            openLogicalDevice()
            _mainDevices.comeToFront()
            return JSON.stringify({ "ok": true })
        }
        if (!card || !card.slug)
            return JSON.stringify({ "ok": false, "error": (target.shown || name) + " has no card on Home." })
        if (action === "moduleSetup")
            _root.openConfigureModule(card.direction === "dest" ? "dest" : "source", card)
        else if (action === "deviceMappingEditor")
            _root.openDeviceMappingEditorForCard(card)
        else if (action === "home")
            _mainDevices.showCardOnHome(card)
        else if (action === "editBindings") {
            openDeviceBindingsForCard(card)
            _mainDevices.comeToFront()
        } else
            return JSON.stringify({ "ok": false, "error": "Unknown action " + action })
        return JSON.stringify({ "ok": true })
    }

    // The same, with properties (Tools > History shows everything, even
    // when it is open on one device's changes).
    // Every tool window is made here (Helpers.createComponent from any window
    // calls this): its QML context and closing handler belong to this window,
    // which lives as long as the program, not to the window that opened it.
    function makeToolWindow(spec, properties) {
        return Helpers.createHere(spec, properties)
    }

    function openToolWith(spec, properties) {
        Helpers.createComponent(spec, properties)
    }

    // Options on one of its "This profile" pages (the palette's Options rows, 88).
    function openOptionsPage(id) {
        Commands.trigger("tools.options")
        var options = Helpers.windowOf("DialogOptions.qml")
        if (options && typeof options.showPage === "function")
            options.showPage(String(id))
    }

    function openBlankDeviceMappingEditor() {
        var existing = deviceMappingEditorWindow()
        if (existing && existing.openBlank) {
            existing.openBlank()
            return
        }
        Helpers.createComponent("DialogDeviceMappingEditor.qml", {
            "targetName": "",
            "targetGuid": ""
        })
    }

    // The Binding Flow Editor (16 S141, S142): one window, made when it is closed and raised
    // when it is open. A control (device guid, "<type> <id>", mode) shows that control, none
    // shows the window as it was left. Answers "" when done, else the editor's {error, code} object.
    function openBindingFlowEditor(device, control, mode) {
        var win = Helpers.createHere("WindowBindingFlowEditor.qml", {})
        if (!win)
            return { error: "The Binding Flow Editor could not be opened.", code: "not_ready" }
        if (String(control || "").length > 0)
            return win.showControl(String(device || ""), String(control), String(mode || "")) || ""
        win.showEverything()
        return ""
    }

    // The Action Library window (16 S151; 01 S258): one window, made when it is closed and raised when it is
    // open. A row (its key or its shown name) is selected when given (S161: the (i) on a panel row).
    // Answers "" when done, else the window's {error, code} object.
    function openActionLibrary(row) {
        var win = Helpers.createHere("WindowActionLibrary.qml", {})
        if (!win)
            return { error: "The Action Library could not be opened.", code: "not_ready" }
        if (String(row || "").length > 0)
            return win.selectRow(String(row)) || ""
        return ""
    }

    function deviceMappingEditorNeedsLeave() {
        var w = deviceMappingEditorWindow()
        if (!w)
            return false
        if (!w.editing)
            return false
        if (typeof w.isDirty !== "function")
            return false
        return w.isDirty()
    }

    function openInputTester() {
        var message = _inputTesterLink.launch()
        if (message.length) {
            _notificationDialog.title = "Input Tester"
            _notificationDialog.text = message
            _notificationDialog.open()
        }
    }
}
