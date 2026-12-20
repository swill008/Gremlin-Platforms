// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Elite Dangerous plugin's window (15-plugins S11, S15-S20): Elite's commands by area in
// folding groups, the Keybinds bar (import, Make Active), Their hardware, Map to Control,
// Rebind in Elite, vJoy Order, Elite's Bindings folder and what changed in Elite.
// It runs in a child context that sees only `plugin` (the PluginBridge, CONTRACT section 5)
// and the shared pieces (Gremlin.Shared, Gremlin.Style); never `backend`.
// Every call to the plugin is asynchronous: plugin.call() gives an id, the reply comes in
// onAnswered.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Menus
import Gremlin.Shared
import Gremlin.Style

ApplicationWindow {
    id: _root
    font.pixelSize: Style.fontSize

    title: "Elite Dangerous"
    color: Style.background
    U.Universal.theme: Style.theme
    minimumWidth: Style.fitWidth(Style.dp(480), Screen)
    minimumHeight: Style.fitHeight(Style.dp(360), Screen)

    property bool leaveTextOnEscape: false

    ToolWindowMemory {
        host: _root
        name: "plugin-elite-dangerous"
        defaultWidth: Style.fitWidth(Style.dp(1200), Screen)
        defaultHeight: Style.fitHeight(Style.dp(820), Screen)
    }
    // Esc closes a press popup first (a menu closes itself first); the window stays open.
    EscapeCloses { host: _root; enabled: _root._pressFor === "" && !_findUses.opened }

    // ---- State -----------------------------------------------------------------------------
    readonly property var areas: [
        { id: "general", name: "General" },
        { id: "ship", name: "Ship" },
        { id: "srv", name: "SRV" },
        { id: "on-foot", name: "On Foot" }
    ]
    // The Compare tab is the fifth; the area stays the last real one while it shows.
    readonly property string area: areas[Math.min(_tabs.currentIndex, 3)].id
    readonly property bool _compareTab: _tabs.currentIndex === 4
    readonly property bool wide: width >= Style.dp(1000)

    property var _pending: ({})        // request id -> {kind, ctx}
    property var _early: ({})          // answers that came before their id was recorded
    property int _pendingCount: 0
    property string _error: ""
    property string _note: ""

    property var _settings: ({ bindingsFolder: "", standardFolder: "", bindingsFound: false })
    property bool _readOk: false       // the last read of Elite's keybinds worked
    property bool _readKnown: false    // an answer to that read has come
    property bool _bindingsMissing: false
    property var _kb: ({ active: "", items: [] })      // keybinds: the game's own and imported
    property string _kbId: ""          // the keybinds on show ("" = the active ones until loaded)
    property var _hardware: ({ devices: [] })
    property var _myDevices: []
    property bool _importOpen: false
    property var _compare: null
    property string _compareWith: ""
    property bool _compareOnlyDiff: false
    property var _inUse: null          // {used, for: "map"|"rebind"}
    property bool _inUseOk: false      // Use Anyway was chosen for the control now shown
    property var _rebindCmd: null      // the command being rebound
    property var _rebindControl: null
    property var _pendingRebind: null  // {cmd, control}: mine waits while the other command changes
    property string _afterRebind: ""   // "map" or "pending": what goes on after the other rebind
    property var _check: null          // the vJoy Order Check reply being shown
    property string _lastUndo: ""      // "files" or "bindings": what Undo takes back
    property var _menuCmd: null
    property string _menuGroup: ""
    property var _areaCounts: ({})
    property var _lists: ({})          // area id -> groups
    property var _openMap: ({})        // "area|group" -> bool, what the user opened or closed
    property var _linked: []           // linkedBindings, parsed
    property var _changed: []          // "changes" answer, parsed
    property var _groupInfo: ({})      // group name -> {count, summary, open, toDo}

    property var _sel: null            // the picked command row
    property string _selGroup: ""
    property var _control: null        // controlPressed, parsed
    property string _pressFor: ""      // "map" or "order:<index>" while a press is awaited
    property string _pressText: ""
    property bool _replace: false
    property var _request: null        // the binding request the plugin made
    property var _preview: null        // previewBindings answer
    property var _modes: ({ current: "", all: [] })
    property var _order: ({ devices: [] })

    readonly property bool _working: _pendingCount > 0 || plugin.busy

    // ---- Calls -----------------------------------------------------------------------------
    property var _devices: []          // the host's device list (plugin.devices())
    readonly property var _needsDevices: ["hardware", "set_hardware", "list_commands",
                                          "rebind_plan", "make_active_plan"]

    function _loadDevices() {
        var d = _j(plugin.devices())
        _devices = Array.isArray(d) ? d : (d.devices || [])
    }

    function ask(method, args, kind, ctx) {
        args = args || {}
        if (_needsDevices.indexOf(method) >= 0) args.devices = _devices
        var id = plugin.call(method, JSON.stringify(args || {}))
        if (_early[id] !== undefined) {
            var json = _early[id]
            delete _early[id]
            _handle(kind, ctx, json)
            return
        }
        _pending[id] = { kind: kind, ctx: ctx }
        _pendingCount += 1
    }

    Connections {
        target: plugin
        function onAnswered(requestId, replyJson) {
            var p = _root._pending[requestId]
            if (!p) {
                _root._early[requestId] = replyJson
                return
            }
            delete _root._pending[requestId]
            _root._pendingCount -= 1
            _root._handle(p.kind, p.ctx, replyJson)
        }
        function onControlPressed(json) { _root._pressed(JSON.parse(json)) }
        function onPressRefused(text) {
            _root._pressFor = ""
            _pressPopup.done()
            _root._pressText = text
        }
        function onProfileChanged() { _root.refreshLinks() }
    }

    function _handle(kind, ctx, replyJson) {
        var reply
        try {
            reply = JSON.parse(replyJson)
        } catch (e) {
            _error = qsTr("The plugin sent an answer Gremlin could not read.")
            return
        }
        if (!reply.ok) {
            _error = (reply.error && reply.error.text) ? reply.error.text
                : qsTr("The plugin could not do that.")
            if (kind === "preview" || kind === "map")
                _request = null
            if (kind === "areas" || kind === "list") {
                // The read failed: nothing from an earlier read stays on show.
                _readOk = false
                _readKnown = true
                _bindingsMissing = true
                _clearRead()
            }
            return
        }
        var r = reply.result || {}
        if (kind === "settings") {
            _settings = r
            _folderField.text = r.bindingsFolder || ""
            _gameField.text = r.gameFolder || ""
        } else if (kind === "set_settings") {
            // The new folder was taken: an error from the old one no longer applies.
            _error = ""
            _clearRead()
            ask("settings", {}, "settings")
            ask("areas", _kbArgs({}), "areas")
            loadArea()
        } else if (kind === "areas") {
            var counts = ({})
            for (var i = 0; i < r.length; i++)
                counts[r[i].id] = r[i].count
            _areaCounts = counts
            _readOk = true
            _readKnown = true
        } else if (kind === "list") {
            var lists = _lists
            lists[ctx] = r.groups || []
            _lists = lists
            _bindingsMissing = false
            if (ctx === area)
                rebuild()
        } else if (kind === "keybinds") {
            _loadDevices()
            _kb = r
            var keep = false
            for (var ki = 0; ki < (r.items || []).length; ki++)
                if (r.items[ki].id === _kbId) keep = true
            if (!keep) {
                // The first answer names the active keybinds (already read); a deleted one
                // sends the window back to them.
                var first = !_kbId.length
                _kbId = r.active || ""
                if (!first && _kbId) _switchKeybinds()
            }
            _syncPicker()
        } else if (kind === "import") {
            _importOpen = false
            _importPath.text = ""
            _note = qsTr("Imported %1.").arg(r.name || "")
            if (r.id) _kbId = r.id
            ask("keybinds", {}, "keybinds")
            _switchKeybinds()
        } else if (kind === "hardware") {
            _hardware = r
        } else if (kind === "set_hardware") {
            _hardware = r.devices ? r : _hardware
            ask("hardware", { keybinds: _kbId }, "hardware")
            _lists = ({})
            _clearSel()
            loadArea()
        } else if (kind === "makeplan") {
            _applyPlan(r, qsTr("%1 is now active in Elite.").arg(_kbItem() ? _kbItem().name : ""))
            ask("keybinds", {}, "keybinds")
            ask("settings", {}, "settings")
            refreshLinks()
        } else if (kind === "rebindplan") {
            if (_applyPlan(r, qsTr("Rebound %1 in Elite.").arg(_rebindCmd ? _rebindCmd.name : ""))) {
                _rebindCmd = null
                _rebindControl = null
                _inUse = null
                _lists = ({})
                loadArea()
                refreshLinks()
                _continueAfterRebind()
            }
        } else if (kind === "inuse") {
            var used = r.used || []
            _inUse = used.length ? { used: used, "for": ctx } : null
            _inUseOk = false
            if (!used.length && ctx === "rebind")
                _doRebind()
        } else if (kind === "compare") {
            _compare = r
        } else if (kind === "preview") {
            if (r.offer === "none") {
                _request = null
                _preview = { refused: r.reason || "" }
            } else {
                _request = r
                applyPreview()
            }
        } else if (kind === "map") {
            if (r.offer === "none") {
                _preview = { refused: r.reason || "" }
                return
            }
            _doAdd(r)
        } else if (kind === "order") {
            _order = r
        } else if (kind === "set_order") {
            ask("vjoy_order", {}, "order")
        } else if (kind === "changes") {
            _changed = r.changed || []
            rebuild()
        }
    }

    function refreshLinks() {
        try {
            _linked = JSON.parse(plugin.linkedBindings())
        } catch (e) {
            _linked = []
        }
        ask("changes", _kbArgs({ linked: _linked }), "changes")
    }

    function loadArea() {
        if (_lists[area] === undefined)
            ask("list_commands", _kbArgs({ area: area }), "list", area)
        else
            rebuild()
    }

    function reloadAll() {
        _loadDevices()
        _clearRead()
        _readKnown = false
        _error = ""
        ask("settings", {}, "settings")
        ask("keybinds", {}, "keybinds")
        ask("areas", _kbArgs({}), "areas")
        ask("vjoy_order", {}, "order")
        refreshLinks()
        loadArea()
        _loadModes()
        _loadMyDevices()
        if (_imported()) ask("hardware", { keybinds: _kbId }, "hardware")
    }

    // Nothing from an earlier read stays on show (gripe 6).
    function _clearRead() {
        _areaCounts = ({})
        _lists = ({})
        _groupInfo = ({})
        _changed = []
        _rows.clear()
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

    // Every reading method takes the keybinds on show.
    function _kbArgs(a) {
        if (_kbId.length) a.keybinds = _kbId
        return a
    }

    function _kbItem() {
        var items = _kb.items || []
        for (var i = 0; i < items.length; i++)
            if (items[i].id === _kbId) return items[i]
        return null
    }

    function _imported() {
        var it = _kbItem()
        return !!it && it.source === "imported"
    }

    function _syncPicker() {
        var items = _kb.items || []
        for (var i = 0; i < items.length; i++)
            if (items[i].id === _kbId) { _kbBox.currentIndex = i; return }
    }

    // The picker chose other keybinds (or the first answer named the active ones).
    function _switchKeybinds() {
        _clearRead()
        _compare = null
        _hardware = ({ devices: [] })
        _error = ""
        ask("areas", _kbArgs({}), "areas")
        loadArea()
        refreshLinks()
        if (_imported()) ask("hardware", { keybinds: _kbId }, "hardware")
        if (_compareTab) _loadCompare()
    }

    function _loadMyDevices() {
        try {
            _myDevices = JSON.parse(plugin.devices())
        } catch (e) {
            _myDevices = []
        }
    }

    function _loadCompare() {
        var other = _compareWith
        if (!other.length) {
            var items = _kb.items || []
            for (var i = 0; i < items.length; i++)
                if (items[i].id !== _kbId) { other = items[i].id; break }
        }
        if (!other.length) { _compare = null; return }
        ask("compare", { left: _kbId, right: other, area: area,
                         onlyDifferent: _compareOnlyDiff }, "compare")
    }

    function importKeybinds() {
        _error = ""
        ask("import_keybinds", { path: _importPath.text.trim() }, "import")
    }

    function makeActive() {
        var it = _kbItem()
        if (!it) return
        _error = ""
        _note = ""
        refreshLinks()
        ask("make_active_plan", { keybinds: _kbId, name: it.name }, "makeplan")
    }

    function _j(v) {
        if (typeof v !== "string") return v || ({})
        try { return JSON.parse(v) } catch (e) { return ({}) }
    }

    // Writes the files of a plan (backup, patch, read back: the host does it) and says so.
    function _applyPlan(plan, doneText) {
        var res = _j(plugin.applyFiles(JSON.stringify(plan)))
        if (res.ok === false || res.error) {
            _error = (res.error && res.error.text) ? res.error.text : (res.error || qsTr("Gremlin could not change Elite's files."))
            return false
        }
        _lastUndo = "files"
        _filesUndo = true
        _note = doneText
        return true
    }

    function undoFiles() {
        _error = ""
        var res = _j(plugin.undoFiles())
        if (res.ok === false || res.error) {
            _error = (res.error && res.error.text) ? res.error.text : (res.error || qsTr("Gremlin could not undo that."))
            return
        }
        _filesUndo = false
        _lastUndo = ""
        _note = qsTr("Undone: Elite's files are as they were.")
        _lists = ({})
        ask("keybinds", {}, "keybinds")
        loadArea()
        refreshLinks()
    }

    // Undo in the right-click menu takes back the last thing done.
    function undoLast() {
        if (_lastUndo === "files") undoFiles()
        else undo()
    }

    function _loadModes() {
        try {
            _modes = JSON.parse(plugin.modes())
        } catch (e) {
            _modes = { current: "", all: [] }
        }
        var i = _modes.all.indexOf(_modes.current)
        _modeBox.currentIndex = i < 0 ? 0 : i
    }

    property bool _filesUndo: false

    Component.onCompleted: reloadAll()
    onAreaChanged: { _clearSel(); loadArea(); if (_compareTab) _loadCompare() }
    on_CompareTabChanged: if (_compareTab) _loadCompare()

    // ---- The list --------------------------------------------------------------------------
    ListModel { id: _rows }

    function _linkedIds() {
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
        return text.indexOf(q) >= 0
    }

    function rebuild() {
        var groups = _lists[area] || []
        var q = _find.text.trim().toLowerCase()
        var linked = _linkedIds()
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
            for (var ci = 0; ci < g.commands.length; ci++) {
                var c = g.commands[ci]
                if (linked[c.id]) mapped += 1
                if (changed[c.id]) toDo += 1
                if (_matches(c, g.name, q))
                    cmds.push(c)
            }
            if (q.length && !cmds.length)
                continue
            var key = area + "|" + g.name
            var open
            if (q.length)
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
            info[g.name] = { count: g.commands.length, summary: summary, open: open,
                             toDo: toDo, key: key }
            shown.push({ group: g, cmds: cmds })
        }
        // Nothing to do anywhere: open the first group that can be mapped, so the list isn't a
        // wall of closed groups.
        if (!anyOpen && !q.length && firstWithOffer && info[firstWithOffer]
                && _openMap[info[firstWithOffer].key] === undefined)
            info[firstWithOffer].open = true
        _groupInfo = info
        _rows.clear()
        for (var si = 0; si < shown.length; si++) {
            var gname = shown[si].group.name
            if (info[gname].open) {
                for (var k = 0; k < shown[si].cmds.length; k++)
                    _rows.append({ group: gname, kind: "cmd", cmdId: shown[si].cmds[k].id,
                                   json: JSON.stringify(shown[si].cmds[k]) })
            } else {
                // One empty row keeps the heading of a closed group in the list.
                _rows.append({ group: gname, kind: "none", cmdId: "", json: "" })
            }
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

    function pick(json, group) {
        _sel = JSON.parse(json)
        _selGroup = group
        _error = ""
        _note = ""
        refreshPreview()
    }

    // ---- Controls and previews -------------------------------------------------------------
    function _controlText(c) {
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

    function _pressed(c) {
        var purpose = _pressFor
        _pressFor = ""
        _pressPopup.done()
        if (purpose === "map") {
            _control = c
            refreshPreview()
        } else if (purpose === "rebind") {
            _rebindControl = c
            ask("in_use", _kbArgs({ control: c, area: _rebindCmd ? (_rebindCmd.area || area) : area,
                                    command: _rebindCmd ? _rebindCmd.id : "" }), "inuse", "rebind")
        } else if (purpose.indexOf("order:") === 0) {
            _check = _checkReply(parseInt(purpose.substring(6)), c)
        }
    }

    // ---- vJoy Order: Check ----------------------------------------------------------------
    function _listText(nums) {
        if (nums.length === 1) return String(nums[0])
        return nums.slice(0, nums.length - 1).join(", ") + " " + qsTr("and") + " " + nums[nums.length - 1]
    }

    // Follows the pressed control through the open profile (in the window's Mode) to the vJoy
    // devices it sends to, and says what that means for this row of the order.
    function _checkReply(idx, c) {
        var vjoys = []
        if (c.isVjoy) {
            vjoys.push(c.vjoyId)
        } else {
            var mode = _modes.all.length ? _modes.all[_modeBox.currentIndex] : _modes.current
            var t = _j(plugin.controlTargets(JSON.stringify(c), mode)).targets || []
            for (var i = 0; i < t.length; i++)
                if (vjoys.indexOf(t[i].vjoy) < 0) vjoys.push(t[i].vjoy)
        }
        vjoys.sort(function (a, b) { return a - b })
        var current = _order.devices[idx].vjoy
        if (!vjoys.length)
            return { index: idx, text: qsTr("This control doesn't send to a vJoy device in this profile."),
                     picks: [] }
        if (vjoys.length === 1 && vjoys[0] === current) {
            _setOrder(idx, current)
            return { index: idx, text: qsTr("This control sends to vJoy device %1, as the order says.").arg(current),
                     picks: [] }
        }
        if (vjoys.length === 1)
            return { index: idx,
                     text: qsTr("This control sends to vJoy device %1, not vJoy device %2.")
                           .arg(vjoys[0]).arg(current),
                     picks: vjoys }
        return { index: idx,
                 text: qsTr("This control sends to vJoy devices %1. Pick one:").arg(_listText(vjoys)),
                 picks: vjoys }
    }

    function _setOrder(idx, vjoy) {
        var devices = _order.devices.slice()
        devices[idx] = { eliteIndex: devices[idx].eliteIndex, vjoy: vjoy, confirmed: true }
        ask("set_vjoy_order", { devices: devices }, "set_order")
    }

    function useVjoy(idx, vjoy) {
        _setOrder(idx, vjoy)
        _check = null
    }

    // ---- Rebind in Elite -------------------------------------------------------------------
    function startRebind(cmd) {
        var it = _kbItem()
        if (it && !it.active) {
            _error = qsTr("Rebind changes the keybinds that are active in Elite. Make these active first.")
            return
        }
        _rebindCmd = cmd
        _inUse = null
        startPress("rebind")
    }

    function _doRebind() {
        if (!_rebindCmd || !_rebindControl) return
        var slot = (_rebindCmd.axis || _rebindCmd.kind === "axis") ? "binding" : "primary"
        ask("rebind_plan", { command: _rebindCmd.id, slot: slot, control: _rebindControl }, "rebindplan")
    }

    // After one command's rebind: the other half of an In Use choice goes on.
    function _continueAfterRebind() {
        var next = _afterRebind
        _afterRebind = ""
        if (next === "pending" && _pendingRebind) {
            _rebindCmd = _pendingRebind.cmd
            _rebindControl = _pendingRebind.control
            _pendingRebind = null
            _doRebind()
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

    function _cmdAction(action, cmd, group) {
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
            refreshLinks()
            _note = qsTr("Removed the bindings of %1.").arg(cmd.name)
        } else if (action === "copy-name") {
            _copyText(cmd.name)
        } else if (action === "copy-key") {
            _copyText(boundText(cmd))
        } else if (action === "rebind") {
            startRebind(cmd)
        } else if (action === "undo") {
            undoLast()
        }
    }

    function _groupAction(action, group) {
        if (action === "open-all") {
            setAll(true)
        } else if (action === "close-all") {
            setAll(false)
        } else if (action === "close-others") {
            var m = _openMap
            var groups = _lists[area] || []
            for (var i = 0; i < groups.length; i++)
                m[area + "|" + groups[i].name] = groups[i].name === group
            _openMap = m
            rebuild()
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
        ask("make_binding", _kbArgs({ area: area, command: _sel.id, input: _control }), "preview")
    }

    function _withChoices(req) {
        req.mode = _modes.all.length ? _modes.all[_modeBox.currentIndex] : req.mode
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
                    ask("in_use", _kbArgs({ control: acts[i], area: area, command: _sel ? _sel.id : "" }),
                        "inuse", "map")
                    break
                }
        }
    }

    function map() {
        _error = ""
        _note = ""
        if (!_sel || !_control) return
        ask("make_binding", _kbArgs({ area: area, command: _sel.id, input: _control }), "map")
    }

    function _doAdd(req) {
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
        if ((res.willTick || []).length)
            note += " " + qsTr("Ticked in the vJoy output module: %1.").arg(res.willTick.join(", "))
        _note = note
        _lastUndo = "bindings"
        refreshLinks()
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
        refreshLinks()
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
        refreshLinks()
    }

    function updateAll() {
        var list = _changed.slice()
        for (var i = 0; i < list.length; i++)
            updateOne(list[i])
    }

    function _vjoyWarnings() {
        var lines = []
        var have = ({})
        try {
            var v = JSON.parse(plugin.vjoyDevices())
            for (var i = 0; i < v.length; i++) have[v[i].id] = true
        } catch (e) {
            return lines
        }
        var devs = _order.devices || []
        for (var d = 0; d < devs.length; d++)
            if (devs[d].confirmed && !have[devs[d].vjoy])
                lines.push(qsTr("Elite's vJoy %1 was matched to vJoy device %2, which is not here now. Confirm it again.")
                    .arg(devs[d].eliteIndex + 1).arg(devs[d].vjoy))
        return lines
    }

    // Imported keybinds show theirs -> mine; the others show what Elite has.
    function rowText(cmd) {
        if (_imported() && cmd.theirs !== undefined) {
            var mine = cmd.mine || ""
            if (cmd.mineFrom === "empty" || !mine.length) mine = qsTr("Leave empty")
            else if (cmd.mineFrom === "recommended") mine = qsTr("%1 (recommended)").arg(mine)
            return (cmd.theirs || qsTr("Nothing bound")) + "  →  " + mine
        }
        return boundText(cmd)
    }

    function boundText(cmd) {
        var b = cmd.bound || []
        if (!b.length) return qsTr("Nothing bound in Elite")
        var parts = []
        for (var i = 0; i < b.length; i++)
            parts.push(b[i].text || b[i].control)
        return parts.join(", ")
    }

    // ---- Look ------------------------------------------------------------------------------
    ScrollView {
        id: _scroll
        anchors.fill: parent
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            x: Style.dp(20)
            width: _scroll.availableWidth - Style.dp(40)
            spacing: Style.dp(28)

            // The top: where Elite's files are, and anything that went wrong.
            ColumnLayout {
                Layout.topMargin: Style.dp(16)
                Layout.fillWidth: true
                spacing: Style.dp(10)

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    Label {
                        text: qsTr("Elite Dangerous")
                        font.pixelSize: Style.dp(18)
                        font.bold: true
                        color: Style.fgStrong
                    }
                    StatePill {
                        objectName: "eliteFolderChip"
                        visible: _root._readKnown
                        text: _root._readOk ? qsTr("Folder found") : qsTr("Folder not found")
                        tone: _root._readOk ? "ok" : "warn"
                    }
                    Label {
                        Layout.fillWidth: true
                        elide: Text.ElideMiddle
                        color: Style.fgMuted
                        text: _root._settings.bindingsFolder || ""
                    }
                    Label {
                        visible: _root._working
                        text: qsTr("Working…")
                        color: Style.fgMuted
                    }
                }
                LibraryWarnings {
                    objectName: "eliteErrors"
                    title: qsTr("Something went wrong")
                    lines: _root._error.length ? [_root._error]
                        : (_root._readKnown && !_root._readOk && _root._settings.bindingsProblem)
                            ? [_root._settings.bindingsProblem] : []
                }
                Label {
                    visible: _root._note.length > 0
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.okText
                    text: _root._note
                }

                // Keybinds bar: which keybinds are on show, import, make active.
                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: Style.dp(6)
                    spacing: Style.dp(10)
                    Label { text: qsTr("Keybinds"); color: Style.fgMuted }
                    ComboBox {
                        id: _kbBox
                        objectName: "eliteKeybinds"
                        Layout.preferredWidth: Style.dp(300)
                        model: (_root._kb.items || []).map(function (it) {
                            return it.source === "imported" ? qsTr("%1 (imported)").arg(it.name) : it.name
                        })
                        onActivated: function (i) {
                            _root._kbId = _root._kb.items[i].id
                            _root._switchKeybinds()
                        }
                    }
                    Button {
                        objectName: "eliteImportKeybinds"
                        text: qsTr("Import Keybinds…")
                        onClicked: _root._importOpen = !_root._importOpen
                    }
                    Button {
                        objectName: "eliteMakeActive"
                        text: qsTr("Make Active")
                        enabled: !!_root._kbItem() && !_root._kbItem().active
                        onClicked: _root.makeActive()
                    }
                    Button {
                        objectName: "eliteUndoFiles"
                        text: qsTr("Undo in Elite")
                        enabled: _root._filesUndo
                        onClicked: _root.undoFiles()
                    }
                    Label {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        color: Style.fgMuted
                        text: {
                            var items = _root._kb.items || []
                            for (var i = 0; i < items.length; i++)
                                if (items[i].id === _root._kb.active)
                                    return qsTr("Active in Elite: %1").arg(items[i].name)
                            return ""
                        }
                    }
                }
                // Import Keybinds…: the path of the file (a plugin cannot use the program's file picker).
                RowLayout {
                    visible: _root._importOpen
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    TextField {
                        id: _importPath
                        objectName: "eliteImportPath"
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(36)
                        placeholderText: qsTr("The path of a .binds file")
                        onAccepted: if (text.trim().length) _root.importKeybinds()
                    }
                    Button {
                        objectName: "eliteImportDo"
                        text: qsTr("Import")
                        enabled: _importPath.text.trim().length > 0
                        onClicked: _root.importKeybinds()
                    }
                    Button { text: qsTr("Cancel"); onClicked: _root._importOpen = false }
                }

                // Step 1 for imported keybinds: their hardware to mine.
                HardwareSection {
                    visible: _root._imported()
                    Layout.fillWidth: true
                    devices: _root._hardware.devices || []
                    myDevices: _root._myDevices
                    onSwapChosen: function (key, swap) {
                        _root.ask("set_hardware", { keybinds: _root._kbId, key: key, swap: swap },
                                  "set_hardware")
                    }
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: _root.wide ? 2 : 1
                columnSpacing: Style.dp(32)
                rowSpacing: Style.dp(28)

                // Commands
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 7
                    Layout.alignment: Qt.AlignTop
                    spacing: Style.dp(12)

                    SectionHeading {
                        Layout.fillWidth: true
                        text: qsTr("Commands")
                        help: qsTr("These are Elite's own commands, grouped as in the game. Pick one to map it to a control. Groups with commands that changed in Elite open first.")
                    }
                    TabBar {
                        id: _tabs
                        Layout.fillWidth: true
                        Repeater {
                            model: _root.areas
                            delegate: TabButton {
                                required property var modelData
                                text: modelData.name + (_root._areaCounts[modelData.id]
                                    ? "  " + _root._areaCounts[modelData.id] : "")
                            }
                        }
                        TabButton { objectName: "eliteCompareTab"; text: qsTr("Compare") }
                    }
                    RowLayout {
                        visible: _root._compareTab
                        Layout.fillWidth: true
                        spacing: Style.dp(10)
                        Label { text: qsTr("Compare with"); color: Style.fgMuted }
                        ComboBox {
                            id: _withBox
                            Layout.fillWidth: true
                            model: (_root._kb.items || []).filter(function (it) { return it.id !== _root._kbId })
                            textRole: "name"
                            onActivated: function (i) {
                                _root._compareWith = model[i].id
                                _root._loadCompare()
                            }
                        }
                        CheckBox {
                            text: qsTr("Only Differences")
                            checked: _root._compareOnlyDiff
                            onToggled: { _root._compareOnlyDiff = checked; _root._loadCompare() }
                        }
                    }
                    CompareView {
                        visible: _root._compareTab
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(520)
                        result: _root._compare
                        leftTitle: _root._kbItem() ? _root._kbItem().name : ""
                        rightTitle: _withBox.currentIndex >= 0 && _withBox.model[_withBox.currentIndex]
                            ? _withBox.model[_withBox.currentIndex].name : ""
                    }
                    RowLayout {
                        visible: !_root._compareTab
                        Layout.fillWidth: true
                        spacing: Style.dp(10)
                        TextField {
                            id: _find
                            objectName: "eliteFind"
                            Layout.fillWidth: true
                            Layout.preferredHeight: Style.dp(36)
                            placeholderText: qsTr("Find a command, key or button…")
                            onTextChanged: _root.rebuild()
                        }
                        Button { text: qsTr("Open All"); onClicked: _root.setAll(true) }
                        Button { text: qsTr("Close All"); onClicked: _root.setAll(false) }
                    }
                    Rectangle {
                        visible: !_root._compareTab
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(520)
                        color: Style.bgWell
                        border.color: Style.line
                        radius: Style.dp(4)
                        clip: true

                        ListView {
                            id: _list
                            objectName: "eliteCommandList"
                            anchors.fill: parent
                            anchors.margins: 1
                            model: _rows
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar {}
                            section.property: "group"
                            section.criteria: ViewSection.FullString
                            section.labelPositioning: ViewSection.InlineLabels
                                | ViewSection.CurrentLabelAtStart

                            section.delegate: Rectangle {
                                id: _head
                                required property string section
                                readonly property var info: _root._groupInfo[section] || ({})
                                width: _list.width
                                height: Style.dp(44)
                                color: Style.bgCard
                                activeFocusOnTab: true
                                Keys.onSpacePressed: _root.toggleGroup(section)
                                Keys.onReturnPressed: _root.toggleGroup(section)
                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: 1
                                    color: Style.line
                                }
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: Style.dp(12)
                                    anchors.rightMargin: Style.dp(12)
                                    spacing: Style.dp(10)
                                    Label {
                                        text: _head.info.open ? "▾" : "▸"
                                        color: Style.fgMuted
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                        font.bold: true
                                        color: Style.fgStrong
                                        text: _head.section
                                    }
                                    Label {
                                        color: _head.info.toDo ? Style.warn : Style.fgMuted
                                        font.pixelSize: Style.dp(12)
                                        text: _head.info.summary || ""
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: function (mouse) {
                                        if (mouse.button === Qt.RightButton) {
                                            _root._menuGroup = _head.section
                                            _groupMenu.command = null
                                            _groupMenu.heading = true
                                            _groupMenu.openAt(_head, mouse.x, mouse.y)
                                        } else {
                                            _root.toggleGroup(_head.section)
                                        }
                                    }
                                }
                                Rectangle {
                                    visible: _head.activeFocus
                                    anchors.fill: parent
                                    color: Style.clear
                                    border.color: Style.accent
                                }
                            }

                            delegate: Item {
                                id: _rowItem
                                required property string kind
                                required property string cmdId
                                required property string json
                                required property string group
                                readonly property var cmd: kind === "cmd" ? JSON.parse(json) : null
                                readonly property bool picked: !!cmd && !!_root._sel
                                    && _root._sel.id === cmd.id
                                readonly property bool mapped: !!cmd && cmd.offer !== "none"
                                    && !!_root._linkedIds()[cmd.id]
                                visible: kind === "cmd"
                                width: _list.width
                                height: kind === "cmd" ? Style.dp(48) : 0

                                Rectangle {
                                    anchors.fill: parent
                                    color: _rowItem.picked ? Style.bgSelected : Style.clear
                                }
                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: 1
                                    color: Style.line
                                }
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: Style.dp(32)
                                    anchors.rightMargin: Style.dp(12)
                                    spacing: Style.dp(12)
                                    Label {
                                        Layout.fillWidth: true
                                        Layout.preferredWidth: 5
                                        elide: Text.ElideRight
                                        font.bold: true
                                        color: Style.fgStrong
                                        text: _rowItem.cmd ? _rowItem.cmd.name : ""
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        Layout.preferredWidth: 4
                                        elide: Text.ElideRight
                                        color: Style.fgMuted
                                        text: _rowItem.cmd ? _root.rowText(_rowItem.cmd) : ""
                                    }
                                    StatePill {
                                        visible: _rowItem.mapped
                                        text: qsTr("Mapped")
                                        tone: "ok"
                                    }
                                    StatePill {
                                        visible: !!_rowItem.cmd && _rowItem.cmd.offer === "none"
                                        text: qsTr("Not offered")
                                        tone: "muted"
                                    }
                                    HelpMark {
                                        visible: !!_rowItem.cmd && _rowItem.cmd.offer === "none"
                                            && !!_rowItem.cmd.reason
                                        text: _rowItem.cmd ? (_rowItem.cmd.reason || "") : ""
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: function (mouse) {
                                        _root.pick(_rowItem.json, _rowItem.group)
                                        if (mouse.button === Qt.RightButton) {
                                            _root._menuCmd = _rowItem.cmd
                                            _root._menuGroup = _rowItem.group
                                            _cmdMenu.command = _rowItem.cmd
                                            _cmdMenu.mapped = _rowItem.mapped
                                            _cmdMenu.heading = false
                                            _cmdMenu.canUndo = _root._lastUndo !== "" || plugin.canUndo
                                            _cmdMenu.openAt(_rowItem, mouse.x, mouse.y)
                                        }
                                    }
                                }
                            }

                            EmptyState {
                                anchors.centerIn: parent
                                width: parent.width - Style.dp(40)
                                visible: _rows.count === 0 && !_root._working
                                text: _find.text.length
                                    ? qsTr("No command matches.")
                                    : _root._bindingsMissing ? qsTr("Bindings Not Found")
                                    : qsTr("No commands found for this area. Check Elite's Bindings folder below.")
                            }
                        }
                    }
                }

                // Map a command
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 5
                    Layout.alignment: Qt.AlignTop
                    spacing: Style.dp(12)

                    SectionHeading {
                        Layout.fillWidth: true
                        text: qsTr("Map to Control")
                        help: qsTr("Pick a command, press a control and check what will be added. Nothing changes until you press Map to Control, and Undo takes the last mapping back.")
                    }
                    EmptyState {
                        visible: !_root._sel
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(120)
                        text: qsTr("Pick a command in the list.")
                    }
                    ColumnLayout {
                        visible: !!_root._sel
                        Layout.fillWidth: true
                        spacing: Style.dp(12)

                        Label {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            font.pixelSize: Style.dp(16)
                            font.bold: true
                            color: Style.fgStrong
                            text: _root._sel ? _root._sel.name : ""
                        }
                        Label {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            color: Style.fgMuted
                            text: _root._sel
                                ? _root.areaName() + " · " + _root._selGroup + " · "
                                  + _root.boundText(_root._sel)
                                : ""
                        }

                        Label { text: qsTr("Control"); color: Style.fgMuted; font.pixelSize: Style.dp(12) }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Style.dp(10)
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: Style.dp(40)
                                color: Style.bgWell
                                border.color: Style.line
                                radius: Style.dp(4)
                                Label {
                                    anchors.fill: parent
                                    anchors.leftMargin: Style.dp(10)
                                    verticalAlignment: Text.AlignVCenter
                                    elide: Text.ElideRight
                                    color: _root._control ? Style.fgStrong : Style.fgMuted
                                    text: _root._control ? _root._controlText(_root._control)
                                                         : qsTr("No control yet")
                                }
                            }
                            Button {
                                id: _pressButton
                                objectName: "elitePressControl"
                                text: qsTr("Press to Bind Control")
                                enabled: !plugin.profileRunning
                                onClicked: _root.startPress("map")
                                ToolTip.visible: hovered && plugin.profileRunning
                                ToolTip.text: qsTr("The profile is running. Stop it to press a control.")
                            }
                        }
                        Label {
                            visible: _root._pressText.length > 0
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            color: Style.warn
                            text: _root._pressText
                        }

                        Label { text: qsTr("Mode"); color: Style.fgMuted; font.pixelSize: Style.dp(12) }
                        ComboBox {
                            id: _modeBox
                            objectName: "eliteMode"
                            Layout.fillWidth: true
                            model: _root._modes.all
                            onActivated: _root.applyPreview()
                        }

                        RowLayout {
                            spacing: Style.dp(6)
                            Label {
                                text: qsTr("What will be added")
                                color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                            }
                            HelpMark {
                                text: qsTr("This is what Map to Control will do in the open profile, in the mode above. A vJoy output that is not ticked yet gets ticked for you.")
                            }
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: _addCol.implicitHeight + Style.dp(20)
                            color: Style.bgWell
                            border.color: Style.line
                            radius: Style.dp(4)
                            ColumnLayout {
                                id: _addCol
                                anchors.fill: parent
                                anchors.margins: Style.dp(10)
                                spacing: Style.dp(6)
                                Label {
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                    color: Style.fgMuted
                                    visible: !_root._preview
                                    text: !_root._sel || _root._sel.offer !== "none"
                                        ? qsTr("Bind a control to see what will be added.") : ""
                                }
                                Label {
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                    color: Style.warn
                                    visible: !!_root._preview && !!_root._preview.refused
                                    text: _root._preview ? (_root._preview.refused || "") : ""
                                }
                                Label {
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                    color: Style.fg
                                    visible: !!_root._preview && !!_root._preview.now
                                    text: qsTr("This control now does: %1")
                                        .arg(_root._preview ? (_root._preview.now || "") : "")
                                }
                                Repeater {
                                    model: _root._preview && !_root._preview.refused
                                        ? (_root._preview.willAdd || []) : []
                                    delegate: Label {
                                        required property string modelData
                                        Layout.fillWidth: true
                                        wrapMode: Text.Wrap
                                        color: Style.fgStrong
                                        text: modelData
                                    }
                                }
                                Repeater {
                                    model: _root._preview && !_root._preview.refused
                                        ? (_root._preview.willTick || []) : []
                                    delegate: Label {
                                        required property string modelData
                                        Layout.fillWidth: true
                                        wrapMode: Text.Wrap
                                        color: Style.fgMuted
                                        text: qsTr("Will be ticked: %1").arg(modelData)
                                    }
                                }
                            }
                        }
                        InUseBox {
                            objectName: "eliteInUseMap"
                            visible: !!_root._inUse && _root._inUse["for"] === "map" && !_root._inUseOk
                            Layout.fillWidth: true
                            used: _root._inUse ? _root._inUse.used : []
                            commandName: _root._inUse && _root._inUse.used.length ? _root._inUse.used[0].name : ""
                            controlText: _root._inUse && _root._inUse.used.length
                                ? (_root._inUse.used[0].control || "") : ""
                            onUseAnyway: _root._inUseOk = true
                            onChangeMine: _root.changeMine("map")
                            onChangeOther: _root.changeOther("map")
                        }
                        ColumnLayout {
                            visible: !!_root._preview && !!_root._preview.now
                            spacing: 0
                            RadioButton {
                                text: qsTr("Add beside what it does now")
                                checked: !_root._replace
                                onClicked: { _root._replace = false; _root.applyPreview() }
                            }
                            RadioButton {
                                text: qsTr("Replace what it does now")
                                checked: _root._replace
                                onClicked: { _root._replace = true; _root.applyPreview() }
                            }
                        }

                        LibraryButtons {
                            Layout.fillWidth: true
                            items: [
                                { id: "map", text: qsTr("Map to Control"), kind: "main",
                                  enabled: !!_root._request && !!_root._preview
                                      && !_root._preview.refused && !plugin.profileRunning
                                      && (!_root._inUse || _root._inUseOk),
                                  tip: plugin.profileRunning
                                      ? qsTr("The profile is running. Stop it first.")
                                      : !_root._control ? qsTr("Bind a control first.")
                                      : (_root._preview && _root._preview.refused) || "" },
                                { id: "undo", text: qsTr("Undo"), kind: "plain",
                                  enabled: plugin.canUndo && !plugin.profileRunning,
                                  tip: qsTr("Nothing to undo yet.") }
                            ]
                            onChosen: id => id === "map" ? _root.map() : _root.undo()
                        }
                    }

                    // Rebind in Elite: shown only when the control pressed is already used.
                    ColumnLayout {
                        visible: !!_root._inUse && _root._inUse["for"] === "rebind"
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
                        Label {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            font.bold: true
                            color: Style.fgStrong
                            text: qsTr("Rebind %1 in Elite").arg(_root._rebindCmd ? _root._rebindCmd.name : "")
                        }
                        InUseBox {
                            objectName: "eliteInUseRebind"
                            Layout.fillWidth: true
                            used: _root._inUse ? _root._inUse.used : []
                            commandName: _root._inUse && _root._inUse.used.length ? _root._inUse.used[0].name : ""
                            controlText: _root._inUse && _root._inUse.used.length
                                ? (_root._inUse.used[0].control || "") : ""
                            onUseAnyway: _root._doRebind()
                            onChangeMine: _root.changeMine("rebind")
                            onChangeOther: _root.changeOther("rebind")
                        }
                    }
                }
            }

            // vJoy Order
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Style.dp(12)
                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("vJoy Order…")
                    help: qsTr("Elite counts its vJoy devices in its own order. Use Check on each one so Gremlin knows which vJoy device Elite means. Do this once.")
                }
                LibraryWarnings {
                    objectName: "eliteVjoyWarnings"
                    title: qsTr("Check your vJoy devices")
                    lines: _root._order.devices ? _root._vjoyWarnings() : []
                }
                Label {
                    visible: !(_root._order.devices || []).length
                    color: Style.fgMuted
                    text: qsTr("Elite's file uses no vJoy devices.")
                }
                Repeater {
                    model: _root._order.devices || []
                    delegate: ColumnLayout {
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        spacing: Style.dp(4)
                        RowLayout {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Style.dp(48)
                            spacing: Style.dp(12)
                            Label {
                                Layout.preferredWidth: Style.dp(160)
                                font.bold: true
                                color: Style.fgStrong
                                text: qsTr("Elite's vJoy %1").arg(modelData.eliteIndex + 1)
                            }
                            Label {
                                color: Style.fg
                                text: qsTr("is vJoy device %1").arg(modelData.vjoy)
                            }
                            StatePill {
                                text: modelData.confirmed ? qsTr("Confirmed") : qsTr("Not confirmed")
                                tone: modelData.confirmed ? "ok" : "warn"
                            }
                            Button {
                                objectName: "eliteCheck_" + index
                                text: qsTr("Check")
                                enabled: !plugin.profileRunning
                                onClicked: { _root._check = null; _root.startPress("order:" + index) }
                            }
                            HelpMark {
                                text: qsTr("Move a control that sends to this vJoy device. Gremlin checks it matches the order Elite expects.")
                            }
                            Item { Layout.fillWidth: true }
                        }
                        RowLayout {
                            visible: !!_root._check && _root._check.index === index
                            Layout.fillWidth: true
                            spacing: Style.dp(10)
                            Label {
                                objectName: "eliteCheckResult"
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                color: Style.warn
                                text: _root._check ? _root._check.text : ""
                            }
                            Repeater {
                                model: _root._check && _root._check.index === index ? _root._check.picks : []
                                delegate: Button {
                                    required property var modelData
                                    objectName: "eliteUseVjoy_" + modelData
                                    text: qsTr("Use vJoy device %1").arg(modelData)
                                    onClicked: _root.useVjoy(_root._check.index, modelData)
                                }
                            }
                        }
                    }
                }
            }

            // Elite's Bindings folder and the Game folder
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Style.dp(12)
                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Elite's Bindings folder")
                    help: qsTr("Where Elite keeps its keybinds files, usually %LOCALAPPDATA%\\Frontier Developments\\Elite Dangerous\\Options\\Bindings. Change it only if Elite keeps them somewhere else. Read Again reads the files once more.")
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    TextField {
                        id: _folderField
                        objectName: "eliteFolderField"
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(36)
                        placeholderText: _root._settings.standardFolder
                    }
                    Button {
                        objectName: "eliteUseBindingsFolder"
                        text: qsTr("Use This Folder")
                        enabled: _folderField.text.length > 0
                            && _folderField.text !== _root._settings.bindingsFolder
                        onClicked: _root.ask("set_settings", { bindingsFolder: _folderField.text },
                                             "set_settings")
                    }
                    Button { text: qsTr("Read Again"); onClicked: _root.reloadAll() }
                }

                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Game folder")
                    help: qsTr("Where Elite is installed. Gremlin looks for it itself and reads the game's own keybinds from it. Type a folder here only when it is not found, or to use another one; a typed folder wins.")
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    TextField {
                        id: _gameField
                        objectName: "eliteGameFolderField"
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(36)
                        placeholderText: _root._settings.detectedGame
                            ? _root._settings.detectedGame : qsTr("Not found")
                    }
                    Button {
                        objectName: "eliteUseGameFolder"
                        text: qsTr("Use This Game Folder")
                        enabled: _gameField.text.length > 0
                            && _gameField.text !== _root._settings.gameFolder
                        onClicked: _root.ask("set_settings", { gameFolder: _gameField.text },
                                             "set_settings")
                    }
                }
                Label {
                    objectName: "eliteGameFound"
                    visible: !_gameField.text.length && !!_root._settings.detectedGame
                    color: Style.fgMuted
                    text: qsTr("Found automatically in %1.").arg(_root._settings.detectedFrom || "")
                }
            }

            // Changed in Elite
            ColumnLayout {
                Layout.fillWidth: true
                Layout.bottomMargin: Style.dp(24)
                spacing: Style.dp(12)
                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Changed in Elite")
                    help: qsTr("These mappings no longer match the keys in Elite's file. Nothing changes until you press Update.")
                }
                Label {
                    visible: !_root._changed.length
                    color: Style.fgMuted
                    text: qsTr("Nothing has changed in Elite since you mapped your commands.")
                }
                Repeater {
                    model: _root._changed
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(48)
                        spacing: Style.dp(12)
                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 4
                            elide: Text.ElideRight
                            font.bold: true
                            color: Style.fgStrong
                            text: modelData.name
                        }
                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 5
                            elide: Text.ElideRight
                            color: Style.fgMuted
                            text: qsTr("Was %1, now %2").arg(modelData.was).arg(modelData.now)
                        }
                        Button {
                            text: qsTr("Update")
                            enabled: !plugin.profileRunning
                            onClicked: _root.updateOne(modelData)
                        }
                    }
                }
                Button {
                    visible: _root._changed.length > 1
                    text: qsTr("Update All")
                    enabled: !plugin.profileRunning
                    onClicked: _root.updateAll()
                }
            }
        }
    }

    function areaName() {
        return areas[Math.min(_tabs.currentIndex, 3)].name
    }

    TextEdit { id: _clip; visible: false }

    PressPopup {
        id: _pressPopup
        objectName: "elitePressPopup"
        text: _root._pressFor === "rebind" ? qsTr("Press a key or control…") : qsTr("Press a control…")
        onCancelled: if (_root._pressFor !== "") _root.cancelPress()
    }

    Popup {
        id: _findUses
        objectName: "eliteFindUses"
        property string commandName: ""
        property var rows: []
        function show(name, list) { commandName = name; rows = list; open() }
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        padding: Style.dp(12)
        width: Math.min(Style.dp(480), _root.width - Style.dp(40))
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: Rectangle { color: Style.background; border.color: Style.line; border.width: 1 }

        ColumnLayout {
            anchors.fill: parent
            spacing: Style.dp(8)
            Label {
                Layout.fillWidth: true
                font.bold: true
                wrapMode: Text.Wrap
                text: qsTr("Where %1 is used").arg(_findUses.commandName)
            }
            Label {
                visible: _findUses.rows.length === 0
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: qsTr("No binding is linked to this command.")
            }
            Repeater {
                model: _findUses.rows
                delegate: RowLayout {
                    required property var modelData
                    required property int index
                    objectName: "eliteFindUsesRow_" + index
                    Layout.fillWidth: true
                    spacing: Style.dp(8)
                    Label {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: (modelData.deviceName || modelData.device || "") + "  ·  "
                              + (modelData.input || "") + (modelData.mode ? "  ·  " + modelData.mode : "")
                    }
                    Button {
                        objectName: "eliteFindUsesGo_" + index
                        text: qsTr("Go to Binding")
                        onClicked: {
                            plugin.goToBinding(JSON.stringify(modelData))
                            _findUses.close()
                        }
                    }
                }
            }
            Button {
                Layout.alignment: Qt.AlignRight
                text: qsTr("Close")
                onClicked: _findUses.close()
            }
        }
    }

    CommandMenu {
        id: _cmdMenu
        objectName: "eliteCommandMenu"
        onChosen: function (action) { _root._cmdAction(action, _root._menuCmd, _root._menuGroup) }
    }

    CommandMenu {
        id: _groupMenu
        objectName: "eliteGroupMenu"
        onChosen: function (action) { _root._groupAction(action, _root._menuGroup) }
    }
}
