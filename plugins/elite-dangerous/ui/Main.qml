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

    readonly property bool wide: width >= Style.dp(1000)

    property var _pending: ({})        // request id -> {kind, ctx}
    property var _early: ({})          // answers that came before their id was recorded
    property int _pendingCount: 0
    property string _error: ""
    property string _note: ""

    property var _settings: ({ bindingsFolder: "", standardFolder: "", bindingsFound: false })
    // A Bindings folder typed in (not the standard one): writing into it needs the user's permission (33b).
    readonly property bool _typedFolder: !!_settings.bindingsFolder
        && String(_settings.bindingsFolder).replace(/[\\\/]+$/, "").toLowerCase()
            !== String(_settings.standardFolder).replace(/[\\\/]+$/, "").toLowerCase()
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

    // 15 S47: what feeds each vJoy output in the open Gremlin profile (plugin.vjoyFeeds). A host
    // that doesn't offer it leaves _feeds null and the window behaves as before.
    property var _feeds: null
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
            _replies.handle(kind, ctx, json)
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
            _replies.handle(p.kind, p.ctx, replyJson)
        }
        function onControlPressed(json) {
            var c = _root._parseOr(json, null)
            if (c) _cmdCode.pressed(c)
        }
        function onPressRefused(text) {
            _root._pressFor = ""
            _pressPopup.done()
            _root._pressText = text
        }
        function onProfileChanged() { _reload.refreshLinks(); _reload.loadFeeds(); _reload.askMissing() }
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
                _reload.loadDevices()
                _reload.loadMyDevices()
                _reload.askMissing()
                _root.ask("hardware", _kbCode.kbArgs({}), "hardware")
            }
            _root._devicesText = now
            if (_root._feeds && _root._feeds.building) {   // the profile index was still building
                _reload.loadFeeds()
                if (!_root._feeds || !_root._feeds.building) {
                    _reload.askMissing()
                    _root.ask("hardware", _kbCode.kbArgs({}), "hardware")
                }
            }
        }
    }
    property string _devicesText: ""

    // Keybinds Properties (S50).
    property var _props: null
    // ---- The Keybinds drop-down's right-click menu (S51) -----------------------------------
    property bool _renameNext: false   // the next Properties box starts on its Name box
    property var _menuKb: null         // the entry the menu was opened for

    // The row of the open drop-down the right-click menu acts on (-1: no menu). It shows
    // highlighted and keeps the list open while the menu is up (S51).
    property int _kbMenuIndex: -1
    // Conflicts counts only the open pairs; Accepted the pairs kept with Keep Both (S34).
    readonly property int _conflictCount: _conflictsView.openCount
    readonly property int _acceptedCount: _conflictsView.acceptedCount
    property var _accepted: []          // keys of the kept pairs, kept in the plugin's settings
    property bool _acceptedLoaded: false
    property var _acceptedUnbound: []   // commands accepted as unbound (S53): {command, name, area, areaName, group}
    function _j(v) {
        if (typeof v !== "string") return v || ({})
        return _parseOr(v, ({}))
    }

    // JSON text read, or `fallback` when it isn't JSON (never throws into a binding).
    function _parseOr(text, fallback) {
        try { return JSON.parse(text) } catch (e) { return fallback }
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
        Commands.defineActions(_actions, _actionList.declare())
        _reload.reloadAll()
    }
    onClosing: Commands.closeWindow(_actions)
    Component.onDestruction: Commands.closeWindow(_actions)
    // Leaving the window without Apply: the folder fields show the saved values again.
    onVisibleChanged: if (!visible) _filesCode.revertFolderFields()

    // The window's code, by job (each file says what it holds).
    ReplyHandler { id: _replies }
    ReadAndReload { id: _reload }
    KeybindsLogic { id: _kbCode }
    HardwareLogic { id: _hwCode }
    ConflictsLogic { id: _conflictsCode }
    FilesLogic { id: _filesCode }
    CommandRows { id: _rowsCode }
    CommandActions { id: _cmdCode }

    WindowActions {
        id: _actionList
        win: _root
        importPick: _importPick
        kbProps: _kbProps
        exportPick: _exportPick
        tabs: _tabs
        findUses: _findUses
        missingBox: _banners.missingBox
        hardwareBox: _hardwareBox
        conflictsView: _conflictsView
        snapList: _snapList
        movePopup: _movePopup
    }

    TextMetrics { id: _kbMetrics; font: _kbBar.box.font }
    onAreaChanged: { _reload.clearSel(); _reload.loadArea(); if (_compareTab) _kbCode.loadCompare() }
    on_CompareTabChanged: if (_compareTab) _kbCode.loadCompare()

    // ---- The list --------------------------------------------------------------------------
    property string _rebuiltArea: ""   // the area the list was last built for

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
                    own: !_kbCode.imported()
                    devices: _root._hardware.devices || []
                    myDevices: _root._myDevices
                    feeds: _root._feeds
                    picks: _root._hwPicks
                    vjoyOrder: _root._order.devices || []
                    orderCheck: _root._check
                    orderWarnings: _root._order.devices ? _hwCode.vjoyWarnings() : []
                    checkEnabled: !plugin.profileRunning
                    onCheckRequested: function (index, eliteIndex) { _root.act("order.check", { row: qsTr("Elite's vJoy %1").arg(eliteIndex + 1) }) }
                    onUseVjoyChosen: function (vjoy) { _root.act("order.useVjoy", { vjoy: vjoy }) }
                    onSwapChosen: function (key, swap) {
                        if (_kbCode.imported())
                            _root.ask("set_hardware", { keybinds: _root._kbId, key: key, swap: swap },
                                      "set_hardware")
                        else
                            _hwCode.pickHardware(key, swap)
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
                        leftTitle: _kbCode.kbItem() ? _kbCode.kbItem().name : ""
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
                            if (_root._accepted.indexOf(key) < 0) _conflictsCode.setAccepted(_root._accepted.concat([key]))
                        }
                        onUndo: function (key) {
                            _conflictsCode.setAccepted(_root._accepted.filter(function (k) { return k !== key }))
                        }
                        unbound: _root._acceptedUnbound
                        onUndoUnbound: function (commandId) { _conflictsCode.undoUnbound(commandId) }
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

    // S54: Browse... for the Bindings folder and the Game folder (actions folder.browse and
    // gameFolder.browse); the chosen folder fills its box.
    FilePicker {
        id: _folderPick
        objectName: "eliteFolderPicker"
        mode: "folder"
        title: qsTr("Elite's Bindings Folder")
        onPicked: function (url) { _filesCode.browseFolder(false, _folderPick.localPath(url)) }
    }
    FilePicker {
        id: _gamePick
        objectName: "eliteGameFolderPicker"
        mode: "folder"
        title: qsTr("Elite's Game Folder")
        onPicked: function (url) { _filesCode.browseFolder(true, _gamePick.localPath(url)) }
    }

    FilePicker {
        id: _importPick
        mode: "open"
        title: qsTr("Import Keybinds")
        nameFilters: [qsTr("Elite keybinds (*.binds)")]
        onPicked: function (url) { _kbCode.importKeybinds(_importPick.localPath(url)) }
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
        onPicked: function (url) { if (target) _kbCode.exportKeybinds(target, _exportPick.localPath(url)) }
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
            if (it) _root.act("keybinds.menu." + key, { row: _kbCode.kbTitle(it) })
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
        onCancelled: if (_root._pressFor !== "") _cmdCode.cancelPress()
    }

    FindUsesPopup {
        id: _findUses
        win: _root
    }

    CommandMenu {
        id: _cmdMenu
        objectName: "eliteCommandMenu"
        onChosen: function (action) { _cmdCode.cmdAction(action, _root._menuCmd, _root._menuGroup) }
    }

    CommandMenu {
        id: _groupMenu
        objectName: "eliteGroupMenu"
        onChosen: function (action) { _cmdCode.groupAction(action, _root._menuGroup) }
    }
}
