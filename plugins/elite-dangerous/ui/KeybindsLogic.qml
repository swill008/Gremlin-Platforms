// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: the keybinds on show (the drop-down, Properties, the right-click menu, import, export, delete, Compare, Make Active).
// Part of Main.qml (_kbCode); names it uses are the window's, found through the window's context.
// Used by: CommandActions, CompareBar, ConflictsLogic, HardwareLogic, KeybindsBar, Main, ReadAndReload, ReplyHandler, WindowActions.

import QtQuick
import Gremlin.Menus

QtObject {
    // Every reading method takes the keybinds on show.
    function kbArgs(a) {
        if (_kbId.length) a.keybinds = _kbId
        return a
    }

    function kbItem() {
        var items = _kb.items || []
        for (var i = 0; i < items.length; i++)
            if (items[i].id === _kbId) return items[i]
        return null
    }

    function imported() {
        var it = kbItem()
        return !!it && it.source === "imported"
    }

    function syncPicker() {
        var items = _kb.items || []
        for (var i = 0; i < items.length; i++)
            if (items[i].id === _kbId) { _kbBar.box.currentIndex = i; return }
    }

    // The picker chose other keybinds (or the first answer named the active ones).
    function switchKeybinds() {
        _reload.clearRead()
        _compare = null
        _hardware = ({ devices: [] })
        _hwPicks = ({})
        _compareWith = ""
        _conflicts = []
        _error = ""
        ask("areas", kbArgs({}), "areas")
        _reload.loadArea()
        _reload.refreshLinks()
        _reload.askExtras()
        if (_compareTab) loadCompare()
    }

    // Where the keybinds picked to compare are in the Compare with list (-1: none picked).
    function compareIndex() {
        var items = (_kb.items || []).filter(function (it) { return it.id !== _kbId })
        for (var i = 0; i < items.length; i++)
            if (items[i].id === _compareWith) return i
        return -1
    }

    function loadCompare() {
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
    function kbTitle(it) {
        if (it.source !== "imported") {
            // Your own keybinds: a friendly name replaces "Your keybinds", the presets stay.
            if (!it.friendlyName) return it.name
            var at = it.name.indexOf(" (")
            return it.friendlyName + (at >= 0 ? it.name.substring(at) : "")
        }
        return it.friendlyName ? it.friendlyName : qsTr("%1 (imported)").arg(it.name)
    }

    function kbNote(it) {
        return (it.source === "imported" && it.friendlyName)
            ? qsTr("(%1, imported)").arg(it.name) : ""
    }

    function openProperties() {
        ask("keybinds_properties", { keybinds: _kbId }, "props")
    }

    function renameKeybinds(name) {
        ask("set_friendly_name", { keybinds: _kbId, name: name }, "renamed")
    }

    function kbRowNames() {
        return (_kb.items || []).map(function (it) { return kbTitle(it) })
    }

    function kbByRow(row) {
        var want = String(row === undefined ? "" : row).toLowerCase()
        var items = _kb.items || []
        for (var i = 0; i < items.length; i++)
            if (kbTitle(items[i]).toLowerCase() === want || items[i].id.toLowerCase() === want
                    || String(items[i].name).toLowerCase() === want)
                return items[i]
        return null
    }

    // The menu's actions work on the entry the row names: it becomes the one on show.
    function selectKb(it) {
        if (it.id === _kbId) return
        _kbId = it.id
        switchKeybinds()
        syncPicker()
    }

    // The menu opens for the entry; for Elite's own keybinds (which can use several presets) it
    // first asks which file Duplicate and Export copy, to name it ("Export Custom.4.2.binds...").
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

    function fileBase(path) {
        var f = String(path || "").replace(/\\/g, "/")
        return f.substring(f.lastIndexOf("/") + 1)
    }

    function exportName(it) {
        if (it.source === "imported") return it.name + ".binds"
        return _kbMenu.fileName.length ? _kbMenu.fileName : qsTr("Keybinds.binds")
    }

    function exportKeybinds(it, path) {
        ask("export_keybinds", { keybinds: it.id, path: path }, "exported")
    }

    function deleteKeybinds(it) {
        var shown = kbTitle(it)
        Commands.ask(_root, {
            title: qsTr("Delete %1?").arg(shown),
            text: qsTr("Gremlin's copy of these keybinds is removed. Elite's own files are not touched."),
            undoable: false,
            action: qsTr("Delete"),
            onAccept: function () { ask("delete_keybinds", { id: it.id }, "deleted", shown) }
        })
    }

    // Width of the widest keybinds name, so the picker shows its text in full.
    function measureKb() {
        var items = _kb.items || []
        var w = 0
        for (var i = 0; i < items.length; i++) {
            _kbMetrics.text = kbTitle(items[i]) + (kbNote(items[i]) ? "  " + kbNote(items[i]) : "")
            w = Math.max(w, _kbMetrics.advanceWidth)
        }
        _kbTextWidth = w
    }

    function makeActive() {
        var it = kbItem()
        if (!it || _filesBusy) return
        _error = ""
        _note = ""
        _reload.refreshLinks()
        ask("make_active_plan", { keybinds: _kbId, name: it.name }, "makeplan")
    }
}
