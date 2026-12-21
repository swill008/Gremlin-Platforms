// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: Conflicts and Accepted Not bound (looking commands up, accepting, going to a command, changing a conflict).
// Part of Main.qml (_conflictsCode); names it uses are the window's, found through the window's context.
// Used by: CommandRows, ConflictsView, Main, WindowActions.

import QtQuick

QtObject {
    function setAccepted(list) {
        _accepted = list
        askQuiet("save_settings", { acceptedConflicts: list }, "saved")
    }

    // ---- Conflicts --------------------------------------------------------------------------
    function _conflictCmd(id) {
        for (var i = 0; i < _conflicts.length; i++) {
            if (_conflicts[i].a && _conflicts[i].a.command === id) return _conflicts[i].a
            if (_conflicts[i].b && _conflicts[i].b.command === id) return _conflicts[i].b
        }
        return null
    }

    function _unboundCmd(id) {
        for (var i = 0; i < _acceptedUnbound.length; i++)
            if (_acceptedUnbound[i].command === id) return _acceptedUnbound[i]
        return null
    }

    // Accepted Not bound (S53): a command's id from its shown name (or its id) in the Accepted list.
    function unboundId(row) {
        var key = String(row).toLowerCase()
        for (var i = 0; i < _acceptedUnbound.length; i++)
            if (_acceptedUnbound[i].command === row || String(_acceptedUnbound[i].name).toLowerCase() === key)
                return _acceptedUnbound[i].command
        return ""
    }

    function acceptUnbound(cmd) {
        if (cmd) ask("accept_unbound", _kbCode.kbArgs({ commands: [cmd.id] }), "unboundchanged")
    }

    function undoUnbound(id) {
        if (id) ask("undo_unbound", _kbCode.kbArgs({ commands: [id] }), "unboundchanged")
    }

    // Every command of the group with nothing bound goes in one go (the plugin names them).
    function acceptGroupUnbound(group) {
        ask("unbound_commands", _kbCode.kbArgs({ area: area, group: group }), "unboundgroup")
    }

    function _areaIndex(a) {
        var id = String(a || "").toLowerCase().replace(/ /g, "-")
        for (var i = 0; i < areas.length; i++)
            if (areas[i].id === id) return i
        return -1
    }

    function goToCommand(id) {
        var c = _conflictCmd(id) || _unboundCmd(id)
        if (!c) return
        var ai = _areaIndex(c.area)
        if (ai < 0) return
        _pendingGoto = { area: areas[ai].id, id: id }
        _commandList.find.text = ""
        _notBound = false
        if (_tabs.currentIndex === ai) _rowsCode.rebuild()
        else _tabs.currentIndex = ai
    }

    function finishGoto() {
        var g = _pendingGoto
        if (!g || g.area !== area || _lists[area] === undefined) return
        _pendingGoto = null
        var groups = _lists[area] || []
        for (var gi = 0; gi < groups.length; gi++) {
            for (var ci = 0; ci < groups[gi].commands.length; ci++) {
                if (groups[gi].commands[ci].id !== g.id) continue
                var m = _openMap
                m[area + "|" + groups[gi].name] = true
                _openMap = m
                _rowsCode.doRebuild()
                _cmdCode.pick(JSON.stringify(groups[gi].commands[ci]), groups[gi].name)
                for (var ri = 0; ri < _commandList.rows.count; ri++)
                    if (_commandList.rows.get(ri).cmdId === g.id) { _commandList.list.positionViewAtIndex(ri, ListView.Center); break }
                return
            }
        }
    }

    function changeConflict(id) {
        var c = _conflictCmd(id)
        if (!c) return
        _cmdCode.startRebind({ id: c.command, name: c.name, area: c.area })
    }

    function conflictCmdNames() {
        var out = []
        for (var i = 0; i < _conflicts.length; i++) {
            if (_conflicts[i].a) out.push(_conflicts[i].a.name)
            if (_conflicts[i].b) out.push(_conflicts[i].b.name)
        }
        return out
    }

    // A conflicting command's id from its shown name (or its id).
    function conflictId(row) {
        var key = String(row).toLowerCase()
        for (var i = 0; i < _conflicts.length; i++)
            for (var side = 0; side < 2; side++) {
                var c = side === 0 ? _conflicts[i].a : _conflicts[i].b
                if (c && (c.command === row || String(c.name).toLowerCase() === key)) return c.command
            }
        return ""
    }
}
