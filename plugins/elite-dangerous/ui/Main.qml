// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Elite Dangerous plugin's window (15-plugins S11, S15-S20): Elite's commands by area in
// folding groups with Keyboard and Controller columns, the Keybinds bar (import, Make Active),
// Missing devices, Hardware (every keybinds; Reset to Default and Apply for your own), Conflicts,
// Compare, Map to Control, Rebind in Elite, vJoy Order, Elite's Bindings folder (watched in the
// background, Snapshots with Restore) and what changed in Elite.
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

    title: qsTr("Elite Dangerous: Commands")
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
    EscapeCloses { host: _root; enabled: _root._pressFor === "" && !_findUses.opened && !_movePopup.opened
                  && !_missingBox.detailsOpen }

    // ---- State -----------------------------------------------------------------------------
    readonly property var areas: [
        { id: "general", name: "General" },
        { id: "ship", name: "Ship" },
        { id: "srv", name: "SRV" },
        { id: "on-foot", name: "On Foot" }
    ]
    // The tabs: the four commands tabs, then Compare (fifth) and Conflicts (sixth). The area
    // stays the last real one while those two show.
    readonly property var _tabModel: areas.concat([{ id: "compare", name: "Compare" },
                                                   { id: "conflicts", name: "Conflicts" },
                                                   { id: "accepted", name: "Accepted" }])
    readonly property string area: areas[Math.max(0, Math.min(_tabs.currentIndex, 3))].id
    readonly property bool _compareTab: _tabs.currentIndex === 4
    readonly property bool _conflictsTab: _tabs.currentIndex === 5
    readonly property bool _acceptedTab: _tabs.currentIndex === 6
    readonly property bool _commandsTab: _tabs.currentIndex >= 0 && _tabs.currentIndex < 4
    // Column widths shared by the group heading and the rows, so they line up.
    // The commands list's columns (S45): name, key, controller, then the tail takes the rest.
    // _colOver holds the widths the user dragged (pixels, 0 = the column's own width).
    property var _colOver: [0, 0, 0]
    property real _listOver: 0           // the list's dragged height in pixels (0 = usual)
    readonly property real _colGap: Style.dp(12)
    readonly property real _colX0: Style.dp(32)
    readonly property real _colAvail: Math.max(0, _list.width - Style.dp(32) - Style.dp(12) - 3 * Style.dp(12))
    readonly property real _colMin: Style.dp(60)
    readonly property real _defKb: Math.round(_list.width * 0.22)
    readonly property real _defCtl: Math.round(_list.width * 0.28)
    readonly property real _defName: Math.max(Style.dp(120), _colAvail - _defKb - _defCtl - Style.dp(170))
    readonly property real _colName: Math.max(_colMin, Math.min(_colOver[0] || _defName,
        _colAvail - 2 * _colMin - _colMin))
    readonly property real _colKb: Math.max(_colMin, Math.min(_colOver[1] || _defKb,
        _colAvail - _colName - 2 * _colMin))
    readonly property real _colCtl: Math.max(_colMin, Math.min(_colOver[2] || _defCtl,
        _colAvail - _colName - _colKb - _colMin))
    readonly property real _colTail: Math.max(0, _colAvail - _colName - _colKb - _colCtl)
    readonly property real _xKb: _colX0 + _colName + _colGap
    readonly property real _xCtl: _xKb + _colKb + _colGap
    readonly property real _xTail: _xCtl + _colCtl + _colGap
    readonly property real _listHeight: _listOver > 0 ? _listOver : Style.dp(520)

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
    property bool _tabApplied: false   // the remembered tab was taken from the settings
    property bool _notBound: false     // the Not bound filter
    property var _unboundCounts: ({})  // area id -> commands with nothing bound
    property bool _layoutApplied: false
    property var _missing: ({ missing: [], log: [] })   // device_check
    property var _snapshots: []        // snapshots, newest first
    property var _conflicts: []        // conflicts pairs
    property var _hwPicks: ({})        // own keybinds: device key -> chosen swap, until Apply
    property var _movePlan: null       // the move_plan reply waiting for Apply or Cancel
    property real _kbTextWidth: 0      // the widest keybinds name, in pixels
    property var _pendingGoto: null    // {area, id}: a command to scroll to once its list shows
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

    readonly property bool _working: _pendingCount > 0 || plugin.busy || _filesBusy
    // File Apply and Undo answer later through plugin.filesDone (request id -> what follows).
    property var _filesPending: ({})
    property var _filesEarly: ({})    // answers that came before their id was recorded
    property int _filesCount: 0
    readonly property bool _filesBusy: _filesCount > 0

    // ---- Calls -----------------------------------------------------------------------------
    property var _devices: []          // the host's device list (plugin.devices())
    readonly property var _needsDevices: ["hardware", "set_hardware", "list_commands",
                                          "rebind_plan", "make_active_plan", "move_plan",
                                          "device_check", "conflicts"]

    function _loadDevices() {
        var d = _j(plugin.devices())
        _devices = Array.isArray(d) ? d : (d.devices || [])
        _loadFeeds()
    }

    // 15 S47: what feeds each vJoy output in the open Gremlin profile (plugin.vjoyFeeds). A host
    // that doesn't offer it leaves _feeds null and the window behaves as before.
    property var _feeds: null
    function _loadFeeds() {
        if (typeof plugin.vjoyFeeds !== "function") return
        var f = _parseOr(plugin.vjoyFeeds(), null)
        _feeds = (f && f.ok) ? f : null
    }

    function ask(method, args, kind, ctx) {
        _ask(method, args, kind, ctx, false)
    }

    // A call that is not "Working…" and whose failure is not shown (the background tick, saving
    // the remembered tab or the watch switch).
    function askQuiet(method, args, kind) {
        _ask(method, args, kind, undefined, true)
    }

    function _ask(method, args, kind, ctx, quiet) {
        args = args || {}
        if (_needsDevices.indexOf(method) >= 0) args.devices = _devices
        if (_feeds && (method === "device_check" || method === "hardware")) args.feeds = _feeds
        var id = plugin.call(method, JSON.stringify(args || {}))
        if (_early[id] !== undefined) {
            var json = _early[id]
            delete _early[id]
            _handle(kind, ctx, json)
            return
        }
        _pending[id] = { kind: kind, ctx: ctx, quiet: quiet }
        if (!quiet) _pendingCount += 1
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
            if (!p.quiet) _root._pendingCount -= 1
            _root._handle(p.kind, p.ctx, replyJson)
        }
        function onControlPressed(json) {
            var c = _root._parseOr(json, null)
            if (c) _root._pressed(c)
        }
        function onPressRefused(text) {
            _root._pressFor = ""
            _pressPopup.done()
            _root._pressText = text
        }
        function onProfileChanged() { _root.refreshLinks(); _root._loadFeeds(); _root._askMissing() }
        function onFilesDone(requestId, replyJson) {
            var p = _root._filesPending[requestId]
            if (!p) {
                _root._filesEarly[requestId] = replyJson
                return
            }
            delete _root._filesPending[requestId]
            _root._filesCount -= 1
            p(_root._j(replyJson))
        }
    }

    // While the window is open it also looks for what the host's background watch does not
    // hand to it: a change in Elite's keybinds files (the plugin's tick) and a plugged or
    // unplugged device. The same plugin work runs with the window closed (manifest watch,
    // tickSeconds, events).
    Timer {
        id: _poll
        interval: 4000
        repeat: true
        running: _root.visible && _root._settings.watch !== false
        onTriggered: {
            if (_root._pressFor !== "" || _root._rebindCmd) return
            _root.askQuiet("tick", {}, "tick")
            var now = plugin.devices()
            if (_root._devicesText !== "" && now !== _root._devicesText) {
                _root._loadDevices()
                _root._loadMyDevices()
                _root._askMissing()
                _root.ask("hardware", _root._kbArgs({}), "hardware")
            }
            _root._devicesText = now
            if (_root._feeds && _root._feeds.building) {   // the profile index was still building
                _root._loadFeeds()
                if (!_root._feeds || !_root._feeds.building) {
                    _root._askMissing()
                    _root.ask("hardware", _root._kbArgs({}), "hardware")
                }
            }
        }
    }
    property string _devicesText: ""

    function _handle(kind, ctx, replyJson) {
        var reply
        try {
            reply = JSON.parse(replyJson)
        } catch (e) {
            _error = qsTr("The plugin sent an answer Gremlin could not read.")
            return
        }
        if (!reply.ok) {
            if (kind === "tick" || kind === "saved")
                return
            _error = (reply.error && reply.error.text) ? reply.error.text
                : qsTr("The plugin could not do that.")
            if (kind === "preview" || kind === "map")
                _request = null
            if (kind === "madeactive")
                _afterMakeActive()
            if (kind === "menufile" && _menuKb && _menuKb.id === ctx.id) {
                _kbMenu.fileName = ""
                _kbMenu.openAt(ctx.item, ctx.x, ctx.y)
            }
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
            if (!_acceptedLoaded) {
                _acceptedLoaded = true
                _accepted = r.acceptedConflicts || []
            }
            if (!_layoutApplied) {
                _layoutApplied = true
                var c = r.columns || [0, 0, 0]
                _colOver = [c[0] * Style.dp(1), c[1] * Style.dp(1), c[2] * Style.dp(1)]
                _listOver = (r.listHeight || 0) * Style.dp(1)
            }
            // A field the user is typing in is never overwritten by a reload (it gets the saved
            // value back when Apply takes it, or when the window is left without Apply).
            if (!_folderField.edited) _folderField.text = r.bindingsFolder || ""
            if (!_gameField.edited) _gameField.text = r.gameFolder || ""
            if (!_tabApplied) {
                // General the first time, then the last commands tab used (never Compare).
                _tabApplied = true
                for (var ti = 0; ti < 4; ti++)
                    if (areas[ti].id === r.lastTab) _tabs.currentIndex = ti
            }
        } else if (kind === "saved") {
            // Saved only: nothing to show or reload.
        } else if (kind === "tick") {
            if (r.changed) {
                _note = qsTr("Elite saved its keybinds. They were read again.")
                _quietReload()
            }
            if (r.snapshot) ask("snapshots", {}, "snapshots")        } else if (kind === "set_settings") {
            // The new folder was taken: an error from the old one no longer applies, and the
            // field shows the saved value again.
            if (ctx === "folder") _folderField.edited = false
            if (ctx === "game") _gameField.edited = false
            _error = ""
            _clearRead()
            ask("settings", {}, "settings")
            ask("areas", _kbArgs({}), "areas")
            loadArea()
            // The window asked these before the folder was known: ask again now.
            _askExtras()
        } else if (kind === "acceptedUnbound") {
            _acceptedUnbound = r.acceptedUnbound || []
        } else if (kind === "unboundchanged") {
            // Accepted or undone: the lists and the Not bound counts are read again.
            _acceptedUnbound = r.acceptedUnbound || []
            _lists = ({})
            ask("areas", _kbArgs({}), "areas")
            loadArea()
        } else if (kind === "unboundgroup") {
            var ids = r.commands || []
            if (ids.length) ask("accept_unbound", _kbArgs({ commands: ids }), "unboundchanged")
        } else if (kind === "areas") {
            var counts = ({})
            var unb = ({})
            for (var i = 0; i < r.length; i++) {
                counts[r[i].id] = r[i].count
                unb[r[i].id] = r[i].unbound
            }
            _areaCounts = counts
            _unboundCounts = unb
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
            _measureKb()
            _syncPicker()
        } else if (kind === "props") {
            _props = r
            _kbProps.focusName = _renameNext
            _renameNext = false
            _kbProps.open()
        } else if (kind === "duplicated") {
            _note = qsTr("Made %1.").arg(r.name || "")
            ask("keybinds", {}, "keybinds")
        } else if (kind === "exported") {
            _note = qsTr("Exported to %1.").arg(r.path || "")
        } else if (kind === "menufile") {
            if (_menuKb && _menuKb.id === ctx.id) {
                _kbMenu.fileName = _fileBase(r.path)
                _kbMenu.openAt(ctx.item, ctx.x, ctx.y)
            }
        } else if (kind === "keybindsfile") {
            var fp = String(r.path || "").replace(/\\/g, "/")
            _openFolder(fp.substring(0, Math.max(0, fp.lastIndexOf("/"))))
        } else if (kind === "deleted") {
            _note = qsTr("Deleted %1.").arg(ctx || "")
            ask("keybinds", {}, "keybinds")
        } else if (kind === "renamed") {
            if (_props) { var np = _props; np.friendlyName = r.friendlyName || ""; _props = np }
            ask("keybinds", {}, "keybinds")
        } else if (kind === "import") {
            _note = qsTr("Imported %1.").arg(r.name || "")
            if (r.id) _kbId = r.id
            ask("keybinds", {}, "keybinds")
            _switchKeybinds()
        } else if (kind === "hardware") {
            _hardware = r
        } else if (kind === "set_hardware") {
            _hardware = r.devices ? r : _hardware
            ask("hardware", _kbArgs({}), "hardware")
            _lists = ({})
            _clearSel()
            loadArea()
            _askMissing()
        } else if (kind === "movecheck") {
            // With nothing to write the check still shows when some slots were not moved, so
            // their reasons are seen (Apply is then off).
            var notMoved = (r.check && r.check.notMoved) || []
            if (!(r.files || []).length && !notMoved.length) {
                _note = qsTr("Nothing to move: no command uses those devices.")
                return
            }
            _movePlan = r
            _movePopup.open()
        } else if (kind === "missing") {
            _missing = r
        } else if (kind === "dismissed") {
            _askMissing()
        } else if (kind === "snapshots") {
            _snapshots = r.items || []
        } else if (kind === "snapshotplan") {
            _applyPlan(r, qsTr("Restored Elite's keybinds from the snapshot."), function (ok) {
                if (ok) _afterFilesWritten()
            })
        } else if (kind === "conflicts") {
            _conflicts = r.pairs || []
        } else if (kind === "makeplan") {
            // "Made active as" is recorded only once the host has written the files.
            var madeId = _kbId
            var madeName = r.name || ""
            _applyPlan(r, qsTr("%1 is now active in Elite.").arg(_kbItem() ? _kbItem().name : ""),
                       function (ok) {
                if (ok) ask("made_active", { keybinds: madeId, name: madeName }, "madeactive")
                else _afterMakeActive()
            })
        } else if (kind === "madeactive") {
            _afterMakeActive()
        } else if (kind === "rebindplan") {
            _applyPlan(r, qsTr("Rebound %1 in Elite.").arg(_rebindCmd ? _rebindCmd.name : ""), function (ok) {
                if (!ok) return
                _rebindCmd = null
                _rebindControl = null
                _inUse = null
                _lists = ({})
                loadArea()
                refreshLinks()
                _askExtras()
                ask("areas", _kbArgs({}), "areas")
                _continueAfterRebind()
            })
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
        _devicesText = plugin.devices()
        _askExtras()
    }

    // The pieces that depend on the keybinds on show: hardware, missing devices, conflicts,
    // snapshots.
    function _askExtras() {
        ask("hardware", _kbArgs({}), "hardware")
        _askMissing()
        ask("conflicts", _kbArgs({}), "conflicts")
        ask("accepted_unbound", _kbArgs({}), "acceptedUnbound")
        ask("snapshots", {}, "snapshots")
    }

    // S52: remember Elite's current load report as seen; the banner turns grey.
    function dismissReport() {
        var sig = _missing.logSignature
        if (sig) ask("dismiss_report", { signature: sig }, "dismissed")
    }

    function _askMissing() {
        ask("device_check", _kbArgs({}), "missing")
    }

    // Elite's files were written (a restore): read everything again, keeping the open groups,
    // the Find text and the picked command.
    function _afterFilesWritten() {
        _lists = ({})
        ask("keybinds", {}, "keybinds")
        ask("areas", _kbArgs({}), "areas")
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
        ask("areas", _kbArgs({}), "areas")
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
        _hwPicks = ({})
        _compareWith = ""
        _conflicts = []
        _error = ""
        ask("areas", _kbArgs({}), "areas")
        loadArea()
        refreshLinks()
        _askExtras()
        if (_compareTab) _loadCompare()
    }

    function _loadMyDevices() {
        try {
            _myDevices = JSON.parse(plugin.devices())
        } catch (e) {
            _myDevices = []
        }
    }

    // Where the keybinds picked to compare are in the Compare with list (-1: none picked).
    function _compareIndex() {
        var items = (_kb.items || []).filter(function (it) { return it.id !== _kbId })
        for (var i = 0; i < items.length; i++)
            if (items[i].id === _compareWith) return i
        return -1
    }

    function _loadCompare() {
        var other = _compareWith
        // Nothing is picked for the user: the tab says so until a choice is made.
        if (!other.length) { _compare = null; return }
        ask("compare", { left: _kbId, right: other, area: area,
                         onlyDifferent: _compareOnlyDiff }, "compare")
    }

    function importKeybinds(path) {
        _error = ""
        // "from" is the folder the file came from ("Downloads"), shown in Keybinds Properties.
        var parts = String(path).replace(/\\/g, "/").split("/")
        ask("import_keybinds", { path: path, from: parts.length > 1 ? parts[parts.length - 2] : "" },
            "import")
    }

    // How the Keybinds drop-down shows one keybinds (S50): the default name, or the friendly
    // name with Elite's name and "imported" after it in grey.
    function _kbTitle(it) {
        if (it.source !== "imported") {
            // Your own keybinds: a friendly name replaces "Your keybinds", the presets stay.
            if (!it.friendlyName) return it.name
            var at = it.name.indexOf(" (")
            return it.friendlyName + (at >= 0 ? it.name.substring(at) : "")
        }
        return it.friendlyName ? it.friendlyName : qsTr("%1 (imported)").arg(it.name)
    }
    function _kbNote(it) {
        return (it.source === "imported" && it.friendlyName)
            ? qsTr("(%1, imported)").arg(it.name) : ""
    }

    // Keybinds Properties (S50).
    property var _props: null
    function openProperties() {
        ask("keybinds_properties", { keybinds: _kbId }, "props")
    }
    function renameKeybinds(name) {
        ask("set_friendly_name", { keybinds: _kbId, name: name }, "renamed")
    }

    // ---- The Keybinds drop-down's right-click menu (S51) -----------------------------------
    property bool _renameNext: false   // the next Properties box starts on its Name box
    property var _menuKb: null         // the entry the menu was opened for

    function _kbRowNames() {
        return (_kb.items || []).map(function (it) { return _kbTitle(it) })
    }
    function _kbByRow(row) {
        var want = String(row === undefined ? "" : row).toLowerCase()
        var items = _kb.items || []
        for (var i = 0; i < items.length; i++)
            if (_kbTitle(items[i]).toLowerCase() === want || items[i].id.toLowerCase() === want
                    || String(items[i].name).toLowerCase() === want)
                return items[i]
        return null
    }
    // The menu's actions work on the entry the row names: it becomes the one on show.
    function _selectKb(it) {
        if (it.id === _kbId) return
        _kbId = it.id
        _switchKeybinds()
        _syncPicker()
    }
    // The menu opens for the entry; for Elite's own keybinds (which can use several presets) it
    // first asks which file Duplicate and Export copy, to name it ("Export Custom.4.2.binds...").
    // The row of the open drop-down the right-click menu acts on (-1: no menu). It shows
    // highlighted and keeps the list open while the menu is up (S51).
    property int _kbMenuIndex: -1
    function openKbMenu(it, item, x, y, index) {
        _kbMenuIndex = index === undefined ? -1 : index
        _menuKb = it
        _kbMenu.entry = it
        _kbMenu.fileName = ""
        _kbMenu.canUndo = _filesUndo
        _kbMenu.busy = _filesBusy
        if (it.source === "imported") {
            _kbMenu.openAt(item, x, y)
            return
        }
        ask("keybinds_file", { keybinds: it.id }, "menufile", { item: item, x: x, y: y, id: it.id })
    }
    function _fileBase(path) {
        var f = String(path || "").replace(/\\/g, "/")
        return f.substring(f.lastIndexOf("/") + 1)
    }
    function _exportName(it) {
        if (it.source === "imported") return it.name + ".binds"
        return _kbMenu.fileName.length ? _kbMenu.fileName : qsTr("Keybinds.binds")
    }
    function exportKeybinds(it, path) {
        ask("export_keybinds", { keybinds: it.id, path: path }, "exported")
    }
    function deleteKeybinds(it) {
        var shown = _kbTitle(it)
        Commands.ask(_root, {
            title: qsTr("Delete %1?").arg(shown),
            text: qsTr("Gremlin's copy of these keybinds is removed. Elite's own files are not touched."),
            undoable: false,
            action: qsTr("Delete"),
            onAccept: function () { ask("delete_keybinds", { id: it.id }, "deleted", shown) }
        })
    }

    // Width of the widest keybinds name, so the picker shows its text in full.
    function _measureKb() {
        var items = _kb.items || []
        var w = 0
        for (var i = 0; i < items.length; i++) {
            _kbMetrics.text = _kbTitle(items[i]) + (_kbNote(items[i]) ? "  " + _kbNote(items[i]) : "")
            w = Math.max(w, _kbMetrics.advanceWidth)
        }
        _kbTextWidth = w
    }

    // Conflicts counts only the open pairs; Accepted the pairs kept with Keep Both (S34).
    readonly property int _conflictCount: _conflictsView.openCount
    readonly property int _acceptedCount: _conflictsView.acceptedCount
    property var _accepted: []          // keys of the kept pairs, kept in the plugin's settings
    property bool _acceptedLoaded: false
    property var _acceptedUnbound: []   // commands accepted as unbound (S53): {command, name, area, areaName, group}
    function _setAccepted(list) {
        _accepted = list
        askQuiet("save_settings", { acceptedConflicts: list }, "saved")
    }

    // The number after a tab's name: its commands, or those with nothing bound while the
    // Not bound box is ticked.
    function _tabCount(id) {
        var n = _notBound ? _unboundCounts[id] : _areaCounts[id]
        return n ? "  " + n : ""
    }

    function _openFolder(path) {
        var r = _j(plugin.openPath(path))
        if (r.ok === false) _error = r.text || qsTr("Gremlin could not open that folder.")
    }

    function _folderPath(field, fallback) {
        return field.text.trim() || fallback || ""
    }

    // ---- Hardware: Reset to Default and Apply (own keybinds) -------------------------------
    function _sameSwap(a, b) {
        if (!a || !b) return false
        if (a.empty || b.empty) return !!a.empty && !!b.empty
        if (a.same || b.same) return !!a.same && !!b.same
        return !!a.guid && a.guid === b.guid
    }

    function pickHardware(key, swap) {
        var p = ({})
        for (var k in _hwPicks) p[k] = _hwPicks[k]
        p[key] = swap
        _hwPicks = p
    }

    function applyHardware() {
        if (_filesBusy) return
        var it = _kbItem()
        if (it && !it.active) {
            _error = qsTr("Apply changes the keybinds that are active in Elite. Make these active first.")
            return
        }
        var moves = []
        var devs = _hardware.devices || []
        for (var i = 0; i < devs.length; i++) {
            var pick = _hwPicks[devs[i].key]
            if (pick !== undefined && !_sameSwap(pick, devs[i].default))
                moves.push({ from: devs[i].key, to: pick })
        }
        if (!moves.length) return
        _error = ""
        _note = ""
        ask("move_plan", _kbArgs({ moves: moves }), "movecheck")
    }

    function _doMove() {
        var plan = _movePlan
        _movePopup.close()
        _movePlan = null
        if (!plan) return
        _applyPlan(plan, qsTr("Moved the binds: %1").arg(plan.label || ""), function (ok) {
            if (!ok) return
            _hwPicks = ({})
            _afterFilesWritten()
        })
    }

    function _planText(plan) {
        var t = plan && plan.text ? plan.text : []
        return Array.isArray(t) ? t : [String(t)]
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
    function _unboundId(row) {
        var key = String(row).toLowerCase()
        for (var i = 0; i < _acceptedUnbound.length; i++)
            if (_acceptedUnbound[i].command === row || String(_acceptedUnbound[i].name).toLowerCase() === key)
                return _acceptedUnbound[i].command
        return ""
    }

    function acceptUnbound(cmd) {
        if (cmd) ask("accept_unbound", _kbArgs({ commands: [cmd.id] }), "unboundchanged")
    }

    function undoUnbound(id) {
        if (id) ask("undo_unbound", _kbArgs({ commands: [id] }), "unboundchanged")
    }

    // Every command of the group with nothing bound goes in one go (the plugin names them).
    function acceptGroupUnbound(group) {
        ask("unbound_commands", _kbArgs({ area: area, group: group }), "unboundgroup")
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
        _find.text = ""
        _notBound = false
        if (_tabs.currentIndex === ai) rebuild()
        else _tabs.currentIndex = ai
    }

    function _finishGoto() {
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
                _doRebuild()
                pick(JSON.stringify(groups[gi].commands[ci]), groups[gi].name)
                for (var ri = 0; ri < _rows.count; ri++)
                    if (_rows.get(ri).cmdId === g.id) { _list.positionViewAtIndex(ri, ListView.Center); break }
                return
            }
        }
    }

    function changeConflict(id) {
        var c = _conflictCmd(id)
        if (!c) return
        startRebind({ id: c.command, name: c.name, area: c.area })
    }

    function makeActive() {
        var it = _kbItem()
        if (!it || _filesBusy) return
        _error = ""
        _note = ""
        refreshLinks()
        ask("make_active_plan", { keybinds: _kbId, name: it.name }, "makeplan")
    }

    function _j(v) {
        if (typeof v !== "string") return v || ({})
        return _parseOr(v, ({}))
    }

    // JSON text read, or `fallback` when it isn't JSON (never throws into a binding).
    function _parseOr(text, fallback) {
        try { return JSON.parse(text) } catch (e) { return fallback }
    }

    // Hands a file request to the host (off the window thread); `then(reply)` runs when
    // plugin.filesDone answers it.
    function _filesRequest(id, then) {
        _filesCount += 1
        if (_filesEarly[id] !== undefined) {
            var json = _filesEarly[id]
            delete _filesEarly[id]
            _filesCount -= 1
            then(_j(json))
            return
        }
        _filesPending[id] = then
    }

    // Writes the files of a plan (backup, patch, read back: the host does it, off the window
    // thread) and says so; `then(ok)` runs once the host has answered. One at a time.
    function _applyPlan(plan, doneText, then) {
        if (_filesBusy) {
            _error = qsTr("Gremlin is still changing Elite's files. Try again in a moment.")
            return
        }
        _filesRequest(plugin.applyFiles(JSON.stringify(plan)), function (res) {
            var ok = !(res.ok === false || res.error)
            if (!ok) {
                _error = (res.error && res.error.text) ? res.error.text : (res.error || qsTr("Gremlin could not change Elite's files."))
            } else {
                _lastUndo = "files"
                _filesUndo = true
                _note = doneText
            }
            if (then) then(ok)
        })
    }

    function undoFiles() {
        if (_filesBusy) return
        _error = ""
        _filesRequest(plugin.undoFiles(), function (res) {
            if (res.ok === false || res.error) {
                _error = (res.error && res.error.text) ? res.error.text : (res.error || res.text || qsTr("Gremlin could not undo that."))
                return
            }
            _filesUndo = false
            _lastUndo = ""
            _note = qsTr("Undone: Elite's files are as they were.")
            _lists = ({})
            ask("keybinds", {}, "keybinds")
            loadArea()
            refreshLinks()
        })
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

    // The window's actions (13 S126, 15 S42): one list the controls and action.run share.
    // A control's click calls act(id, args), which runs the declared action's own function.
    property string _actions: ""
    readonly property string _idp: "plugin.eliteDangerous."
    function act(id, args) {
        return Commands.runOwn(_actions, _idp + id, args || ({}))
    }

    Component.onCompleted: {
        _actions = Commands.openWindow(_root, "plugin.eliteDangerous")
        Commands.defineActions(_actions, _declare())
        reloadAll()
    }
    onClosing: Commands.closeWindow(_actions)
    Component.onDestruction: Commands.closeWindow(_actions)
    // Leaving the window without Apply: the folder fields show the saved values again.
    onVisibleChanged: if (!visible) _revertFolderFields()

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
    function _cmdByRow(row) {
        var key = String(row || "").toLowerCase()
        var rows = _cmdRows()
        for (var i = 0; i < rows.length; i++)
            if (String(rows[i].cmd.name).toLowerCase() === key || rows[i].cmd.id === row)
                return rows[i]
        return null
    }

    function _cmdNames() {
        return _cmdRows().map(function (r) { return r.cmd.name })
    }

    function _groupNames() {
        return (_lists[area] || []).map(function (g) { return g.name })
    }

    function _tabNames() {
        return _tabModel.map(function (t) { return t.name })
    }

    // Show in Hardware: scroll to the Hardware line of the device named `row` and mark it.
    function _showDeviceInHardware(row) {
        // `row` is the exact Hardware key ("vJoy:1"); device_check gives the same keys.
        var devs = _hardware.devices || []
        var at = -1
        for (var i = 0; i < devs.length && at < 0; i++)
            if (devs[i].key === row) at = i
        _hardwareBox.highlightRow = at
        if (at < 0) return
        var y = _hardwareBox.mapToItem(_scroll.contentItem, 0, 0).y + _hardwareBox.rowY(at)
        _scroll.contentItem.contentY = Math.max(0, y - Style.dp(80))
    }

    function _rowArg(about, choices) {
        return [{ name: "row", type: "choice", required: true, about: about, choices: choices }]
    }

    function _declare() {
        var P = _idp
        var noRun = qsTr("The profile is running. Stop it first.")
        var needCmd = function (a) { return _cmdByRow(a.row) !== null }
        var cmdWhy = qsTr("No command with that name in this tab.")
        var cmdArg = _rowArg(qsTr("The command's shown name."), function () { return _cmdNames() })
        var cmdRow = function (a) { return _cmdByRow(a.row).cmd }
        var needKb = function (a) { return _kbByRow(a.row) !== null }
        var kbWhy = qsTr("No keybinds with that name in the Keybinds drop-down.")
        var kbRow = _rowArg(qsTr("The keybinds as the Keybinds drop-down shows them."),
                            function () { return _kbRowNames() })
        return [
            { id: P + "import.keybinds", text: qsTr("Import Keybinds…"),
              args: [{ name: "path", type: "string", required: false,
                       about: qsTr("A keybinds file to import; without it the file picker opens.") }],
              run: function (a) { if (a.path) importKeybinds(a.path); else _importPick.open() } },
            { id: P + "keybinds.properties", text: qsTr("Properties…"),
              enabled: function () { return !!_kbItem() },
              reason: function () { return qsTr("No keybinds are chosen.") },
              run: function () { openProperties() } },
            { id: P + "keybinds.properties.close", text: qsTr("Close"),
              run: function () { _kbProps.close() } },
            { id: P + "keybinds.rename", text: qsTr("Rename"),
              args: [{ name: "name", type: "string", required: true,
                       about: qsTr("The friendly name Gremlin shows for the chosen keybinds; empty brings back the default name.") }],
              enabled: function () { return !!_kbItem() },
              reason: function () { return qsTr("No keybinds are chosen.") },
              run: function (a) { renameKeybinds(String(a.name === undefined ? "" : a.name)) } },
            { id: P + "keybinds.menu.properties", text: qsTr("Properties…"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { _selectKb(_kbByRow(a.row)); openProperties() } },
            { id: P + "keybinds.menu.rename", text: qsTr("Rename…"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { _selectKb(_kbByRow(a.row)); _renameNext = true; openProperties() } },
            { id: P + "keybinds.menu.makeActive", text: qsTr("Make Active"), args: kbRow,
              enabled: function (a) { return needKb(a) && !_kbByRow(a.row).active && !_filesBusy },
              reason: function () { return qsTr("These keybinds are already active, or Elite's files are busy.") },
              run: function (a) { _selectKb(_kbByRow(a.row)); makeActive() } },
            { id: P + "keybinds.menu.undoInElite", text: qsTr("Undo in Elite"), undoable: true, args: kbRow,
              enabled: function (a) { return needKb(a) && !!_kbByRow(a.row).active && _filesUndo && !_filesBusy },
              reason: function () { return qsTr("These are not the active keybinds, or there is no change to Elite's files to undo.") },
              run: function (a) { _selectKb(_kbByRow(a.row)); undoFiles() } },
            { id: P + "keybinds.menu.compare", text: qsTr("Compare with Active"), args: kbRow,
              enabled: function (a) { return needKb(a) && !_kbByRow(a.row).active },
              reason: function () { return qsTr("These are the active keybinds.") },
              run: function (a) {
                  _selectKb(_kbByRow(a.row))
                  _compareWith = _kb.active
                  _tabs.currentIndex = 4
                  _loadCompare() } },
            { id: P + "keybinds.menu.duplicate", text: qsTr("Duplicate"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { ask("duplicate_keybinds", { keybinds: _kbByRow(a.row).id }, "duplicated") } },
            { id: P + "keybinds.menu.export", text: qsTr("Export…"),
              args: kbRow.concat([{ name: "path", type: "string", required: false,
                                    about: qsTr("Where to save the .binds copy; without it a save dialog opens.") }]),
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) {
                  var it = _kbByRow(a.row)
                  if (a.path) { exportKeybinds(it, String(a.path)); return }
                  _exportPick.target = it
                  _exportPick.currentFile = "file:///" + _exportName(it)
                  _exportPick.open() } },
            { id: P + "keybinds.menu.showInFolder", text: qsTr("Show in Folder"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { ask("keybinds_file", { keybinds: _kbByRow(a.row).id }, "keybindsfile") } },
            { id: P + "keybinds.menu.delete", text: qsTr("Delete"), destructive: true, args: kbRow,
              enabled: function (a) { return needKb(a) && _kbByRow(a.row).source === "imported" },
              reason: function (a) { return needKb(a) ? qsTr("Your own keybinds are Elite's files; Gremlin does not delete them.") : kbWhy },
              run: function (a) { deleteKeybinds(_kbByRow(a.row)) } },
            { id: P + "make.active", text: qsTr("Make Active"),
              enabled: function () { return !!_kbItem() && !_kbItem().active && !_filesBusy },
              reason: function () { return qsTr("These keybinds are already active, or Elite's files are busy.") },
              run: function () { makeActive() } },
            { id: P + "undo.files", text: qsTr("Undo in Elite"), undoable: true,
              enabled: function () { return _filesUndo && !_filesBusy },
              reason: function () { return qsTr("There is no change to Elite's files to undo.") },
              run: function () { undoFiles() } },
            { id: P + "tab.select", text: qsTr("Tab"),
              args: _rowArg(qsTr("The tab's shown name."), function () { return _tabNames() }),
              run: function (a) {
                  var n = _tabNames().map(function (x) { return x.toLowerCase() }).indexOf(String(a.row).toLowerCase())
                  if (n >= 0) _tabs.currentIndex = n } },
            { id: P + "compare.onlyDifferences", text: qsTr("Only Differences"),
              args: [{ name: "value", type: "bool", required: true, about: qsTr("On or off.") }],
              checked: function () { return _compareOnlyDiff },
              run: function (a) { _compareOnlyDiff = !!a.value; _loadCompare() } },
            { id: P + "filter.notBound", text: qsTr("Not bound"),
              args: [{ name: "value", type: "bool", required: true, about: qsTr("On or off.") }],
              checked: function () { return _notBound },
              run: function (a) { _notBound = !!a.value; rebuild() } },
            { id: P + "groups.openAll", text: qsTr("Open All"), run: function () { setAll(true) } },
            { id: P + "groups.closeAll", text: qsTr("Close All"), run: function () { setAll(false) } },
            { id: P + "group.toggle", text: qsTr("Open or close a group"),
              args: _rowArg(qsTr("The group's shown name."), function () { return _groupNames() }),
              run: function (a) { toggleGroup(a.row) } },
            { id: P + "group.closeOthers", text: qsTr("Close Other Groups"),
              args: _rowArg(qsTr("The group to leave open."), function () { return _groupNames() }),
              run: function (a) { _doGroupAction("close-others", a.row) } },
            { id: P + "command.select", text: qsTr("Select Command"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _cmdByRow(a.row); pick(JSON.stringify(r.cmd), r.group) } },
            { id: P + "command.map", text: qsTr("Map to Control…"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _cmdByRow(a.row); _menuCmd = r.cmd; _doCmdAction("bind", r.cmd, r.group) } },
            { id: P + "command.findUses", text: qsTr("Find uses…"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _cmdByRow(a.row); _doCmdAction("find", r.cmd, r.group) } },
            { id: P + "command.goTo", text: qsTr("Go to Binding"), args: cmdArg,
              enabled: function (a) { return needCmd(a) && !!_linkedIds()[_cmdByRow(a.row).cmd.id] },
              reason: function () { return qsTr("This command is not mapped yet.") },
              run: function (a) { var r = _cmdByRow(a.row); _doCmdAction("goto", r.cmd, r.group) } },
            { id: P + "command.removeBinding", text: qsTr("Remove Binding"), args: cmdArg,
              destructive: true, undoable: true,
              enabled: function (a) { return needCmd(a) && !!_linkedIds()[_cmdByRow(a.row).cmd.id] },
              reason: function () { return qsTr("This command is not mapped yet.") },
              run: function (a) { var r = _cmdByRow(a.row); _doCmdAction("remove", r.cmd, r.group) } },
            { id: P + "command.copyName", text: qsTr("Copy Name"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _cmdByRow(a.row); _doCmdAction("copy-name", r.cmd, r.group) } },
            { id: P + "command.copyKey", text: qsTr("Copy Key"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _cmdByRow(a.row); _doCmdAction("copy-key", r.cmd, r.group) } },
            { id: P + "command.rebind", text: qsTr("Rebind in Elite…"), args: cmdArg,
              destructive: true, undoable: true,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _cmdByRow(a.row); _doCmdAction("rebind", r.cmd, r.group) } },
            { id: P + "press.control", text: qsTr("Press to Bind Control"),
              enabled: function () { return !plugin.profileRunning },
              reason: function () { return qsTr("The profile is running. Stop it to press a control.") },
              run: function () { startPress("map") } },
            { id: P + "preview.addBeside", text: qsTr("Add beside what it does now"),
              run: function () { _replace = false; applyPreview() } },
            { id: P + "preview.replace", text: qsTr("Replace what it does now"),
              run: function () { _replace = true; applyPreview() } },
            { id: P + "map", text: qsTr("Map to Control"),
              enabled: function () {
                  return !!_request && !!_preview && !_preview.refused && !plugin.profileRunning
                      && (!_inUse || _inUseOk) },
              reason: function () {
                  return plugin.profileRunning ? noRun : !_control ? qsTr("Bind a control first.")
                      : (_preview && _preview.refused) || qsTr("Pick a command and bind a control first.") },
              run: function () { map() } },
            { id: P + "undo", text: qsTr("Undo"), undoable: true,
              enabled: function () { return plugin.canUndo && !plugin.profileRunning },
              reason: function () { return plugin.profileRunning ? noRun : qsTr("Nothing to undo yet.") },
              run: function () { undo() } },
            { id: P + "inUse.map.useAnyway", text: qsTr("Use Anyway"), run: function () { _inUseOk = true } },
            { id: P + "inUse.map.changeMine", text: qsTr("Change Mine"), run: function () { changeMine("map") } },
            { id: P + "inUse.map.changeOther", text: qsTr("Change the other command"),
              run: function () { changeOther("map") } },
            { id: P + "inUse.rebind.useAnyway", text: qsTr("Use Anyway"), run: function () { _doRebind() } },
            { id: P + "inUse.rebind.changeMine", text: qsTr("Change Mine"), run: function () { changeMine("rebind") } },
            { id: P + "inUse.rebind.changeOther", text: qsTr("Change the other command"),
              run: function () { changeOther("rebind") } },
            { id: P + "order.check", text: qsTr("Check"),
              args: _rowArg(qsTr("The Elite vJoy device, as shown (Elite's vJoy 1)."), function () {
                  return (_order.devices || []).map(function (d) { return qsTr("Elite's vJoy %1").arg(d.eliteIndex + 1) }) }),
              enabled: function () { return !plugin.profileRunning },
              reason: function () { return noRun },
              run: function (a) {
                  var d = _order.devices || []
                  for (var i = 0; i < d.length; i++)
                      if (qsTr("Elite's vJoy %1").arg(d[i].eliteIndex + 1).toLowerCase() === String(a.row).toLowerCase()) {
                          _check = null; startPress("order:" + i); return }
              } },
            { id: P + "order.useVjoy", text: qsTr("Use vJoy device"),
              args: [{ name: "vjoy", type: "int", required: true,
                       about: qsTr("One of the vJoy devices the last Check offered.") }],
              enabled: function () { return !!_check && (_check.picks || []).length > 0 },
              reason: function () { return qsTr("Check an Elite vJoy device first.") },
              run: function (a) {
                  if ((_check.picks || []).indexOf(a.vjoy) < 0)
                      return { error: qsTr("The last Check offered vJoy devices %1.").arg(_check.picks.join(", ")),
                               code: "bad_args" }
                  useVjoy(_check.index, a.vjoy)
              } },
            { id: P + "folder.use", text: qsTr("Use This Folder"),
              args: [{ name: "path", type: "string", required: true, about: qsTr("The bindings folder.") }],
              run: function (a) { ask("set_settings", { bindingsFolder: a.path }, "set_settings", "folder") } },
            { id: P + "folder.readAgain", text: qsTr("Read Again"), run: function () { reloadAll() } },
            { id: P + "folder.open", text: qsTr("Open Folder"),
              enabled: function () { return _folderOpenPath(false).length > 0 && plugin.pathExists(_folderOpenPath(false)) },
              reason: function () { return qsTr("The folder does not exist.") },
              run: function () { _openFolder(_folderOpenPath(false)) } },
            { id: P + "game.use", text: qsTr("Use This Game Folder"),
              args: [{ name: "path", type: "string", required: true, about: qsTr("Elite's game folder.") }],
              run: function (a) { ask("set_settings", { gameFolder: a.path }, "set_settings", "game") } },
            { id: P + "game.open", text: qsTr("Open Folder"),
              enabled: function () { return _folderOpenPath(true).length > 0 && plugin.pathExists(_folderOpenPath(true)) },
              reason: function () { return qsTr("The folder does not exist.") },
              run: function () { _openFolder(_folderOpenPath(true)) } },
            { id: P + "watch", text: qsTr("Watch Elite's keybinds in the background"),
              args: [{ name: "value", type: "bool", required: true, about: qsTr("On or off.") }],
              checked: function () { return _settings.watch !== false },
              run: function (a) {
                  var s = _settings
                  s.watch = !!a.value
                  _settings = s
                  askQuiet("save_settings", { watch: !!a.value }, "saved") } },
            { id: P + "update", text: qsTr("Update"),
              args: _rowArg(qsTr("The changed command's shown name."), function () { return _changed.map(function (c) { return c.name }) }),
              enabled: function () { return !plugin.profileRunning },
              reason: function () { return noRun },
              run: function (a) {
                  for (var i = 0; i < _changed.length; i++)
                      if (String(_changed[i].name).toLowerCase() === String(a.row).toLowerCase()) { updateOne(_changed[i]); return } } },
            { id: P + "update.all", text: qsTr("Update All"),
              enabled: function () { return !plugin.profileRunning && _changed.length > 0 },
              reason: function () { return plugin.profileRunning ? noRun : qsTr("Nothing changed in Elite.") },
              run: function () { updateAll() } },
            { id: P + "snapshot.restore", text: qsTr("Restore"), destructive: true, undoable: true,
              args: _rowArg(qsTr("The snapshot's shown date, or its name."), function () { return _snapshots.map(function (s) { return s.when }) }),
              enabled: function () { return !_filesBusy },
              reason: function () { return qsTr("Elite's files are busy.") },
              run: function (a) {
                  for (var i = 0; i < _snapshots.length; i++)
                      if (_snapshots[i].name === a.row || _snapshots[i].when === a.row) {
                          ask("restore_plan", { name: _snapshots[i].name }, "snapshotplan"); return } } },
            { id: P + "move.apply", text: qsTr("Apply"),
              enabled: function () { return !!_movePlan && (_movePlan.files || []).length > 0 && !_filesBusy },
              reason: function () { return qsTr("There is no move to apply.") },
              run: function () { _doMove() } },
            { id: P + "move.cancel", text: qsTr("Cancel"), run: function () { _movePopup.close() } },
            { id: P + "findUses.goTo", text: qsTr("Go to Binding"),
              args: _rowArg(qsTr("The binding as shown: device, input, mode."), function () {
                  return _findUses.rows.map(function (b) { return _findUses.rowText(b) }) }),
              enabled: function () { return _findUses.opened },
              reason: function () { return qsTr("Open Find uses first.") },
              run: function (a) {
                  for (var i = 0; i < _findUses.rows.length; i++)
                      if (_findUses.rowText(_findUses.rows[i]) === a.row) {
                          plugin.goToBinding(JSON.stringify(_findUses.rows[i])); _findUses.close(); return } } },
            { id: P + "findUses.close", text: qsTr("Close"), run: function () { _findUses.close() } },
            { id: P + "missing.details", text: qsTr("Details…"), run: function () { _missingBox.showDetails() } },
            { id: P + "report.dismiss", text: qsTr("Dismiss"),
              enabled: function () { return !!_missing.logSignature && !_missing.logSeen },
              reason: function () { return qsTr("Elite has no new load report to dismiss.") },
              run: function () { _root.dismissReport() } },
            { id: P + "missing.close", text: qsTr("Close"), run: function () { _missingBox.hideDetails() } },
            { id: P + "missing.showInHardware", text: qsTr("Show in Hardware"),
              args: _rowArg(qsTr("The not-found device's Elite name."), function () { return _missingBox.notFoundRows() }),
              run: function (a) { _missingBox.showInHardware(a.row) } },
            { id: P + "hardware.reset", text: qsTr("Reset to Default"),
              enabled: function () { return _hardwareBox.offDefault },
              reason: function () { return qsTr("The hardware is already at its default.") },
              run: function () { _hwPicks = ({}) } },
            { id: P + "hardware.apply", text: qsTr("Apply"),
              enabled: function () { return _hardwareBox.dirty },
              reason: function () { return qsTr("Change a hardware choice first.") },
              run: function () { applyHardware() } },
            { id: P + "conflict.goTo", text: qsTr("Go to"),
              args: _rowArg(qsTr("A command in a conflict, by shown name."), function () { return _conflictCmdNames() }),
              run: function (a) { goToCommand(_conflictId(a.row)) } },
            { id: P + "conflict.change", text: qsTr("Change"),
              args: _rowArg(qsTr("A command in a conflict, by shown name."), function () { return _conflictCmdNames() }),
              run: function (a) { changeConflict(_conflictId(a.row)) } },
            { id: P + "conflict.keepBoth", text: qsTr("Keep Both"),
              args: _rowArg(qsTr("The pair as shown: first command / second command."), function () { return _conflictsView.pairNames() }),
              run: function (a) { _conflictsView.keepBoth(a.row) } },
            { id: P + "conflict.undoKeep", text: qsTr("Undo"),
              args: _rowArg(qsTr("The accepted pair as shown: first command / second command."), function () { return _conflictsView.acceptedNames() }),
              run: function (a) { _conflictsView.undoKeep(a.row) } },
            { id: P + "unbound.accept", text: qsTr("Accept Not Bound"), args: cmdArg,
              run: function (a) {
                  var r = _cmdByRow(a.row)
                  if (!r) return { error: cmdWhy, code: "bad_args" }
                  if (!_isUnbound(r.cmd))
                      return { error: qsTr("%1 already has a key or button, or is already accepted.").arg(r.cmd.name),
                               code: "bad_args" }
                  acceptUnbound(r.cmd)
              } },
            { id: P + "unbound.acceptGroup", text: qsTr("Accept All Not Bound in This Group"),
              args: _rowArg(qsTr("The group's shown name."), function () { return _groupNames() }),
              run: function (a) {
                  if (_groupNames().indexOf(a.row) < 0)
                      return { error: qsTr("No group with that name in this tab."), code: "bad_args" }
                  acceptGroupUnbound(a.row)
              } },
            { id: P + "unbound.undo", text: qsTr("Undo"),
              args: _rowArg(qsTr("The accepted unbound command's shown name."), function () { return _conflictsView.unboundNames() }),
              run: function (a) {
                  if (!_conflictsView.undoUnboundRow(a.row))
                      return { error: qsTr("No accepted unbound command with that name."), code: "bad_args" }
              } },
            { id: P + "unbound.goTo", text: qsTr("Go to"),
              args: _rowArg(qsTr("The accepted unbound command's shown name."), function () { return _conflictsView.unboundNames() }),
              run: function (a) {
                  var id = _unboundId(a.row)
                  if (!id) return { error: qsTr("No accepted unbound command with that name."), code: "bad_args" }
                  goToCommand(id)
              } },
            { id: P + "folder.browse", text: qsTr("Browse\u2026"),
              args: [{ name: "path", type: "string", required: false,
                       about: qsTr("A folder to put in the box without opening the chooser.") }],
              run: function (a) { _browseFolder(false, a.path) } },
            { id: P + "gameFolder.browse", text: qsTr("Browse\u2026"),
              args: [{ name: "path", type: "string", required: false,
                       about: qsTr("A folder to put in the box without opening the chooser.") }],
              run: function (a) { _browseFolder(true, a.path) } }
        ]
    }

    function _folderOpenPath(game) {
        return game ? _folderPath(_gameField, _settings.detectedGame)
                    : _folderPath(_folderField, _settings.bindingsFolder || _settings.standardFolder)
    }

    // S54: Browse... opens the folder chooser at the folder in the box; the chosen folder fills the
    // box (Use This Folder applies it). A `path` fills the box without the chooser.
    function _browseFolder(game, path) {
        var field = game ? _gameField : _folderField
        if (path !== undefined && String(path).length) {
            field.text = String(path)
            field.edited = true
            return
        }
        var start = String(field.text || (game ? _settings.gameFolder || _settings.detectedGame
                                               : _settings.bindingsFolder || _settings.standardFolder) || "")
        var pick = game ? _gamePick : _folderPick
        pick.startIn = start.length ? "file:///" + start.replace(/\\/g, "/") : ""
        pick.open()
    }

    function _conflictCmdNames() {
        var out = []
        for (var i = 0; i < _conflicts.length; i++) {
            if (_conflicts[i].a) out.push(_conflicts[i].a.name)
            if (_conflicts[i].b) out.push(_conflicts[i].b.name)
        }
        return out
    }

    // A conflicting command's id from its shown name (or its id).
    function _conflictId(row) {
        var key = String(row).toLowerCase()
        for (var i = 0; i < _conflicts.length; i++)
            for (var side = 0; side < 2; side++) {
                var c = side === 0 ? _conflicts[i].a : _conflicts[i].b
                if (c && (c.command === row || String(c.name).toLowerCase() === key)) return c.command
            }
        return ""
    }

    function _revertFolderFields() {
        _folderField.edited = false
        _gameField.edited = false
        _folderField.text = _settings.bindingsFolder || ""
        _gameField.text = _settings.gameFolder || ""
    }
    TextMetrics { id: _kbMetrics; font: _kbBox.font }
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
        text += " " + cell(cmd, "keyboard") + " " + cell(cmd, "controller")
        return text.toLowerCase().indexOf(q) >= 0
    }

    // Nothing bound in Elite (an imported command: nothing in their file).
    function _isUnbound(c) {
        if (c.acceptedUnbound) return false
        if (typeof c.theirs === "boolean") return !c.theirs
        var k = c.keyboard ? (c.keyboard.items || []).length : 0
        var t = c.controller ? (c.controller.items || []).length : 0
        if (c.keyboard || c.controller) return k + t === 0
        return !(c.bound || []).length
    }

    property string _rebuiltArea: ""   // the area the list was last built for

    // Never rebuild inside a list delegate's own handler: clearing the model deletes the clicked
    // heading or row while its onClicked still runs (Qt aborts). Every caller goes through this
    // one deferred, coalesced call.
    function rebuild() { Qt.callLater(_doRebuild) }

    function _doRebuild() {
        // A fold, Find or reload in the same area keeps the list where it was (M17); another
        // area starts at the top.
        var keepY = _rebuiltArea === area ? _list.contentY : -1
        _rebuiltArea = area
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
            var unbound = 0
            for (var ci = 0; ci < g.commands.length; ci++) {
                var c = g.commands[ci]
                if (linked[c.id]) mapped += 1
                if (changed[c.id]) toDo += 1
                var none = _isUnbound(c)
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
        if (_pendingGoto) {
            _finishGoto()
        } else if (keepY >= 0) {
            _list.forceLayout()
            var maxY = _list.originY + Math.max(0, _list.contentHeight - _list.height)
            _list.contentY = Math.max(_list.originY, Math.min(keepY, maxY))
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
        var sel = _parseOr(json, null)
        if (!sel) return
        _sel = sel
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

    // The context menus' choices run the same actions as the buttons (menu key -> action id).
    function _cmdAction(action, cmd, group) {
        var ids = { "bind": "command.map", "find": "command.findUses", "goto": "command.goTo",
                    "accept-unbound": "unbound.accept",
                    "remove": "command.removeBinding", "copy-name": "command.copyName",
                    "copy-key": "command.copyKey", "rebind": "command.rebind", "undo": "undo" }
        if (action === "undo") act("undo")
        else if (ids[action] && cmd) act(ids[action], { row: cmd.name })
    }

    function _groupAction(action, group) {
        var ids = { "open-all": "groups.openAll", "close-all": "groups.closeAll",
                    "close-others": "group.closeOthers", "accept-unbound": "unbound.acceptGroup" }
        if (action === "close-others" || action === "accept-unbound") act(ids[action], { row: group })
        else act(ids[action])
    }

    function _doCmdAction(action, cmd, group) {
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

    function _doGroupAction(action, group) {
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

    // ---- Look ------------------------------------------------------------------------------
    ScrollView {  // ListWheel-exempt: the page itself, its wheel scroll is the window's own
        id: _scroll
        Component.onCompleted: contentItem.objectName = "elitePage"  // the page's own flickable, for the tests' scroll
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
                    Item { Layout.fillWidth: true }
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
                MissingDevices {
                    id: _missingBox
                    objectName: "eliteMissingDevices"
                    Layout.fillWidth: true
                    missing: _root._missing.missingNow || []
                    log: _root._missing.log || []
                    check: _root._missing
                    onShowInHardware: function (row) { _root._showDeviceInHardware(row) }
                    onDismissReport: _root.dismissReport()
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
                        // Takes the space the buttons leave, up to its text, so the row never
                        // pushes the page wider than the window.
                        Layout.fillWidth: true
                        Layout.minimumWidth: Style.dp(120)
                        Layout.preferredWidth: Style.dp(120)
                        Layout.maximumWidth: Math.max(Style.dp(300), _root._kbTextWidth + Style.dp(56))
                        ToolTip.visible: hovered && _root._kbTextWidth + Style.dp(56) > width
                        ToolTip.text: currentText
                        popup.width: Math.max(width, _root._kbTextWidth + Style.dp(56))
                        // The list stays open behind the right-click menu.
                        popup.closePolicy: _root._kbMenuIndex >= 0 ? Popup.NoAutoClose
                            : (Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent)
                        // The menu takes the keyboard focus and a ComboBox hides its list when
                        // it loses focus: while a menu is up for a row, the list is put back
                        // (without taking the focus from the menu).
                        popup.onClosed: {
                            if (_root._kbMenuIndex >= 0 && _kbMenu.entry) {
                                _kbBox.popup.focus = false
                                Qt.callLater(function () {
                                    if (_root._kbMenuIndex >= 0) _kbBox.popup.open()
                                })
                            } else {
                                _kbBox.popup.focus = true
                            }
                        }
                        textRole: "text"
                        model: (_root._kb.items || []).map(function (it) {
                            var n = _root._kbNote(it)
                            return { text: _root._kbTitle(it) + (n ? " " + n : ""),
                                     title: _root._kbTitle(it), note: n }
                        })
                        delegate: ItemDelegate {
                            required property var modelData
                            required property int index
                            width: ListView.view ? ListView.view.width : implicitWidth
                            text: modelData.text
                            noAction: "Only picks a row of the Keybinds drop-down; the drop-down's chosen row is its value."
                            highlighted: _kbBox.highlightedIndex === index || _root._kbMenuIndex === index
                            property bool menuRow: _root._kbMenuIndex === index
                            // Readable mark that the open right-click menu acts on this row.
                            MouseArea {
                                objectName: "eliteKeybindsMenuRow_" + index
                                visible: parent.menuRow
                                enabled: false
                                width: 2; height: 2
                                property string noAction: "Marks the row the right-click menu acts on."
                            }
                            // Right-click: the menu of this entry (S51).
                            MouseArea {
                                objectName: "eliteKeybindsRow_" + index
                                anchors.fill: parent
                                acceptedButtons: Qt.RightButton
                                property string noAction: "Opens the entry's right-click menu, whose rows are the actions."
                                onClicked: function (mouse) {
                                    _root.openKbMenu(_root._kb.items[index], parent, mouse.x, mouse.y, index)
                                }
                            }
                            contentItem: RowLayout {
                                spacing: Style.dp(8)
                                Label {
                                    text: modelData.title
                                    color: Style.fgStrong
                                    elide: Text.ElideRight
                                }
                                Label {
                                    visible: modelData.note.length > 0
                                    text: modelData.note
                                    color: Style.fgMuted
                                    font.pixelSize: Style.dp(12)
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Item { Layout.fillWidth: modelData.note.length === 0 }
                            }
                        }
                        onActivated: function (i) {
                            _root._kbId = _root._kb.items[i].id
                            _root._switchKeybinds()
                        }
                    }
                    Button {
                        objectName: "eliteImportKeybinds"
                        actionId: "plugin.eliteDangerous.import.keybinds"
                        text: qsTr("Import Keybinds…")
                        onClicked: _root.act("import.keybinds")
                    }
                    Button {
                        objectName: "eliteKeybindsPropertiesButton"
                        actionId: "plugin.eliteDangerous.keybinds.properties"
                        text: qsTr("Properties…")
                        enabled: !!_root._kbItem()
                        onClicked: _root.act("keybinds.properties")
                    }
                    Button {
                        objectName: "eliteMakeActive"
                        actionId: "plugin.eliteDangerous.make.active"
                        text: qsTr("Make Active")
                        enabled: !!_root._kbItem() && !_root._kbItem().active && !_root._filesBusy
                        onClicked: _root.act("make.active")
                    }
                    Button {
                        objectName: "eliteUndoFiles"
                        actionId: "plugin.eliteDangerous.undo.files"
                        text: qsTr("Undo in Elite")
                        enabled: _root._filesUndo && !_root._filesBusy
                        onClicked: _root.act("undo.files")
                    }
                    // Only when the keybinds on show are not the ones Elite uses.
                    Label {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        color: Style.fgMuted
                        visible: text.length > 0
                        text: {
                            if (!_root._kb.active || _root._kb.active === _root._kbId)
                                return ""
                            var items = _root._kb.items || []
                            for (var i = 0; i < items.length; i++)
                                if (items[i].id === _root._kb.active)
                                    return qsTr("Active in Elite: %1").arg(items[i].name)
                            return ""
                        }
                    }
                }
                // One Hardware section for every keybinds (imported: their hardware to yours,
                // kept for Make Active; your own: Reset to Default and Apply).
                HardwareSection {
                    id: _hardwareBox
                    Layout.fillWidth: true
                    own: !_root._imported()
                    devices: _root._hardware.devices || []
                    myDevices: _root._myDevices
                    feeds: _root._feeds
                    picks: _root._hwPicks
                    onSwapChosen: function (key, swap) {
                        if (_root._imported())
                            _root.ask("set_hardware", { keybinds: _root._kbId, key: key, swap: swap },
                                      "set_hardware")
                        else
                            _root.pickHardware(key, swap)
                    }
                    onResetToDefault: _root.act("hardware.reset")
                    onApply: _root.act("hardware.apply")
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
                        onCurrentIndexChanged: {
                            if (_root._tabApplied && currentIndex >= 0 && currentIndex < 4)
                                _root.askQuiet("save_settings", { lastTab: _root.areas[currentIndex].id },
                                               "saved")
                        }
                        Repeater {
                            model: _root._tabModel
                            delegate: TabButton {
                                required property var modelData
                                objectName: modelData.id === "compare" ? "eliteCompareTab"
                                    : modelData.id === "conflicts" ? "eliteConflictsTab"
                                    : modelData.id === "accepted" ? "eliteAcceptedTab"
                                    : "eliteTab_" + modelData.id
                                actionId: "plugin.eliteDangerous.tab.select"
                                onClicked: _root.act("tab.select", { row: modelData.name })
                                text: modelData.id === "compare" ? qsTr("Compare")
                                    : modelData.id === "conflicts"
                                        ? qsTr("Conflicts") + (_root._conflictCount ? "  " + _root._conflictCount : "")
                                    : modelData.id === "accepted"
                                        ? qsTr("Accepted") + (_root._acceptedCount ? "  " + _root._acceptedCount : "")
                                    : modelData.name + _root._tabCount(modelData.id)
                            }
                        }
                    }
                    RowLayout {
                        visible: _root._compareTab
                        Layout.fillWidth: true
                        spacing: Style.dp(10)
                        Label { text: qsTr("Compare with"); color: Style.fgMuted }
                        ComboBox {
                            id: _withBox
                            objectName: "eliteCompareWith"
                            Layout.fillWidth: true
                            model: (_root._kb.items || []).filter(function (it) { return it.id !== _root._kbId })
                            textRole: "name"
                            displayText: currentIndex < 0 ? qsTr("Pick keybinds") : currentText
                            Binding on currentIndex {
                                value: _root._compareIndex()
                                restoreMode: Binding.RestoreNone
                            }
                            onActivated: function (i) {
                                _root._compareWith = model[i].id
                                _root._loadCompare()
                            }
                        }
                        CheckBox {
                            objectName: "eliteOnlyDifferences"
                            actionId: "plugin.eliteDangerous.compare.onlyDifferences"
                            text: qsTr("Only Differences")
                            checked: _root._compareOnlyDiff
                            onToggled: _root.act("compare.onlyDifferences", { value: checked })
                        }
                    }
                    CompareView {
                        visible: _root._compareTab
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(520)
                        result: _root._compare
                        emptyText: (_root._kb.items || []).length < 2
                            ? qsTr("Import keybinds to compare them with yours.")
                            : !_root._compareWith.length
                                ? qsTr("Pick keybinds to compare with yours.")
                                : qsTr("There's no difference between them.")
                        leftTitle: _root._kbItem() ? _root._kbItem().name : ""
                        rightTitle: _withBox.currentIndex >= 0 && _withBox.model[_withBox.currentIndex]
                            ? _withBox.model[_withBox.currentIndex].name : ""
                    }
                    ConflictsView {
                        objectName: "eliteConflicts"
                        visible: _root._conflictsTab || _root._acceptedTab
                        mode: _root._acceptedTab ? "accepted" : "open"
                        accepted: _root._accepted
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(520)
                        pairs: _root._conflicts
                        id: _conflictsView
                        onGoTo: function (commandId) { _root.act("conflict.goTo", { row: commandId }) }
                        onChange: function (commandId) { _root.act("conflict.change", { row: commandId }) }
                        onKeep: function (key) {
                            if (_root._accepted.indexOf(key) < 0) _root._setAccepted(_root._accepted.concat([key]))
                        }
                        onUndo: function (key) {
                            _root._setAccepted(_root._accepted.filter(function (k) { return k !== key }))
                        }
                        unbound: _root._acceptedUnbound
                        onUndoUnbound: function (commandId) { _root.undoUnbound(commandId) }
                    }
                    RowLayout {
                        visible: _root._commandsTab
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
                        CheckBox {
                            objectName: "eliteNotBound"
                            text: qsTr("Not bound") + (_root._unboundCounts[_root.area] !== undefined
                                ? "  " + _root._unboundCounts[_root.area] : "")
                            actionId: "plugin.eliteDangerous.filter.notBound"
                            checked: _root._notBound
                            onToggled: _root.act("filter.notBound", { value: checked })
                        }
                        Button {
                            objectName: "eliteOpenAll"
                            actionId: "plugin.eliteDangerous.groups.openAll"
                            text: qsTr("Open All")
                            onClicked: _root.act("groups.openAll")
                        }
                        Button {
                            objectName: "eliteCloseAll"
                            actionId: "plugin.eliteDangerous.groups.closeAll"
                            text: qsTr("Close All")
                            onClicked: _root.act("groups.closeAll")
                        }
                    }
                    Rectangle {
                        id: _listFrame
                        visible: _root._commandsTab
                        Layout.fillWidth: true
                        Layout.preferredHeight: _root._listHeight
                        color: Style.bgWell
                        border.color: Style.line
                        radius: Style.dp(4)
                        clip: true

                        // The column headings: the line between two of them is dragged to
                        // change a column, double-clicked to set it back (S45).
                        Rectangle {
                            id: _colHead
                            objectName: "eliteColumnHeader"
                            x: 1
                            y: 1
                            width: parent.width - 2
                            height: Style.dp(30)
                            color: Style.bgCard
                            z: 2
                            Rectangle {
                                anchors.bottom: parent.bottom
                                width: parent.width
                                height: 1
                                color: Style.line
                            }
                            Label {
                                x: _root._colX0; width: _root._colName
                                anchors.verticalCenter: parent.verticalCenter
                                elide: Text.ElideRight; color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                                text: qsTr("Command")
                            }
                            Label {
                                x: _root._xKb; width: _root._colKb
                                anchors.verticalCenter: parent.verticalCenter
                                elide: Text.ElideRight; color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                                text: qsTr("Keyboard")
                            }
                            Label {
                                x: _root._xCtl; width: _root._colCtl
                                anchors.verticalCenter: parent.verticalCenter
                                elide: Text.ElideRight; color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                                text: qsTr("Controller")
                            }
                            Repeater {
                                model: 3
                                delegate: MouseArea {
                                    id: _edge
                                    required property int index
                                    objectName: "eliteColumnEdge"
                                    property string noAction: "Dragged with the mouse; the width is kept"
                                    property real _startX: 0
                                    property real _startW: 0
                                    readonly property real _w: index === 0 ? _root._colName
                                        : index === 1 ? _root._colKb : _root._colCtl
                                    x: (index === 0 ? _root._xKb : index === 1 ? _root._xCtl : _root._xTail)
                                        - _root._colGap / 2 - width / 2
                                    width: Style.dp(10)
                                    height: parent.height
                                    cursorShape: Qt.SplitHCursor
                                    preventStealing: true
                                    onPressed: function (m) {
                                        _startX = mapToGlobal(m.x, m.y).x
                                        _startW = _w
                                    }
                                    onPositionChanged: function (m) {
                                        if (pressed)
                                            _root.setColumn(index, _startW + mapToGlobal(m.x, m.y).x - _startX, false)
                                    }
                                    onReleased: _root.setColumn(index, _root._colOver[index], true)
                                    onDoubleClicked: _root.setColumn(index, 0, true)
                                    Rectangle {
                                        anchors.centerIn: parent
                                        width: 1
                                        height: parent.height - Style.dp(10)
                                        color: _edge.containsMouse || _edge.pressed ? Style.accent : Style.line
                                    }
                                    hoverEnabled: true
                                }
                            }
                        }

                        ListView {
                            id: _list
                            objectName: "eliteCommandList"
                            anchors.fill: parent
                            anchors.margins: 1
                            anchors.topMargin: _colHead.height + 1
                            model: _rows
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            ListWheel { target: _list }  // S44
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
                                Keys.onSpacePressed: Qt.callLater(_root.toggleGroup, section)
                                Keys.onReturnPressed: Qt.callLater(_root.toggleGroup, section)
                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: 1
                                    color: Style.line
                                }
                                Item {
                                    anchors.fill: parent
                                    Label {
                                        x: Style.dp(12)
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: _head.info.open ? "▾" : "▸"
                                        color: Style.fgMuted
                                    }
                                    Label {
                                        x: _root._colX0
                                        width: _root._colName + _root._colKb + _root._colCtl + 2 * _root._colGap
                                        anchors.verticalCenter: parent.verticalCenter
                                        elide: Text.ElideRight
                                        font.bold: true
                                        color: Style.fgStrong
                                        text: _head.section
                                    }
                                    Label {
                                        x: _root._xTail
                                        width: _root._colTail
                                        anchors.verticalCenter: parent.verticalCenter
                                        elide: Text.ElideRight
                                        color: _head.info.toDo ? Style.warn : Style.fgMuted
                                        font.pixelSize: Style.dp(12)
                                        text: _head.info.summary || ""
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    objectName: "eliteGroupHeader"
                                    property string actionId: "plugin.eliteDangerous.group.toggle"
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: function (mouse) {
                                        if (mouse.button === Qt.RightButton) {
                                            _root._menuGroup = _head.section
                                            _groupMenu.command = null
                                            _groupMenu.heading = true
                                            _groupMenu.canAcceptGroup = !!(_root._groupInfo[_head.section]
                                                                           && _root._groupInfo[_head.section].unbound > 0)
                                            _groupMenu.openAt(_head, mouse.x, mouse.y)
                                        } else {
                                            Qt.callLater(function (g) { _root.act("group.toggle", { row: g }) }, _head.section)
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
                                readonly property var cmd: kind === "cmd" ? _root._parseOr(json, null) : null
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
                                Item {
                                    anchors.fill: parent
                                    Label {
                                        x: _root._colX0
                                        width: _root._colName
                                        anchors.verticalCenter: parent.verticalCenter
                                        elide: Text.ElideRight
                                        font.bold: true
                                        color: Style.fgStrong
                                        text: _rowItem.cmd ? _rowItem.cmd.name : ""
                                    }
                                    Label {
                                        x: _root._xKb
                                        width: _root._colKb
                                        anchors.verticalCenter: parent.verticalCenter
                                        elide: Text.ElideRight
                                        color: Style.fgMuted
                                        text: _rowItem.cmd ? _root.cell(_rowItem.cmd, "keyboard") : ""
                                        ToolTip.visible: _kbHover.hovered && truncated
                                        ToolTip.text: text
                                        HoverHandler { id: _kbHover }
                                    }
                                    Label {
                                        x: _root._xCtl
                                        width: _root._colCtl
                                        anchors.verticalCenter: parent.verticalCenter
                                        elide: Text.ElideRight
                                        color: Style.fgMuted
                                        text: _rowItem.cmd ? _root.cell(_rowItem.cmd, "controller") : ""
                                        ToolTip.visible: _ctlHover.hovered && truncated
                                        ToolTip.text: text
                                        HoverHandler { id: _ctlHover }
                                    }
                                    RowLayout {
                                        // Placed by column, so it can never squeeze the name.
                                        x: _root._xTail
                                        width: _root._colTail
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: Style.dp(6)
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
                                            noAction: "Only shows its help text; nothing to run"
                                            visible: !!_rowItem.cmd && _rowItem.cmd.offer === "none"
                                                && !!_rowItem.cmd.reason
                                            text: _rowItem.cmd ? (_rowItem.cmd.reason || "") : ""
                                        }
                                        Item { Layout.fillWidth: true }
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    objectName: "eliteCommandRow"
                                    property string actionId: "plugin.eliteDangerous.command.select"
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: function (mouse) {
                                        _root.act("command.select", { row: _rowItem.cmd ? _rowItem.cmd.name : "" })
                                        if (mouse.button === Qt.RightButton) {
                                            _root._menuCmd = _rowItem.cmd
                                            _root._menuGroup = _rowItem.group
                                            _cmdMenu.command = _rowItem.cmd
                                            _cmdMenu.mapped = _rowItem.mapped
                                            _cmdMenu.heading = false
                                            _cmdMenu.canUndo = _root._lastUndo !== "" || plugin.canUndo
                                            _cmdMenu.canAcceptUnbound = _root._isUnbound(_rowItem.cmd)
                                            _cmdMenu.openAt(_rowItem, mouse.x, mouse.y)
                                        }
                                    }
                                }
                            }
                        }

                        // A sibling of the list, not its child: inside the ListView it would sit
                        // in the content item and be clipped at the list's top edge.
                        EmptyState {
                            anchors.centerIn: parent
                            width: parent.width - Style.dp(40)
                            visible: _rows.count === 0 && !_root._working
                            text: _find.text.length
                                ? qsTr("No command matches.")
                                : _root._notBound && !_root._bindingsMissing
                                ? qsTr("Every command here has something bound.")
                                : _root._bindingsMissing ? qsTr("Bindings Not Found")
                                : qsTr("No commands found for this area. Check Elite's Bindings folder below.")
                        }
                    }
                    // S46: drag this bar to make the list taller or shorter; double-click sets it back.
                    MouseArea {
                        id: _sizeBar
                        visible: _root._commandsTab
                        objectName: "eliteListResize"
                        property string noAction: "Dragged with the mouse; the height is kept"
                        property real _startY: 0
                        property real _startH: 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(14)
                        hoverEnabled: true
                        cursorShape: Qt.SplitVCursor
                        preventStealing: true  // else the page's own flick takes the drag
                        onPressed: function (m) {
                            _startY = mapToGlobal(m.x, m.y).y
                            _startH = _listFrame.height
                        }
                        onPositionChanged: function (m) {
                            if (pressed) _root.setListHeight(_startH + mapToGlobal(m.x, m.y).y - _startY, false)
                        }
                        onReleased: _root.setListHeight(_root._listOver, true)
                        onDoubleClicked: _root.setListHeight(0, true)
                        Rectangle {
                            anchors.centerIn: parent
                            width: Style.dp(60)
                            height: Style.dp(4)
                            radius: height / 2
                            color: _sizeBar.containsMouse || _sizeBar.pressed ? Style.accent : Style.line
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
                                actionId: "plugin.eliteDangerous.press.control"
                                text: qsTr("Press to Bind Control")
                                enabled: !plugin.profileRunning
                                onClicked: _root.act("press.control")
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
                                noAction: "Only shows its help text; nothing to run"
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
                            actionPrefix: "inUse.map"
                            onUseAnyway: _root.act("inUse.map.useAnyway")
                            onChangeMine: _root.act("inUse.map.changeMine")
                            onChangeOther: _root.act("inUse.map.changeOther")
                        }
                        ColumnLayout {
                            visible: !!_root._preview && !!_root._preview.now
                            spacing: 0
                            RadioButton {
                                objectName: "eliteAddBeside"
                                actionId: "plugin.eliteDangerous.preview.addBeside"
                                text: qsTr("Add beside what it does now")
                                checked: !_root._replace
                                onClicked: _root.act("preview.addBeside")
                            }
                            RadioButton {
                                objectName: "eliteReplace"
                                actionId: "plugin.eliteDangerous.preview.replace"
                                text: qsTr("Replace what it does now")
                                checked: _root._replace
                                onClicked: _root.act("preview.replace")
                            }
                        }

                        LibraryButtons {
                            Layout.fillWidth: true
                            items: [
                                { id: "map", text: qsTr("Map to Control"), kind: "main", actionId: "plugin.eliteDangerous.map",
                                  enabled: !!_root._request && !!_root._preview
                                      && !_root._preview.refused && !plugin.profileRunning
                                      && (!_root._inUse || _root._inUseOk),
                                  tip: plugin.profileRunning
                                      ? qsTr("The profile is running. Stop it first.")
                                      : !_root._control ? qsTr("Bind a control first.")
                                      : (_root._preview && _root._preview.refused) || "" },
                                { id: "undo", text: qsTr("Undo"), kind: "plain", actionId: "plugin.eliteDangerous.undo",
                                  enabled: plugin.canUndo && !plugin.profileRunning,
                                  tip: qsTr("Nothing to undo yet.") }
                            ]
                            onChosen: id => _root.act(id)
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
                            actionPrefix: "inUse.rebind"
                            onUseAnyway: _root.act("inUse.rebind.useAnyway")
                            onChangeMine: _root.act("inUse.rebind.changeMine")
                            onChangeOther: _root.act("inUse.rebind.changeOther")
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
                                actionId: "plugin.eliteDangerous.order.check"
                                text: qsTr("Check")
                                enabled: !plugin.profileRunning
                                onClicked: _root.act("order.check", { row: qsTr("Elite's vJoy %1").arg(modelData.eliteIndex + 1) })
                            }
                            HelpMark {
                                noAction: "Only shows its help text; nothing to run"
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
                                    actionId: "plugin.eliteDangerous.order.useVjoy"
                                    text: qsTr("Use vJoy device %1").arg(modelData)
                                    onClicked: _root.act("order.useVjoy", { vjoy: modelData })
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
                    StatePill {
                        objectName: "eliteFolderChip"
                        visible: _root._readKnown
                        text: _root._readOk ? qsTr("Folder found") : qsTr("Folder not found")
                        tone: _root._readOk ? "ok" : "warn"
                    }
                    TextField {
                        id: _folderField
                        objectName: "eliteFolderField"
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(36)
                        placeholderText: _root._settings.standardFolder
                        property bool edited: false     // typed in since the last saved value
                        onTextEdited: edited = true
                    }
                    Button {
                        objectName: "eliteBrowseBindingsFolder"
                        actionId: "plugin.eliteDangerous.folder.browse"
                        text: qsTr("Browse\u2026")
                        onClicked: _root.act("folder.browse")
                    }
                    Button {
                        objectName: "eliteUseBindingsFolder"
                        actionId: "plugin.eliteDangerous.folder.use"
                        text: qsTr("Use This Folder")
                        enabled: _folderField.text.length > 0
                            && _folderField.text !== _root._settings.bindingsFolder
                        onClicked: _root.act("folder.use", { path: _folderField.text })
                    }
                    Button {
                        objectName: "eliteReadAgain"
                        actionId: "plugin.eliteDangerous.folder.readAgain"
                        text: qsTr("Read Again")
                        onClicked: _root.act("folder.readAgain")
                    }
                    Button {
                        objectName: "eliteOpenBindingsFolder"
                        actionId: "plugin.eliteDangerous.folder.open"
                        text: qsTr("Open Folder")
                        readonly property string path: _root._folderPath(_folderField,
                            _root._settings.bindingsFolder || _root._settings.standardFolder)
                        enabled: path.length > 0 && plugin.pathExists(path)
                        onClicked: _root.act("folder.open")
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    CheckBox {
                        objectName: "eliteWatch"
                        actionId: "plugin.eliteDangerous.watch"
                        text: qsTr("Watch Elite's keybinds in the background")
                        checked: _root._settings.watch !== false
                        onToggled: _root.act("watch", { value: checked })
                    }
                    HelpMark {
                        noAction: "Only shows its help text; nothing to run"
                        text: qsTr("When Elite saves its keybinds, Gremlin reads them again, even with this window closed. If a file changes outside Gremlin, a snapshot of the old one is kept first.")
                    }
                    Item { Layout.fillWidth: true }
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
                        property bool edited: false     // typed in since the last saved value
                        onTextEdited: edited = true
                    }
                    Button {
                        objectName: "eliteBrowseGameFolder"
                        actionId: "plugin.eliteDangerous.gameFolder.browse"
                        text: qsTr("Browse\u2026")
                        onClicked: _root.act("gameFolder.browse")
                    }
                    Button {
                        objectName: "eliteUseGameFolder"
                        actionId: "plugin.eliteDangerous.game.use"
                        text: qsTr("Use This Game Folder")
                        enabled: _gameField.text.length > 0
                            && _gameField.text !== _root._settings.gameFolder
                        onClicked: _root.act("game.use", { path: _gameField.text })
                    }
                    Button {
                        objectName: "eliteOpenGameFolder"
                        actionId: "plugin.eliteDangerous.game.open"
                        text: qsTr("Open Folder")
                        readonly property string path: _root._folderPath(_gameField,
                            _root._settings.detectedGame)
                        enabled: path.length > 0 && plugin.pathExists(path)
                        onClicked: _root.act("game.open")
                    }
                }
                Label {
                    objectName: "eliteGameFound"
                    visible: !_gameField.text.length && !!_root._settings.detectedGame
                    color: Style.fgMuted
                    text: qsTr("Found automatically in %1.").arg(_root._settings.detectedFrom || "")
                }
            }

            // Snapshots of Elite's keybinds files from before they changed outside Gremlin
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Style.dp(12)
                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Snapshots")
                    help: qsTr("Copies of Elite's keybinds files from before they changed outside Gremlin. Restore puts one back, with a backup of what is there now.")
                }
                SnapshotList {
                    objectName: "eliteSnapshots"
                    Layout.fillWidth: true
                    items: _root._snapshots
                    enabled: !_root._filesBusy
                    onRestore: function (name) { _root.act("snapshot.restore", { row: name }) }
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
                            objectName: "eliteUpdate_" + modelData.name
                            actionId: "plugin.eliteDangerous.update"
                            text: qsTr("Update")
                            enabled: !plugin.profileRunning
                            onClicked: _root.act("update", { row: modelData.name })
                        }
                    }
                }
                Button {
                    objectName: "eliteUpdateAll"
                    actionId: "plugin.eliteDangerous.update.all"
                    visible: _root._changed.length > 1
                    text: qsTr("Update All")
                    enabled: !plugin.profileRunning
                    onClicked: _root.act("update.all")
                }
            }
        }
    }

    function areaName() {
        return areas[Math.max(0, Math.min(_tabs.currentIndex, 3))].name
    }

    // S54: Browse... for the Bindings folder and the Game folder (actions folder.browse and
    // gameFolder.browse); the chosen folder fills its box.
    FilePicker {
        id: _folderPick
        objectName: "eliteFolderPicker"
        mode: "folder"
        title: qsTr("Elite's Bindings Folder")
        onPicked: function (url) { _root._browseFolder(false, _folderPick.localPath(url)) }
    }
    FilePicker {
        id: _gamePick
        objectName: "eliteGameFolderPicker"
        mode: "folder"
        title: qsTr("Elite's Game Folder")
        onPicked: function (url) { _root._browseFolder(true, _gamePick.localPath(url)) }
    }

    FilePicker {
        id: _importPick
        mode: "open"
        title: qsTr("Import Keybinds")
        nameFilters: [qsTr("Elite keybinds (*.binds)")]
        onPicked: function (url) { _root.importKeybinds(_importPick.localPath(url)) }
    }

    // Export Keybinds: where to save the .binds copy (action keybinds.menu.export).
    FilePicker {
        id: _exportPick
        property var target: null
        kind: "export"
        mode: "save"
        title: qsTr("Export Keybinds")
        defaultSuffix: "binds"
        nameFilters: [qsTr("Elite keybinds (*.binds)")]
        onPicked: function (url) { if (target) _root.exportKeybinds(target, _exportPick.localPath(url)) }
    }

    KeybindsMenu {
        id: _kbMenu
        // Esc or a click outside: the list stays, with the keyboard back on it.
        onClosed: {
            _root._kbMenuIndex = -1
            _kbBox.popup.focus = true
            if (_kbBox.popup.visible) _kbBox.popup.forceActiveFocus()
        }
        onChosen: function (key) {
            _root._kbMenuIndex = -1
            _kbBox.popup.close()
            var it = _root._menuKb
            if (it) _root.act("keybinds.menu." + key, { row: _root._kbTitle(it) })
        }
    }

    // Hardware Apply: the check first, then Apply or Cancel.
    Popup {
        id: _movePopup
        objectName: "eliteMovePopup"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        padding: Style.dp(14)
        width: Math.min(Style.dp(520), _root.width - Style.dp(40))
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: Rectangle { color: Style.background; border.color: Style.line; border.width: 1 }
        onClosed: _root._movePlan = null

        ColumnLayout {
            anchors.fill: parent
            spacing: Style.dp(10)
            Label {
                Layout.fillWidth: true
                font.bold: true
                wrapMode: Text.Wrap
                text: _root._movePlan && _root._movePlan.label ? _root._movePlan.label : qsTr("Move binds")
            }
            Repeater {
                model: _root._planText(_root._movePlan)
                delegate: Label {
                    required property string modelData
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.fg
                    text: modelData
                }
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: Style.dp(10)
                Button {
                    objectName: "eliteMoveCancel"
                    actionId: "plugin.eliteDangerous.move.cancel"
                    text: qsTr("Cancel")
                    onClicked: _root.act("move.cancel")
                }
                Button {
                    objectName: "eliteMoveApply"
                    actionId: "plugin.eliteDangerous.move.apply"
                    text: qsTr("Apply")
                    highlighted: true
                    enabled: !!_root._movePlan && (_root._movePlan.files || []).length > 0
                        && !_root._filesBusy
                    onClicked: _root.act("move.apply")
                }
            }
        }
    }

    KeybindsProperties {
        id: _kbProps
        props: _root._props
        onRenameRequested: function (name) { _root.act("keybinds.rename", { name: name }) }
        onCloseRequested: _root.act("keybinds.properties.close")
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
        function rowText(b) {
            return (b.deviceName || b.device || "") + "  ·  " + (b.input || "")
                + (b.mode ? "  ·  " + b.mode : "")
        }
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
                        actionId: "plugin.eliteDangerous.findUses.goTo"
                        text: qsTr("Go to Binding")
                        onClicked: _root.act("findUses.goTo", { row: _findUses.rowText(modelData) })
                    }
                }
            }
            Button {
                Layout.alignment: Qt.AlignRight
                objectName: "eliteFindUsesClose"
                actionId: "plugin.eliteDangerous.findUses.close"
                text: qsTr("Close")
                onClicked: _root.act("findUses.close")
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
