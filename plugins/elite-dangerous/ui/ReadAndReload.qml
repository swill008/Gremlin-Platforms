// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: reading the keybinds and the lists again (settings, keybinds, areas, devices, modes), clearing what an earlier read left on show.
// Part of Main.qml (_reload); names it uses are the window's, found through the window's context.

import QtQuick
import Gremlin.Menus
import Gremlin.Style

QtObject {
    function _loadDevices() {
        var d = _j(plugin.devices())
        _devices = Array.isArray(d) ? d : (d.devices || [])
        _loadFeeds()
    }

    function _loadFeeds() {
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
        ask("changes", _kbCode._kbArgs({ linked: _linked }), "changes")
    }

    function loadArea() {
        if (_lists[area] === undefined)
            ask("list_commands", _kbCode._kbArgs({ area: area }), "list", area)
        else
            _rowsCode.rebuild()
    }

    function reloadAll() {
        _loadDevices()
        _clearRead()
        _readKnown = false
        _error = ""
        ask("settings", {}, "settings")
        ask("keybinds", {}, "keybinds")
        ask("areas", _kbCode._kbArgs({}), "areas")
        ask("vjoy_order", {}, "order")
        refreshLinks()
        loadArea()
        _loadModes()
        _loadMyDevices()
        _devicesText = plugin.devices()
        _askExtras()
    }

    // The pieces that depend on the keybinds on show: hardware, missing devices, conflicts,
    // snapshots.
    function _askExtras() {
        ask("hardware", _kbCode._kbArgs({}), "hardware")
        _askMissing()
        ask("conflicts", _kbCode._kbArgs({}), "conflicts")
        ask("accepted_unbound", _kbCode._kbArgs({}), "acceptedUnbound")
        ask("snapshots", {}, "snapshots")
    }

    // S52: remember Elite's current load report as seen; the banner turns grey.
    function dismissReport() {
        var sig = _missing.logSignature
        if (sig) ask("dismiss_report", { signature: sig }, "dismissed")
    }

    function _askMissing() {
        ask("device_check", _kbCode._kbArgs({}), "missing")
    }

    // Elite's files were written (a restore): read everything again, keeping the open groups,
    // the Find text and the picked command.
    function _afterFilesWritten() {
        _lists = ({})
        ask("keybinds", {}, "keybinds")
        ask("areas", _kbCode._kbArgs({}), "areas")
        loadArea()
        refreshLinks()
        _askExtras()
    }

    function _afterMakeActive() {
        ask("keybinds", {}, "keybinds")
        ask("settings", {}, "settings")
        refreshLinks()
        _askExtras()
    }

    function _quietReload() {
        _lists = ({})
        ask("keybinds", {}, "keybinds")
        ask("settings", {}, "settings")
        ask("areas", _kbCode._kbArgs({}), "areas")
        loadArea()
        refreshLinks()
        _askExtras()
    }

    // Nothing from an earlier read stays on show (gripe 6).
    function _clearRead() {
        _areaCounts = ({})
        _lists = ({})
        _groupInfo = ({})
        _changed = []
        _commandList.rows.clear()
        _clearSel()
        _readOk = false
    }

    function _clearSel() {
        _sel = null
        _preview = null
        _request = null
        _inUse = null
        _inUseOk = false
    }

    function _loadMyDevices() {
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
