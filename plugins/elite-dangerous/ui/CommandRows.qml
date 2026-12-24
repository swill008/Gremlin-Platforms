// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: the commands list (column layout, building the rows from the groups, Find, Not bound, folding groups, the Keyboard and Controller cells).
// Part of Main.qml (_rowsCode); names it uses are the window's, found through the window's context.
// Used by: CommandActions, CommandList, ConflictsLogic, MapPanel, ReadAndReload, ReplyHandler, TabRow, WindowActions.

import QtQuick
import Gremlin.Style

QtObject {
    function setColumn(i, px, keep) {
        var o = _colOver.slice()
        o[i] = Math.max(0, Math.round(px))
        _colOver = o
        if (keep) _saveLayout()
    }

    function setListHeight(px, keep) {
        _listOver = px > 0 ? Math.max(Style.dp(200), Math.min(Style.dp(2400), Math.round(px))) : 0
        if (keep) _saveLayout()
    }

    function _saveLayout() {
        var d = Style.dp(1)
        askQuiet("save_settings", {
            columns: [Math.round(_colOver[0] / d), Math.round(_colOver[1] / d), Math.round(_colOver[2] / d)],
            listHeight: Math.round(_listOver / d)
        }, "saved")
    }

    // The number after a tab's name: its commands, or those with nothing bound while the
    // Not bound box is selected.
    function tabCount(id) {
        var n = _notBound ? _unboundCounts[id] : _areaCounts[id]
        return n ? "  " + n : ""
    }

    // ---- Actions (13 S119-S126, 15 S42) ------------------------------------------------------
    // Every acting control names one of these with `actionId`; its click calls act(id, args),
    // which runs the function here, so a click and an API call cannot drift.
    function _cmdRows() {
        var out = []
        var groups = _lists[area] || []
        for (var gi = 0; gi < groups.length; gi++)
            for (var ci = 0; ci < groups[gi].commands.length; ci++)
                out.push({ cmd: groups[gi].commands[ci], group: groups[gi].name })
        return out
    }

    // The command row with this shown name (or id), matched without case; null when none.
    function cmdByRow(row) {
        var key = String(row || "").toLowerCase()
        var rows = _cmdRows()
        for (var i = 0; i < rows.length; i++)
            if (String(rows[i].cmd.name).toLowerCase() === key || rows[i].cmd.id === row)
                return rows[i]
        return null
    }

    function cmdNames() {
        return _cmdRows().map(function (r) { return r.cmd.name })
    }

    function groupNames() {
        return (_lists[area] || []).map(function (g) { return g.name })
    }

    function tabNames() {
        return _tabModel.map(function (t) { return t.name })
    }

    function linkedIds() {
        var s = ({})
        for (var i = 0; i < _linked.length; i++)
            if (_linked[i].link && _linked[i].link.command)
                s[_linked[i].link.command] = true
        return s
    }

    function _changedIds() {
        var s = ({})
        for (var i = 0; i < _changed.length; i++)
            s[_changed[i].command] = true
        return s
    }

    function _matches(cmd, groupName, q) {
        if (!q.length)
            return true
        var text = (cmd.name + " " + groupName + " " + cmd.id).toLowerCase()
        var bound = cmd.bound || []
        for (var i = 0; i < bound.length; i++)
            text += " " + (bound[i].text || "") + " " + (bound[i].control || "")
        text += " " + cell(cmd, "keyboard") + " " + cell(cmd, "controller")
        return text.toLowerCase().indexOf(q) >= 0
    }

    // Nothing bound in Elite (an imported command: nothing in their file).
    function isUnbound(c) {
        if (c.acceptedUnbound) return false
        if (typeof c.theirs === "boolean") return !c.theirs
        var k = c.keyboard ? (c.keyboard.items || []).length : 0
        var t = c.controller ? (c.controller.items || []).length : 0
        if (c.keyboard || c.controller) return k + t === 0
        return !(c.bound || []).length
    }

    // Never rebuild inside a list delegate's own handler: clearing the model deletes the clicked
    // heading or row while its onClicked still runs (Qt aborts). Every caller goes through this
    // one deferred, coalesced call.
    function rebuild() { Qt.callLater(doRebuild) }

    function doRebuild() {
        // A fold, Find or reload in the same area keeps the list where it was (M17); another
        // area starts at the top.
        var keepY = _rebuiltArea === area ? _commandList.list.contentY : -1
        _rebuiltArea = area
        var groups = _lists[area] || []
        var q = _commandList.find.text.trim().toLowerCase()
        var linked = linkedIds()
        var changed = _changedIds()
        var info = ({})
        var shown = []
        var anyOpen = false
        var firstWithOffer = ""
        for (var gi = 0; gi < groups.length; gi++) {
            var g = groups[gi]
            var cmds = []
            var mapped = 0
            var toDo = 0
            var unbound = 0
            for (var ci = 0; ci < g.commands.length; ci++) {
                var c = g.commands[ci]
                if (linked[c.id]) mapped += 1
                if (changed[c.id]) toDo += 1
                var none = isUnbound(c)
                if (none) unbound += 1
                if (_matches(c, g.name, q) && (!_notBound || none))
                    cmds.push(c)
            }
            if ((q.length || _notBound) && !cmds.length)
                continue
            var key = area + "|" + g.name
            var open
            if (q.length || _notBound)
                open = true
            else if (_openMap[key] !== undefined)
                open = _openMap[key]
            else
                open = toDo > 0
            if (open) anyOpen = true
            if (!firstWithOffer) {
                for (var oi = 0; oi < g.commands.length; oi++)
                    if (g.commands[oi].offer !== "none") { firstWithOffer = g.name; break }
            }
            var summary = qsTr("%1 commands").arg(g.commands.length)
            if (mapped) summary += " · " + qsTr("%1 mapped").arg(mapped)
            if (toDo) summary += " · " + qsTr("%1 to update").arg(toDo)
            if (_notBound) summary += " · " + qsTr("%1 not bound").arg(unbound)
            info[g.name] = { count: g.commands.length, summary: summary, open: open,
                             toDo: toDo, key: key, unbound: unbound }
            shown.push({ group: g, cmds: cmds })
        }
        // Nothing to do anywhere: open the first group that can be mapped, so the list isn't a
        // wall of closed groups.
        if (!anyOpen && !q.length && firstWithOffer && info[firstWithOffer]
                && _openMap[info[firstWithOffer].key] === undefined)
            info[firstWithOffer].open = true
        _groupInfo = info
        _commandList.rows.clear()
        for (var si = 0; si < shown.length; si++) {
            var gname = shown[si].group.name
            if (info[gname].open) {
                for (var k = 0; k < shown[si].cmds.length; k++)
                    _commandList.rows.append({ group: gname, kind: "cmd", cmdId: shown[si].cmds[k].id,
                                   json: JSON.stringify(shown[si].cmds[k]) })
            } else {
                // One empty row keeps the heading of a closed group in the list.
                _commandList.rows.append({ group: gname, kind: "none", cmdId: "", json: "" })
            }
        }
        if (_pendingGoto) {
            _conflictsCode.finishGoto()
        } else if (keepY >= 0) {
            _commandList.list.forceLayout()
            var maxY = _commandList.list.originY + Math.max(0, _commandList.list.contentHeight - _commandList.list.height)
            _commandList.list.contentY = Math.max(_commandList.list.originY, Math.min(keepY, maxY))
        }
    }

    function toggleGroup(name) {
        var info = _groupInfo[name]
        if (!info) return
        var m = _openMap
        m[info.key] = !info.open
        _openMap = m
        rebuild()
    }

    function setAll(open) {
        var m = _openMap
        var groups = _lists[area] || []
        for (var i = 0; i < groups.length; i++)
            m[area + "|" + groups[i].name] = open
        _openMap = m
        rebuild()
    }

    // The Keyboard or Controller cell of a command: what is bound there, "\u2014" when a bind
    // is possible but there is none, blank when it is not possible. Imported keybinds show
    // theirs -> mine.
    function cell(cmd, kind) {
        var c = cmd ? cmd[kind] : null
        if (!c) return ""
        var items = c.items || []
        if (!items.length) return c.possible ? "\u2014" : ""
        var parts = []
        for (var i = 0; i < items.length; i++) {
            var it = items[i]
            if (it.theirs !== undefined) {
                var mine = it.mine || ""
                if (!mine.length) mine = qsTr("Leave empty")
                parts.push((it.theirs || "\u2014") + "  \u2192  " + mine)
            } else {
                parts.push(it.text || it.control || "")
            }
        }
        return parts.join(", ")
    }

    function boundText(cmd) {
        var b = cmd.bound || []
        if (!b.length) return qsTr("Nothing bound in Elite")
        var parts = []
        for (var i = 0; i < b.length; i++)
            parts.push(b[i].text || b[i].control)
        return parts.join(", ")
    }

    function areaName() {
        return areas[Math.max(0, Math.min(_tabs.currentIndex, 3))].name
    }
}
