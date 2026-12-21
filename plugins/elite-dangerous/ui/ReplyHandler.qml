// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: what each answer from the plugin does (handle reads one reply and passes it on by its kind).
// Part of Main.qml (_replies); names it uses are the window's, found through the window's context.
// Used by: Main.

import QtQuick
import Gremlin.Style

QtObject {
    function handle(kind, ctx, replyJson) {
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
                _reload.afterMakeActive()
            if (kind === "menufile" && _menuKb && _menuKb.id === ctx.id) {
                _kbMenu.fileName = ""
                _kbMenu.openAt(ctx.item, ctx.x, ctx.y)
            }
            if (kind === "areas" || kind === "list") {
                // The read failed: nothing from an earlier read stays on show.
                _readOk = false
                _readKnown = true
                _bindingsMissing = true
                _reload.clearRead()
            }
            return
        }
        var r = reply.result || {}
        if (_okSettings(kind, ctx, r))
            return
        if (_okKeybinds(kind, ctx, r))
            return
        if (_okFiles(kind, ctx, r))
            return
        _okCommands(kind, ctx, r)
    }

    // The answers for settings, folders, Not bound and the lists. True when `kind` is one of them.
    function _okSettings(kind, ctx, r) {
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
            return true
        }
        if (kind === "saved") {
            // The two boxes show what the plugin saved. A settings read asked before this save
            // (Use This Folder asks one) answers first with the old value; this answer, last in
            // the plugin's queue, puts the box back to what was kept. A new object: assigning
            // the same one again tells no binding, so the boxes would not change.
            var s = Object.assign({}, _settings)
            if (r.watch !== undefined) s.watch = r.watch
            if (r.allowWriteBindingsFolder !== undefined)
                s.allowWriteBindingsFolder = r.allowWriteBindingsFolder
            _settings = s
            return true
        }
        if (kind === "tick") {
            if (r.changed) {
                _note = qsTr("Elite saved its keybinds. They were read again.")
                _reload.quietReload()
            }
            if (r.snapshot) ask("snapshots", {}, "snapshots")
            return true
        }
        if (kind === "set_settings") {
            // The new folder was taken: an error from the old one no longer applies, and the
            // field shows the saved value again.
            if (ctx === "folder") _folders.folderField.edited = false
            if (ctx === "game") _folders.gameField.edited = false
            _error = ""
            _reload.clearRead()
            ask("settings", {}, "settings")
            ask("areas", _kbCode.kbArgs({}), "areas")
            _reload.loadArea()
            // The window asked these before the folder was known: ask again now.
            _reload.askExtras()
            return true
        }
        if (kind === "acceptedUnbound") {
            _acceptedUnbound = r.acceptedUnbound || []
            return true
        }
        if (kind === "unboundchanged") {
            // Accepted or undone: the lists and the Not bound counts are read again.
            _acceptedUnbound = r.acceptedUnbound || []
            _lists = ({})
            ask("areas", _kbCode.kbArgs({}), "areas")
            _reload.loadArea()
            return true
        }
        if (kind === "unboundgroup") {
            var ids = r.commands || []
            if (ids.length) ask("accept_unbound", _kbCode.kbArgs({ commands: ids }), "unboundchanged")
            return true
        }
        if (kind === "areas") {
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
            return true
        }
        if (kind === "list") {
            var lists = _lists
            lists[ctx] = r.groups || []
            _lists = lists
            _bindingsMissing = false
            if (ctx === area)
                _rowsCode.rebuild()
            return true
        }
        return false
    }

    // The answers for the keybinds on show (Properties, the menu, import, export, delete). True when `kind` is one of them.
    function _okKeybinds(kind, ctx, r) {
        if (kind === "keybinds") {
            _reload.loadDevices()
            _kb = r
            var keep = false
            for (var ki = 0; ki < (r.items || []).length; ki++)
                if (r.items[ki].id === _kbId) keep = true
            if (!keep) {
                // The first answer names the active keybinds (already read); a deleted one
                // sends the window back to them.
                var first = !_kbId.length
                _kbId = r.active || ""
                if (!first && _kbId) _kbCode.switchKeybinds()
            }
            _kbCode.measureKb()
            _kbCode.syncPicker()
            return true
        }
        if (kind === "props") {
            _props = r
            _kbProps.focusName = _renameNext
            _renameNext = false
            _kbProps.open()
            return true
        }
        if (kind === "duplicated") {
            _note = qsTr("Made %1.").arg(r.name || "")
            ask("keybinds", {}, "keybinds")
            return true
        }
        if (kind === "exported") {
            _note = qsTr("Exported to %1.").arg(r.path || "")
            return true
        }
        if (kind === "menufile") {
            if (_menuKb && _menuKb.id === ctx.id) {
                _kbMenu.fileName = _kbCode.fileBase(r.path)
                _kbMenu.openAt(ctx.item, ctx.x, ctx.y)
            }
            return true
        }
        if (kind === "keybindsfile") {
            var fp = String(r.path || "").replace(/\\/g, "/")
            _filesCode.openFolder(fp.substring(0, Math.max(0, fp.lastIndexOf("/"))))
            return true
        }
        if (kind === "deleted") {
            _note = qsTr("Deleted %1.").arg(ctx || "")
            ask("keybinds", {}, "keybinds")
            return true
        }
        if (kind === "renamed") {
            if (_props) { var np = _props; np.friendlyName = r.friendlyName || ""; _props = np }
            ask("keybinds", {}, "keybinds")
            return true
        }
        if (kind === "import") {
            _note = qsTr("Imported %1.").arg(r.name || "")
            if (r.id) _kbId = r.id
            ask("keybinds", {}, "keybinds")
            _kbCode.switchKeybinds()
            return true
        }
        return false
    }

    // The answers for Hardware, Missing devices, Snapshots, Conflicts and the plans that write Elite's files. True when `kind` is one of them.
    function _okFiles(kind, ctx, r) {
        if (kind === "hardware") {
            _hardware = r
            return true
        }
        if (kind === "set_hardware") {
            _hardware = r.devices ? r : _hardware
            ask("hardware", _kbCode.kbArgs({}), "hardware")
            _lists = ({})
            _reload.clearSel()
            _reload.loadArea()
            _reload.askMissing()
            return true
        }
        if (kind === "movecheck") {
            // With nothing to write the check still shows when some slots were not moved, so
            // their reasons are seen (Apply is then off).
            var notMoved = (r.check && r.check.notMoved) || []
            if (!(r.files || []).length && !notMoved.length) {
                _note = qsTr("Nothing to move: no command uses those devices.")
            return true
            }
            _movePlan = r
            _movePopup.open()
            return true
        }
        if (kind === "missing") {
            _missing = r
            return true
        }
        if (kind === "dismissed") {
            _reload.askMissing()
            return true
        }
        if (kind === "snapshots") {
            _snapshots = r.items || []
            return true
        }
        if (kind === "snapshotplan") {
            _filesCode.applyPlan(r, qsTr("Restored Elite's keybinds from the snapshot."), function (ok) {
                if (ok) _reload.afterFilesWritten()
            })
            return true
        }
        if (kind === "conflicts") {
            _conflicts = r.pairs || []
            return true
        }
        if (kind === "makeplan") {
            // "Made active as" is recorded only once the host has written the files.
            var madeId = _kbId
            var madeName = r.name || ""
            _filesCode.applyPlan(r, qsTr("%1 is now active in Elite.").arg(_kbCode.kbItem() ? _kbCode.kbItem().name : ""),
                       function (ok) {
                if (ok) ask("made_active", { keybinds: madeId, name: madeName }, "madeactive")
                else _reload.afterMakeActive()
            })
            return true
        }
        if (kind === "madeactive") {
            _reload.afterMakeActive()
            return true
        }
        if (kind === "rebindplan") {
            _filesCode.applyPlan(r, qsTr("Rebound %1 in Elite.").arg(_rebindCmd ? _rebindCmd.name : ""), function (ok) {
                if (!ok) return
                _rebindCmd = null
                _rebindControl = null
                _inUse = null
                _lists = ({})
                _reload.loadArea()
                _reload.refreshLinks()
                _reload.askExtras()
                ask("areas", _kbCode.kbArgs({}), "areas")
                _cmdCode.continueAfterRebind()
            })
            return true
        }
        return false
    }

    // The answers for a command's binding (In Use, Compare, the preview, Map, vJoy Order, changed commands). True when `kind` is one of them.
    function _okCommands(kind, ctx, r) {
        if (kind === "inuse") {
            var used = r.used || []
            _inUse = used.length ? { used: used, "for": ctx } : null
            _inUseOk = false
            if (!used.length && ctx === "rebind")
                _cmdCode.doRebind()
            return true
        }
        if (kind === "compare") {
            _compare = r
            return true
        }
        if (kind === "preview") {
            if (r.offer === "none") {
                _request = null
                _preview = { refused: r.reason || "" }
            } else {
                _request = r
                _cmdCode.applyPreview()
            }
            return true
        }
        if (kind === "map") {
            if (r.offer === "none") {
                _preview = { refused: r.reason || "" }
            return true
            }
            _cmdCode.doAdd(r)
            return true
        }
        if (kind === "order") {
            _order = r
            return true
        }
        if (kind === "set_order") {
            ask("vjoy_order", {}, "order")
            return true
        }
        if (kind === "changes") {
            _changed = r.changed || []
            _rowsCode.rebuild()
            return true
        }
        return false
    }
}
