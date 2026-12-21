// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: reading the keybinds and the lists again (settings, keybinds, areas, devices, modes), clearing what an earlier read left on show.
// Part of Main.qml (_reload); names it uses are the window's, found through the window's context.
// Used by: Banners, CommandActions, FilesLogic, HardwareLogic, KeybindsLogic, Main, MissingDevices, ReplyHandler, WindowActions.

import QtQuick

QtObject {
    function loadDevices() {
        var d = _j(plugin.devices())
        _devices = Array.isArray(d) ? d : (d.devices || [])
        loadFeeds()
    }

    function loadFeeds() {
        if (typeof plugin.vjoyFeeds !== "function") return
        var f = _parseOr(plugin.vjoyFeeds(), null)
        _feeds = (f && f.ok) ? f : null
    }

    function refreshLinks() {
        try {
            _linked = JSON.parse(plugin.linkedBindings())
        } catch (e) {
            _linked = []
        }
        ask("changes", _kbCode.kbArgs({ linked: _linked }), "changes")
    }

    function loadArea() {
        if (_lists[area] === undefined)
            ask("list_commands", _kbCode.kbArgs({ area: area }), "list", area)
        else
            _rowsCode.rebuild()
    }

    function reloadAll() {
        loadDevices()
        clearRead()
        _readKnown = false
        _error = ""
        ask("settings", {}, "settings")
        ask("keybinds", {}, "keybinds")
        ask("areas", _kbCode.kbArgs({}), "areas")
        ask("vjoy_order", {}, "order")
        refreshLinks()
        loadArea()
        _loadModes()
        loadMyDevices()
        _devicesText = plugin.devices()
        askExtras()
    }

    // The pieces that depend on the keybinds on show: hardware, missing devices, conflicts,
    // snapshots.
    function askExtras() {
        ask("hardware", _kbCode.kbArgs({}), "hardware")
        askMissing()
        ask("conflicts", _kbCode.kbArgs({}), "conflicts")
        ask("accepted_unbound", _kbCode.kbArgs({}), "acceptedUnbound")
        ask("snapshots", {}, "snapshots")
    }

    // S52: remember Elite's current load report as seen; the banner turns grey.
    function dismissReport() {
        var sig = _missing.logSignature
        if (sig) ask("dismiss_report", { signature: sig }, "dismissed")
    }

    function askMissing() {
        ask("device_check", _kbCode.kbArgs({}), "missing")
    }

    // Elite's files were written (a restore): read everything again, keeping the open groups,
    // the Find text and the picked command.
    function afterFilesWritten() {
        _lists = ({})
        ask("keybinds", {}, "keybinds")
        ask("areas", _kbCode.kbArgs({}), "areas")
        loadArea()
        refreshLinks()
        askExtras()
    }

    function afterMakeActive() {
        ask("keybinds", {}, "keybinds")
        ask("settings", {}, "settings")
        refreshLinks()
        askExtras()
    }

    function quietReload() {
        _lists = ({})
        ask("keybinds", {}, "keybinds")
        ask("settings", {}, "settings")
        ask("areas", _kbCode.kbArgs({}), "areas")
        loadArea()
        refreshLinks()
        askExtras()
    }

    // Nothing from an earlier read stays on show (gripe 6).
    function clearRead() {
        _areaCounts = ({})
        _lists = ({})
        _groupInfo = ({})
        _changed = []
        _commandList.rows.clear()
        clearSel()
        _readOk = false
    }

    function clearSel() {
        _sel = null
        _preview = null
        _request = null
        _inUse = null
        _inUseOk = false
    }

    function loadMyDevices() {
        try {
            _myDevices = JSON.parse(plugin.devices())
        } catch (e) {
            _myDevices = []
        }
    }

    function _loadModes() {
        try {
            _modes = JSON.parse(plugin.modes())
        } catch (e) {
            _modes = { current: "", all: [] }
        }
        var i = _modes.all.indexOf(_modes.current)
        _mapPanel.modeBox.currentIndex = i < 0 ? 0 : i
    }
}
