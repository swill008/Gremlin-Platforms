// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: what a picked command does (pick, Map to Control, the preview, Rebind in Elite, In Use choices, Undo, Update, pressing a control, the right-click menus).
// Part of Main.qml (_cmdCode); names it uses are the window's, found through the window's context.
// Used by: ConflictsLogic, FilesLogic, InUseBox, Main, MapPanel, ReplyHandler, WindowActions.

import QtQuick

QtObject {
    function pick(json, group) {
        var sel = _parseOr(json, null)
        if (!sel) return
        _sel = sel
        _selGroup = group
        _error = ""
        _note = ""
        refreshPreview()
    }

    // ---- Controls and previews -------------------------------------------------------------
    function controlText(c) {
        if (!c) return ""
        var kind = c.kind === "axis" ? qsTr("Axis") : c.kind === "hat" ? qsTr("Hat") : qsTr("Button")
        var text = c.isVjoy ? "vJoy " + c.vjoyId : (c.deviceName || "")
        text += " · " + kind + " " + c.id
        if (c.direction) text += " " + c.direction
        return text
    }

    // purpose: "map", "rebind" or "order:<index>". Every press shows the popup.
    function startPress(purpose) {
        _error = ""
        _pressText = ""
        _pressFor = purpose
        plugin.pressControl(purpose === "rebind" ? '["axis","button","hat","key","mouse"]' : "")
        _pressPopup.open()
    }

    function cancelPress() {
        plugin.cancelPress()
        _pressFor = ""
    }

    function pressed(c) {
        var purpose = _pressFor
        _pressFor = ""
        _pressPopup.done()
        if (purpose === "map") {
            _control = c
            refreshPreview()
        } else if (purpose === "rebind") {
            _rebindControl = c
            ask("in_use", _kbCode.kbArgs({ control: c, area: _rebindCmd ? (_rebindCmd.area || area) : area,
                                    command: _rebindCmd ? _rebindCmd.id : "" }), "inuse", "rebind")
        } else if (purpose.indexOf("order:") === 0) {
            _check = _hwCode.checkReply(parseInt(purpose.substring(6)), c)
        }
    }

    // ---- Rebind in Elite -------------------------------------------------------------------
    function startRebind(cmd) {
        var it = _kbCode.kbItem()
        if (it && !it.active) {
            _error = qsTr("Rebind changes the keybinds that are active in Elite. Make these active first.")
            return
        }
        _rebindCmd = cmd
        _inUse = null
        startPress("rebind")
    }

    function doRebind() {
        if (!_rebindCmd || !_rebindControl) return
        var slot = (_rebindCmd.axis || _rebindCmd.kind === "axis") ? "binding" : "primary"
        ask("rebind_plan", { command: _rebindCmd.id, slot: slot, control: _rebindControl }, "rebindplan")
    }

    // After one command's rebind: the other half of an In Use choice goes on.
    function continueAfterRebind() {
        var next = _afterRebind
        _afterRebind = ""
        if (next === "pending" && _pendingRebind) {
            _rebindCmd = _pendingRebind.cmd
            _rebindControl = _pendingRebind.control
            _pendingRebind = null
            doRebind()
        } else if (next === "map") {
            refreshPreview()
        }
    }

    // Change <command>: the command that holds the control gets a new control first.
    function changeOther(forWhat) {
        var u = _inUse && _inUse.used.length ? _inUse.used[0] : null
        if (!u) return
        var other = { id: u.command, name: u.name, area: u.area }
        if (forWhat === "rebind") {
            _pendingRebind = { cmd: _rebindCmd, control: _rebindControl }
            _afterRebind = "pending"
        } else {
            _afterRebind = "map"
        }
        _inUse = null
        _rebindCmd = other
        startPress("rebind")
    }

    function changeMine(forWhat) {
        _inUse = null
        if (forWhat === "rebind") {
            startPress("rebind")
        } else {
            _control = null
            _preview = null
            _request = null
            startPress("map")
        }
    }

    // ---- Right-click menus -----------------------------------------------------------------
    function _copyText(t) {
        _clip.text = t
        _clip.selectAll()
        _clip.copy()
        _clip.text = ""
    }

    // The context menus' choices run the same actions as the buttons (menu key -> action id).
    function cmdAction(action, cmd, group) {
        var ids = { "bind": "command.map", "find": "command.findUses", "goto": "command.goTo",
                    "accept-unbound": "unbound.accept",
                    "remove": "command.removeBinding", "copy-name": "command.copyName",
                    "copy-key": "command.copyKey", "rebind": "command.rebind", "undo": "undo" }
        if (action === "undo") act("undo")
        else if (ids[action] && cmd) act(ids[action], { row: cmd.name })
    }

    function groupAction(action, group) {
        var ids = { "open-all": "groups.openAll", "close-all": "groups.closeAll",
                    "close-others": "group.closeOthers", "accept-unbound": "unbound.acceptGroup" }
        if (action === "close-others" || action === "accept-unbound") act(ids[action], { row: group })
        else act(ids[action])
    }

    function doCmdAction(action, cmd, group) {
        if (!cmd) return
        if (action === "bind") {
            pick(JSON.stringify(cmd), group)
            startPress("map")
        } else if (action === "find") {
            _findUses.show(cmd.name, _j(plugin.findUses(cmd.id)).bindings || [])
        } else if (action === "goto") {
            var g = _j(plugin.findUses(cmd.id)).bindings || []
            if (g.length) plugin.goToBinding(JSON.stringify(g[0]))
            else _note = qsTr("%1 is not used in any binding.").arg(cmd.name)
        } else if (action === "remove") {
            _j(plugin.removeBindings(cmd.id))
            _lastUndo = "bindings"
            _reload.refreshLinks()
            _note = qsTr("Removed the bindings of %1.").arg(cmd.name)
        } else if (action === "copy-name") {
            _copyText(cmd.name)
        } else if (action === "copy-key") {
            _copyText(_rowsCode.boundText(cmd))
        } else if (action === "rebind") {
            startRebind(cmd)
        } else if (action === "undo") {
            _filesCode.undoLast()
        }
    }

    function doGroupAction(action, group) {
        if (action === "open-all") {
            _rowsCode.setAll(true)
        } else if (action === "close-all") {
            _rowsCode.setAll(false)
        } else if (action === "close-others") {
            var m = _openMap
            var groups = _lists[area] || []
            for (var i = 0; i < groups.length; i++)
                m[area + "|" + groups[i].name] = groups[i].name === group
            _openMap = m
            _rowsCode.rebuild()
        }
    }

    function refreshPreview() {
        _request = null
        _preview = null
        _inUse = null
        _inUseOk = false
        if (!_sel) return
        if (_sel.offer === "none") {
            _preview = { refused: _sel.reason || "" }
            return
        }
        if (!_control) return
        ask("make_binding", _kbCode.kbArgs({ area: area, command: _sel.id, input: _control }), "preview")
    }

    function _withChoices(req) {
        req.mode = _modes.all.length ? _modes.all[_mapPanel.modeBox.currentIndex] : req.mode
        req.replace = _replace
        return req
    }

    function applyPreview() {
        if (!_request) return
        try {
            _preview = JSON.parse(plugin.previewBindings(JSON.stringify(_withChoices(_request))))
        } catch (e) {
            _preview = { refused: qsTr("Gremlin could not check this change.") }
            return
        }
        // Is the control Elite will get already used by another command? (the amber box)
        if (!_preview.refused && !_inUse) {
            var acts = _request.actions || []
            for (var i = 0; i < acts.length; i++)
                if (acts[i].type === "map-to-vjoy" || acts[i].type === "map-to-keyboard") {
                    ask("in_use", _kbCode.kbArgs({ control: acts[i], area: area, command: _sel ? _sel.id : "" }),
                        "inuse", "map")
                    break
                }
        }
    }

    function map() {
        _error = ""
        _note = ""
        if (!_sel || !_control) return
        ask("make_binding", _kbCode.kbArgs({ area: area, command: _sel.id, input: _control }), "map")
    }

    function doAdd(req) {
        var res
        try {
            res = JSON.parse(plugin.addBindings(JSON.stringify(_withChoices(req))))
        } catch (e) {
            _error = qsTr("Gremlin could not add this.")
            return
        }
        if (res.ok === false || res.refused) {
            _error = res.refused || res.text || qsTr("Gremlin could not add this.")
            return
        }
        var note = qsTr("Added: %1").arg((res.willAdd || []).join(", "))
        if ((res.willSelect || []).length)
            note += " " + qsTr("Selected in the vJoy output module: %1.").arg(res.willSelect.join(", "))
        _note = note
        _lastUndo = "bindings"
        _reload.refreshLinks()
        refreshPreview()
    }

    function undo() {
        _error = ""
        var text = plugin.undo()
        try {
            var r = JSON.parse(text)
            if (r.ok === false) _error = r.text || ""
            else _note = r.text || qsTr("Undone.")
        } catch (e) {
            _note = text
        }
        _reload.refreshLinks()
        refreshPreview()
    }

    function updateOne(entry) {
        _error = ""
        try {
            var res = JSON.parse(plugin.addBindings(JSON.stringify(entry.binding)))
            if (res.ok === false || res.refused) {
                _error = res.refused || res.text || ""
                return
            }
            _note = qsTr("Updated %1.").arg(entry.name)
        } catch (e) {
            _error = qsTr("Gremlin could not update this.")
        }
        _reload.refreshLinks()
    }

    function updateAll() {
        var list = _changed.slice()
        for (var i = 0; i < list.length; i++)
            updateOne(list[i])
    }
}
