// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Elite Dangerous plugin's window (15-plugins S11, S15-S20): Elite's commands by area in
// folding groups with Keyboard and Controller columns, the Keybinds bar (import, Make Active),
// Missing devices, Hardware (every keybinds; Reset to Default and Apply for your own; the vJoy order rows with Check), Conflicts,
// Compare, Map to Control, Rebind in Elite, Elite's Bindings folder (watched in the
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
                  && !_banners.missingBox.detailsOpen }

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
    readonly property real _colAvail: Math.max(0, _commandList.list.width - Style.dp(32) - Style.dp(12) - 3 * Style.dp(12))
    readonly property real _colMin: Style.dp(60)
    readonly property real _defKb: Math.round(_commandList.list.width * 0.22)
    readonly property real _defCtl: Math.round(_commandList.list.width * 0.28)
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
                if (_snapList.lastDeleteId === requestId) return   // the list's own delete reply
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
            if (!_folders.folderField.edited) _folders.folderField.text = r.bindingsFolder || ""
            if (!_folders.gameField.edited) _folders.gameField.text = r.gameFolder || ""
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
            if (ctx === "folder") _folders.folderField.edited = false
            if (ctx === "game") _folders.gameField.edited = false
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
            // The vJoy order lists the vJoy devices the keybinds use: ask again once they are read.
            ask("vjoy_order", {}, "order")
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
            if (items[i].id === _kbId) { _kbBar.box.currentIndex = i; return }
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
        _commandList.find.text = ""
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
                for (var ri = 0; ri < _commandList.rows.count; ri++)
                    if (_commandList.rows.get(ri).cmdId === g.id) { _commandList.list.positionViewAtIndex(ri, ListView.Center); break }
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
        _mapPanel.modeBox.currentIndex = i < 0 ? 0 : i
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
            { id: P + "snapshot.delete", text: qsTr("Delete"), destructive: true, undoable: false,
              args: _rowArg(qsTr("The snapshot's shown date, or its name."), function () { return _snapshots.map(function (s) { return s.when }) }),
              enabled: function () { return !_filesBusy },
              reason: function () { return qsTr("Elite's files are busy.") },
              run: function (a) {
                  for (var i = 0; i < _snapshots.length; i++)
                      if (_snapshots[i].name === a.row || _snapshots[i].when === a.row) {
                          _snapList.requestDelete(_snapshots[i].name); return } } },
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
            { id: P + "missing.details", text: qsTr("Details…"), run: function () { _banners.missingBox.showDetails() } },
            { id: P + "report.dismiss", text: qsTr("Dismiss"),
              enabled: function () { return !!_missing.logSignature && !_missing.logSeen },
              reason: function () { return qsTr("Elite has no new load report to dismiss.") },
              run: function () { _root.dismissReport() } },
            { id: P + "missing.close", text: qsTr("Close"), run: function () { _banners.missingBox.hideDetails() } },
            { id: P + "missing.showInHardware", text: qsTr("Show in Hardware"),
              args: _rowArg(qsTr("The not-found device's Elite name."), function () { return _banners.missingBox.notFoundRows() }),
              run: function (a) { _banners.missingBox.showInHardware(a.row) } },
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
        return game ? _folderPath(_folders.gameField, _settings.detectedGame)
                    : _folderPath(_folders.folderField, _settings.bindingsFolder || _settings.standardFolder)
    }

    // S54: Browse... opens the folder chooser at the folder in the box; the chosen folder fills the
    // box (Use This Folder applies it). A `path` fills the box without the chooser.
    function _browseFolder(game, path) {
        var field = game ? _folders.gameField : _folders.folderField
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
        _folders.folderField.edited = false
        _folders.gameField.edited = false
        _folders.folderField.text = _settings.bindingsFolder || ""
        _folders.gameField.text = _settings.gameFolder || ""
    }
    TextMetrics { id: _kbMetrics; font: _kbBar.box.font }
    onAreaChanged: { _clearSel(); loadArea(); if (_compareTab) _loadCompare() }
    on_CompareTabChanged: if (_compareTab) _loadCompare()

    // ---- The list --------------------------------------------------------------------------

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
        var keepY = _rebuiltArea === area ? _commandList.list.contentY : -1
        _rebuiltArea = area
        var groups = _lists[area] || []
        var q = _commandList.find.text.trim().toLowerCase()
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
            _finishGoto()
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
            var mode = _modes.all.length ? _modes.all[_mapPanel.modeBox.currentIndex] : _modes.current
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

                Banners {
                    id: _banners
                    win: _root
                    Layout.fillWidth: true
                }

                // Keybinds bar: which keybinds are on show, import, make active.
                KeybindsBar {
                    id: _kbBar
                    win: _root
                    kbMenu: _kbMenu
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
                    vjoyOrder: _root._order.devices || []
                    orderCheck: _root._check
                    orderWarnings: _root._order.devices ? _root._vjoyWarnings() : []
                    checkEnabled: !plugin.profileRunning
                    onCheckRequested: function (index, eliteIndex) { _root.act("order.check", { row: qsTr("Elite's vJoy %1").arg(eliteIndex + 1) }) }
                    onUseVjoyChosen: function (vjoy) { _root.act("order.useVjoy", { vjoy: vjoy }) }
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
                    TabRow {
                        id: _tabs
                        win: _root
                    }
                    CompareBar {
                        id: _compareBar
                        win: _root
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
                        rightTitle: _compareBar.withBox.currentIndex >= 0 && _compareBar.withBox.model[_compareBar.withBox.currentIndex]
                            ? _compareBar.withBox.model[_compareBar.withBox.currentIndex].name : ""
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
                    CommandList {
                        id: _commandList
                        win: _root
                        cmdMenu: _cmdMenu
                        groupMenu: _groupMenu
                    }
                }

                // Map a command
                MapPanel {
                    id: _mapPanel
                    win: _root
                }
            }

            // Elite's Bindings folder and the Game folder
            FolderRows {
                id: _folders
                win: _root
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
                    id: _snapList
                    objectName: "eliteSnapshots"
                    Layout.fillWidth: true
                    items: _root._snapshots
                    enabled: !_root._filesBusy
                    onRestore: function (name) { _root.act("snapshot.restore", { row: name }) }
                    onDeleted: _root.ask("snapshots", {}, "snapshots")
                }
            }

            // Changed in Elite
            ChangedInElite {
                win: _root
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
            _kbBar.box.popup.focus = true
            if (_kbBar.box.popup.visible) _kbBar.box.popup.forceActiveFocus()
        }
        onChosen: function (key) {
            _root._kbMenuIndex = -1
            _kbBar.box.popup.close()
            var it = _root._menuKb
            if (it) _root.act("keybinds.menu." + key, { row: _root._kbTitle(it) })
        }
    }

    // Hardware Apply: the check first, then Apply or Cancel.
    MovePopup {
        id: _movePopup
        win: _root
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

    FindUsesPopup {
        id: _findUses
        win: _root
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
