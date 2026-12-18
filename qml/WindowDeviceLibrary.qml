// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI
import Gremlin.Backend
import "helpers.js" as Helpers
import "device_library_open.js" as DeviceLibraryOpen
import "confirm.js" as Confirm

// The Device Library (10 Device Library): every device the program has
// known and its saved setups, with Copy, Swap and Change vJoy Output. Its
// model (context property deviceLibrary) is the only thing it talks to.
ApplicationWindow {
    id: _lib
    objectName: "deviceLibraryWindow"
    font.pixelSize: Style.fontSize
    font.family: Style.uiFont

    // No width/height binding: ToolWindowMemory sets the size once when
    // the window opens (saved size, or its default fitted to the screen);
    // a binding on Screen would re-run on another screen and undo it.
    minimumWidth: Style.fitWidth(Style.dp(860), Screen)
    minimumHeight: Style.fitHeight(Style.dp(520), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: "Device Library"

    readonly property var lib: typeof deviceLibrary !== "undefined" ? deviceLibrary : null
    readonly property var details: lib ? lib.details : ({})
    readonly property bool hasSel: details && details.key !== undefined
    readonly property bool isSetup: hasSel && details.kind === "setup"
    readonly property bool isDevice: hasSel && details.kind === "device"
    readonly property bool busy: lib ? lib.busy : false
    // The last change's outcome, shown above the status bar (the shared
    // message line, 01 S142).
    readonly property string message: _message.text
    readonly property bool messageBad: _message.failed
    // The open delete question (01 S140), or null.
    property var asking: null
    // The shared Rename box is open (01 S135).
    readonly property bool renaming: _nameField.open

    ToolWindowMemory {
        host: _lib
        name: "device-library"
        defaultWidth: Style.fitWidth(Style.dp(1180), Screen)
        defaultHeight: Style.fitHeight(Style.dp(720), Screen)
    }

    EscapeCloses { host: _lib }

    // 07 S2, 10 S2 (gripe 74): the window opens on the device used last in it, kept in the
    // program's settings under its own name (placement "tool-rows": "deviceLibrary").
    WindowPlacement { id: _place }
    readonly property string _selectedDevice: hasSel && !several ? (details.deviceKey || "") : ""
    on_SelectedDeviceChanged: {
        if (_selectedDevice.length)
            _place.saveToolRowState("deviceLibrary", JSON.stringify({ device: _selectedDevice }))
    }
    // The device used last; "" when none was or it is not in the Library any more.
    function _lastDevice() {
        var state = {}
        try {
            state = JSON.parse(_place.toolRowState("deviceLibrary"))
        } catch (e) {
            state = {}
        }
        var key = state && state.device ? String(state.device) : ""
        return key.length && _rowOf(key) ? key : ""
    }

    Component.onCompleted: if (lib) lib.refresh()
    onActiveChanged: if (active && lib && !busy) lib.refresh()

    // Opens on a device and, for the card menu items, its dialog (S2).
    function openOn(deviceName, guid, action) {
        if (!lib)
            return
        lib.refresh()
        var key = (deviceName.length || guid.length) ? lib.findDevice(deviceName, guid) : ""
        if (key.length)
            lib.select(key)
        else if (deviceName.length) {
            showMessage(deviceName + " isn't in the Device Library.", true)
            return
        } else
            // Opened from the menu: the device used last, empty when it is gone;
            // an open window keeps what is selected (gripe 74).
            if (!hasSel && lib.selectedKeys.length === 0)
                lib.select(_lastDevice())
        if (action === "copy")
            openCopy()
        else if (action === "swap")
            openSwap()
        else if (action === "output")
            openOutput()
    }

    // S54: after Remove, Delete or Clear Setup the line ends with Undo.
    function showMessage(text, bad, undoable) {
        if (undoable === true)
            _message.show(text, bad === true, "Undo", function() { _lib.undo() })
        else
            _message.show(text, bad === true)
    }

    // 01 S140: the shared question. History can put every Library delete
    // back (S51), and the question says where.
    function askConfirm(title, text, action, run) {
        var dlg = Confirm.ask(_lib, {
            title: title,
            text: text,
            undoable: true,
            note: "You can restore it from Tools › History.",
            action: action,
            onAccept: function() { _lib.asking = null; run() },
            onCancel: function() { _lib.asking = null }
        })
        if (dlg)
            asking = dlg
    }

    // S53: Edit › Undo / Redo, the menus' buttons and the message line's
    // link: this session's Library changes, newest first.
    readonly property string undoText: lib && lib.undoText ? lib.undoText : ""
    readonly property string redoText: lib && lib.redoText ? lib.redoText : ""
    // D-10-STATUS-LAST: the change's own name, without "Undo "/"Redo ".
    readonly property string undoTitle: _stepTitle(undoText, "Undo")
    readonly property string redoTitle: _stepTitle(redoText, "Redo")
    // The newest step was an Undo: the status bar says what Redo puts back.
    property bool justUndid: false
    // S53a: the status bar's last change (nothing before any change).
    readonly property string lastChangeText: justUndid && redoTitle.length
        ? "Undone: " + redoTitle
        : (undoTitle.length ? "Last change: " + undoTitle : "")
    function _stepTitle(text, word) {
        return text.indexOf(word + " ") === 0 ? text.slice(word.length + 1)
            : (text === word ? "" : text)
    }
    function undo() {
        if (lib && !busy && undoText.length) {
            justUndid = true
            lib.undo()
        }
    }
    function redo() {
        if (lib && !busy && redoText.length) {
            justUndid = false
            lib.redo()
        }
    }
    function _undoHeader() {
        return [
            { label: "Undo", enabled: !busy && undoText.length > 0, run: function() { _lib.undo() } },
            { label: "Redo", enabled: !busy && redoText.length > 0, run: function() { _lib.redo() } }
        ]
    }

    // A text box with the focus keeps its own keys (Delete, Ctrl+Z).
    function _typing() {
        var f = activeFocusItem
        return !!f && ("cursorPosition" in f)
    }

    // S55: Delete… on a saved setup, Remove from Library… on a device not
    // plugged in; nothing on a plugged-in stick or a built-in input.
    function deleteKey() {
        if (_typing() || Confirm.isOpen(_lib) || _restoreDlg.opened || renaming || !canDelete)
            return
        if (isDevice && !several && (deviceConnected || builtIn))
            return
        askDelete()
    }

    // What each change says when it is done.
    readonly property var doneText: ({
        "copy": "Copied. The program kept an autosave of the stick first, and Edit › Undo puts it back.",
        "swap": "Swapped. The program kept an autosave of each stick first, and Edit › Undo puts them back.",
        "output": "The vJoy output changed. Edit › Undo puts it back.",
        "undo": "Undone.",
        "redo": "Redone.",
        "import": "The device file was added as a saved setup.",
        "export": "The saved setup was exported.",
        "delete": "Deleted.",
        "tidy": "The Library was tidied.",
        "save": "Saved to the Device Library.",
        "settings": "Device Library Settings saved.",
        "remove": "Removed from the Library.",
        "deleteSetups": "The saved setups were deleted. The stick keeps its settings.",
        "deleteMany": "Deleted.",
        "resetName": "The name is back to the device's own name. Edit › Undo puts your name back.",
        "keep": "Kept as your own. The autosave limit never removes it.",
        "restore": "Restored. The program kept an autosave of the stick first, and Edit › Undo puts it back.",
        "exportCurrent": "The current setup was exported."
    })

    Connections {
        target: _lib.lib
        function onResult(res) {
            var op = res.op
            if (op === "profiles" || op.indexOf("plan") === 0)
                return
            if (!res.ok) {
                _lib.showMessage(res.error || "That didn't work.", true)
                return
            }
            if (op === "rename" || op === "describe")
                return
            var text = _lib.doneText[op] || "Done."
            var more = (res.warnings || []).concat(res.notes || [])
            if (more.length)
                text += " " + more.join("  ")
            _lib.showMessage(text, (res.warnings || []).length > 0,
                             ["remove", "delete", "deleteMany", "deleteSetups"].indexOf(op) >= 0)
        }
    }

    // | Actions (menus and the details' buttons)

    readonly property bool deviceConnected: hasSel && details.connected === true
    // S6: a built-in input (Keyboard, OSC) offers only Save, Restore,
    // Export, Rename and Edit Description.
    readonly property bool builtIn: hasSel && details.builtIn === true
    // Copy takes a saved setup, or a device's current settings (S22): on a
    // device with none here (deleted, from a pack), its newest saved setup.
    readonly property bool canCopy: !busy && hasSel && !several && !builtIn
        && (isSetup || details.hasCurrent === true || details.count > 0)
    // S12: what the device has now (a module file, or plugged in: its
    // bindings) can be saved; a Deleted or pack-only device has nothing.
    readonly property bool canSave: !busy && hasSel && !several && details.hasCurrent === true
    // S30: any stick with an id, plugged in or not.
    readonly property bool canOutput: !busy && hasSel && !several && !builtIn && (details.guid || "").length > 0
    // S15: a saved setup; a device not connected (Remove from Library); a
    // connected one's saved setups (Delete Saved Setups). S50: several.
    readonly property var picked: lib ? lib.selectedKeys : []
    readonly property bool several: picked.length > 1
    readonly property bool canDelete: !busy && hasSel && !(isDevice && builtIn)
        && (several ? manyAction().length > 0
                    : (isSetup || !deviceConnected || details.count > 0))

    // Why Swap, Change vJoy Output and Delete can't be used now (01 S206).
    readonly property string busyReason: "Wait until the Library finishes."
    readonly property string swapReason: busy ? busyReason
        : !hasSel ? "Pick a device first."
        : "You can only swap a stick that's plugged in."
    readonly property string outputReason: busy ? busyReason
        : "Pick a device or one of its saved setups first."
    readonly property string deleteReason: busy ? busyReason
        : !hasSel ? "Pick a device or a saved setup first."
        : several ? "Remove from Library only works on devices that aren't plugged in."
        : "This device has no saved setups to delete."

    function openCopy() {
        if (!hasSel)
            return
        if (isDevice && details.hasCurrent !== true) {
            var newest = lib.newestSetup(details.key)
            if (!newest.length) {
                showMessage(details.name + " has nothing to copy. It isn't set up here and has no saved setup.", true)
                return
            }
            lib.select(newest)
        }
        _copyDlg.openFor(details)
    }
    function openSwap() { if (hasSel) _swapDlg.openFor(details) }
    function openOutput() { if (hasSel) _outputDlg.openFor(details) }
    function openSave() { if (hasSel) _saveDlg.openFor(details) }
    // F2 / Rename…: the shared Rename box (01 S135) on the selected item;
    // what it saves goes to that item (10 S7: a device's Home card too).
    property string renameKey: ""
    function startRename() {
        if (!hasSel || busy || several || _nameField.open)
            return
        renameKey = details.key
        _nameField.name = details.name
        _nameField.start()
    }
    // Reset Name (10 S68): takes the user's name off the selected device, no
    // question first (History can restore it).
    function resetName() {
        if (!hasSel || busy || several || isSetup || details.renamed !== true)
            return
        _lib.lib.resetName(details.key)
    }
    // Edit › Delete… and the details' Delete…: what S15 gives the
    // selection (on a connected device, its saved setups).
    function askDelete() {
        if (!canDelete)
            return
        if (several)
            askMany()
        else if (isSetup) {
            var key = details.key
            askConfirm("Delete the saved setup “" + details.name + "”?",
                       "The Device Library no longer keeps it.",
                       "Delete Saved Setup", function() { _lib.lib.deleteItem(key) })
        }
        else if (!deviceConnected)
            askRemove()
        else
            askDeleteSetups()
    }

    // | Deleting by the device's state (S15, S47): each asks first and
    // names what goes.

    function _setupsText(n) {
        return n === 1 ? "its saved setup" : "its " + n + " saved setups"
    }

    // A not connected device: it and all its saved setups, and its module
    // file here first, as Home's Delete Device does (autosave first,
    // refused while the profile runs).
    function askRemove() {
        var key = details.key
        var plan = lib.removalPlan(key)
        var heading = "Remove " + details.name
            + (details.count > 0 ? " and " + _setupsText(details.count) : "")
            + " from the Library?"
        // Delete Device's autosave goes too; History keeps it all (S51).
        var body = plan.module_file ? "Its folder here (settings, map, images) is removed too." : ""
        askConfirm(heading, body, "Remove from Library", function() { _lib.runRemove([key]) })
    }

    // A connected device: Clear Setup is Home's Delete Device for it.
    function askClearSetup() {
        var key = details.key
        askConfirm("Clear the setup of " + details.name + "?",
                   "This works like Delete Device on Home. The program first keeps an autosave in the Device Library, "
                   + "then removes the module file and its bindings. The stick stays plugged in, "
                   + "with no setup.",
                   "Clear Setup", function() { _lib.runClearSetup(key) })
    }

    function askDeleteSetups() {
        var key = details.key
        askConfirm("Delete " + details.name + "'s "
                   + (details.count === 1 ? "saved setup" : details.count + " saved setups") + "?",
                   "The Device Library no longer keeps them. The stick keeps its settings.",
                   "Delete Saved Setups", function() { _lib.lib.deleteSavedSetups(key) })
    }

    // S50: what Delete… / Remove from Library… does to several rows ("" when
    // neither applies: devices that are connected).
    function manyAction() {
        if (!lib || picked.length < 2)
            return ""
        var rows = lib.rows
        var kind = ""
        for (var i = 0; i < picked.length; i++) {
            var row = _rowOf(picked[i])
            if (!row)
                continue
            kind = row.kind
            if (row.kind === "device" && (row.state === "connected" || row.builtIn === true))
                return ""
        }
        return kind === "device" ? "remove" : (kind === "setup" ? "delete" : "")
    }
    function _rowOf(key) {
        var rows = lib ? lib.rows : []
        for (var i = 0; i < rows.length; i++)
            if (rows[i].key === key)
                return rows[i]
        return null
    }

    // One question that lists them.
    function askMany() {
        var what = manyAction()
        if (!what.length)
            return
        var keys = picked.slice()
        var lines = []
        var setups = 0
        var files = 0
        for (var i = 0; i < keys.length; i++) {
            var row = _rowOf(keys[i])
            if (!row)
                continue
            setups += row.count || 0
            if (what === "remove" && lib.removalPlan(keys[i]).module_file)
                files += 1
            lines.push("•  " + (row.label || row.name)
                       + (what === "remove" && row.count ? "  (" + row.countText.toLowerCase() + ")" : ""))
        }
        if (what === "delete")
            askConfirm("Delete these " + keys.length + " saved setups?",
                       lines.join("\n") + "\n\nThe Device Library no longer keeps them.",
                       "Delete Saved Setups", function() { _lib.lib.deleteMany(keys) })
        else
            askConfirm("Remove these " + keys.length + " devices"
                       + (setups ? " and their " + (setups === 1 ? "saved setup" : setups + " saved setups") : "")
                       + " from the Library?",
                       lines.join("\n")
                       + (files ? "\n\nA device folder that's still here is removed too, as Delete Device does on Home. "
                                  + "The program keeps an autosave first." : ""),
                       "Remove from Library", function() { _lib.runRemove(keys) })
    }

    // To the main window (Main.qml libraryAction): Home's Delete Device,
    // Module Setup, Device Mapping Editor, Show on Home (S15, S44). Its Result.
    function toMain(action, key) {
        var raw = DeviceLibraryOpen.toMain(action, lib.deviceTarget(key))
        var res = {}
        try {
            res = JSON.parse(raw)
        } catch (err) {
            res = { ok: false, error: "That didn't work." }
        }
        if (!res.ok)
            showMessage(String(res.error || "That didn't work."), true)
        return res
    }

    // Remove from Library: Delete Device first where a module file is still
    // here (stops at the first refused), then the Library's part. All of it
    // is one History entry (S51-S52): the model's group, ended by the
    // removal's result (or here when it stops early).
    function runRemove(keys) {
        lib.beginRemove(keys)
        for (var i = 0; i < keys.length; i++) {
            var plan = lib.removalPlan(keys[i])
            if (!plan.module_file)
                continue
            // Delete Device's reason when it fails (S47, D-10-REMOVE-ERROR);
            // and when it kept the file (another stick uses it), say so.
            var res = toMain("deleteDevice", keys[i])
            if (!res.ok) {
                lib.endRemove()
                return
            }
            if (lib.removalPlan(keys[i]).module_file) {
                lib.endRemove()
                showMessage((plan.shown || plan.name) + "'s module file is still here"
                            + (res.keptFile ? " because another stick uses it." : ".")
                            + " Nothing was removed from the Library.", true)
                return
            }
        }
        if (keys.length === 1)
            lib.removeDevice(keys[0])
        else
            lib.deleteMany(keys)
    }

    // One History entry, "Cleared the setup of X" (S52).
    function runClearSetup(key) {
        lib.beginClearSetup(key)
        var ok = toMain("deleteDevice", key).ok
        lib.endRemove()
        if (!ok)
            return
        lib.refresh()
        showMessage("The setup is cleared. The program kept an autosave in the Device Library first.", false, true)
    }

    // S48: back on its own stick, as Copy does.
    // S6: Restore… on a built-in input puts back its newest saved setup.
    function askRestoreNewest() {
        if (!hasSel || details.count < 1)
            return
        var newest = lib.newestSetup(details.key)
        if (!newest.length)
            return
        lib.select(newest)
        askRestore()
    }

    function askRestore() {
        var key = details.key
        _restoreDlg.ask("Restore “" + details.name + "” to " + details.deviceName + "?",
                        "The program puts it back on the stick the way Copy does. It keeps an autosave of the stick "
                        + "first, and Edit › Undo puts that back.",
                        function() { _lib.lib.restoreToStick(key) })
    }

    function editDescription() {
        _description.forceActiveFocus()
        _description.cursorPosition = _description.text.length
    }

    // The suggested file name for the selection: a device file (.gmap,
    // S60; D-FIXLIST-B2: the only kind written or read).
    function _packName() {
        return details.name.replace(/[\\/:*?"<>|]/g, "_") + ".gmap"
    }
    function exportSaved() {
        _exportFile.key = details.key
        _exportFile.currentFile = _packName()
        _exportFile.open()
    }
    function exportCurrent() {
        _exportCurrentFile.key = details.key
        _exportCurrentFile.currentFile = _packName()
        _exportCurrentFile.open()
    }

    // | Right-click menus (S43-S50)

    // The row the menu is for ("" = empty space in the list).
    property string menuKey: ""

    function rowMenuModel() {
        if (!lib)
            return MenuModel.menu("", "", [], [])
        var free = !busy
        if (!menuKey.length)
            return MenuModel.menu("library-space", "Device Library", [
                MenuModel.action("Import Device…", function() { _importFile.open() }, free),
                MenuModel.action("Expand All", function() { _lib.lib.setAllOpen(true) }),
                MenuModel.action("Collapse All", function() { _lib.lib.setAllOpen(false) }),
                MenuModel.action("Device Library Settings…", function() { _settingsDlg.openNow() }, free)
            ], [], _lib._undoHeader())
        var d = details
        var row = _rowOf(menuKey)
        if (several) {
            var what = manyAction()
            var title = picked.length + (row && row.kind === "device" ? " devices" : " saved setups")
            return MenuModel.menu("library-many", title, [
                what === "delete" ? MenuModel.action("Delete…", function() { _lib.askMany() }, free, { danger: true }) : null,
                what === "remove" ? MenuModel.action("Remove from Library…", function() { _lib.askMany() }, free, { danger: true }) : null,
                // A plugged-in stick among them: Remove greyed out, its tooltip
                // says why, not an empty menu (D-10-MENU-TIPS).
                what === "" && row && row.kind === "device"
                    ? MenuModel.action("Remove from Library…", function() {}, false, {
                          shownOff: true,
                          tip: "Remove from Library only works on devices that aren't plugged in." })
                    : null
            ], [], _lib._undoHeader())
        }
        if (d.kind === "setup") {
            var autosave = d.origin === "autosave" && !d.own
            var ownBuiltIn = d.builtIn === true
            return MenuModel.menu("library-setup", d.name, [
                ownBuiltIn ? null
                    : MenuModel.action("Copy to Another Stick…", function() { _lib.openCopy() }, free),
                // Plugged in, or set up here (a module file): a stick that isn't plugged in
                // can be restored to too (10 S48, D-OFFLINE-EDIT).
                MenuModel.action("Restore to This Stick…", function() { _lib.askRestore() },
                                 free && (d.connected === true || ownBuiltIn || (d.module || "").length > 0)),
                MenuModel.action("Export…", function() { _lib.exportSaved() }, free),
                MenuModel.action("Rename…", function() { _lib.startRename() }, free, { hint: "F2" }),
                MenuModel.action("Edit Description", function() { _lib.editDescription() }, free),
                MenuModel.action("Show in History", function() { _lib.toMain("history", d.deviceKey) }),
                autosave ? MenuModel.action("Keep This Autosave", function() { _lib.lib.keep(d.key) }, free) : null,
                MenuModel.action("Delete…", function() { _lib.askDelete() }, free, { danger: true })
            ], [], _lib._undoHeader())
        }
        if (d.builtIn === true)
            return MenuModel.menu("library-builtin", d.name + " · Built-in input", [
                MenuModel.action("Save to Device Library…", function() { _lib.openSave() }, canSave),
                MenuModel.action("Restore…", function() { _lib.askRestoreNewest() }, free && d.count > 0),
                MenuModel.action("Export…", function() { _lib.exportCurrent() }, free),
                MenuModel.action("Rename…", function() { _lib.startRename() }, free, { hint: "F2" }),
                d.renamed === true ? MenuModel.action("Reset Name", function() { _lib.resetName() }, free) : null,
                MenuModel.action("Edit Description", function() { _lib.editDescription() }, free)
            ], [], _lib._undoHeader())
        var connected = d.connected === true
        var current = d.hasCurrent === true
        // It has a card on Home: plugged in, or a module file here.
        var card = connected || (d.module || "").length > 0
        // D-10-DELETE-CLARITY: the title names the state the delete items
        // depend on; each one's tooltip says what it does (D-10-MENU-TIPS).
        var stateText = connected ? "Connected" : (d.state === "deleted" ? "Deleted" : "Not connected")
        return MenuModel.menu("library-device", d.name + " · " + stateText, [
            MenuModel.action("Copy to Another Stick…", function() { _lib.openCopy() }, free && current),
            MenuModel.action("Swap with Another Stick…", function() { _lib.openSwap() }, free && connected),
            MenuModel.action("Change vJoy Output…", function() { _lib.openOutput() }, canOutput),
            MenuModel.action("Save to Device Library…", function() { _lib.openSave() }, canSave),
            MenuModel.action("Export Current Setup…", function() { _lib.exportCurrent() }, free && current),
            MenuModel.action("Rename…", function() { _lib.startRename() }, free, { hint: "F2" }),
            d.renamed === true ? MenuModel.action("Reset Name", function() { _lib.resetName() }, free) : null,
            MenuModel.action("Edit Description", function() { _lib.editDescription() }, free),
            MenuModel.action("Open Module Setup…", function() { _lib.toMain("moduleSetup", d.key) }, card),
            MenuModel.action("Open Device Mapping Editor", function() { _lib.toMain("deviceMappingEditor", d.key) }, card),
            MenuModel.action("Show on Home", function() { _lib.toMain("home", d.key) }, card),
            MenuModel.action("Show in History", function() { _lib.toMain("history", d.key) }),
            row && row.hasChildren
                ? MenuModel.action(row.open ? "Collapse" : "Expand", function() { _lib.lib.toggleOpen(d.key) })
                : null,
            connected ? null
                : MenuModel.action("Remove from Library…", function() { _lib.askRemove() }, free,
                                   { danger: true, tip: "The Library no longer keeps it or its saved setups" }),
            connected
                ? MenuModel.action("Clear Setup…", function() { _lib.askClearSetup() }, free,
                                   { danger: true, tip: "This removes its settings. The stick stays plugged in." })
                : null,
            connected && d.count > 0
                ? MenuModel.action("Delete Saved Setups…", function() { _lib.askDeleteSetups() }, free,
                                   { danger: true, tip: "This removes only the saved setups. Its settings stay." })
                : null
        ], [], _lib._undoHeader())
    }

    // A right-click on the list: on a row, it is selected first (unless it
    // is one of several selected), then its menu opens; elsewhere, the
    // empty space's menu.
    function rightClickAt(key, item, x, y) {
        if (key.length && picked.indexOf(key) < 0)
            lib.select(key)
        menuKey = key
        _rowMenu.openAt(item, x, y)
    }

    // The Menu key and Shift+F10: the menu on the selected row.
    function openMenuOnSelection() {
        if (!lib)
            return
        var key = lib.selected
        var rows = lib.rows
        var index = -1
        for (var i = 0; i < rows.length; i++)
            if (rows[i].key === key)
                index = i
        if (index < 0) {
            rightClickAt("", _list, Style.dp(24), Style.dp(12))
            return
        }
        _list.positionViewAtIndex(index, ListView.Contain)
        var item = _list.itemAtIndex(index)
        rightClickAt(key, item || _list, Style.dp(40), item ? item.height / 2 : Style.dp(12))
    }

    // Help (F1): the one Help window on the Device Library chapter (S42).
    function openGuide() {
        Helpers.createComponent("DialogHelp.qml", { chapter: "device-library" })
    }

    Shortcut { sequence: "F1"; onActivated: _lib.openGuide() }
    Shortcut { sequence: "F2"; onActivated: _lib.startRename() }
    // S53: a text box being typed in keeps its own Ctrl+Z.
    Shortcut { sequences: [StandardKey.Undo]; enabled: !_lib._typing(); onActivated: _lib.undo() }
    Shortcut { sequences: ["Ctrl+Y", "Ctrl+Shift+Z"]; enabled: !_lib._typing(); onActivated: _lib.redo() }
    Shortcut { sequence: StandardKey.Delete; onActivated: _lib.deleteKey() }
    // S43: the selected row's menu from the keyboard.
    Shortcut { sequences: ["Menu", "Shift+F10"]; onActivated: _lib.openMenuOnSelection() }

    ContextMenu {
        id: _rowMenu
        objectName: "libraryRowMenu"
        build: _lib.rowMenuModel
    }

    // S53: Library changes finish in the background, after the menu's own
    // refresh; the open menu follows them (Undo/Redo, items going off/on).
    // If what it was for is gone (an undo took the saved setup away), it
    // closes rather than showing another thing's menu.
    function _refreshRowMenu() {
        if (!_rowMenu.opened)
            return
        if (menuKey.length && !_rowOf(menuKey)) {
            _rowMenu.close()
            return
        }
        var kindBefore = _rowMenu.model.kind
        _rowMenu.refresh()
        if (_rowMenu.model.kind !== kindBefore)
            _rowMenu.close()
    }
    onUndoTextChanged: Qt.callLater(_refreshRowMenu)
    onRedoTextChanged: {
        // A new change clears Redo: the status bar shows it again.
        if (!redoText.length)
            justUndid = false
        Qt.callLater(_refreshRowMenu)
    }
    onBusyChanged: if (!busy) Qt.callLater(_refreshRowMenu)
    Connections {
        target: _lib.lib
        function onChanged() { Qt.callLater(_lib._refreshRowMenu) }
    }

    // 01 S143: device file choosers open in the last device file folder.
    FilePicker {
        id: _importFile
        objectName: "libraryImportPicker"
        kind: "device"
        mode: "open"
        title: "Import Device"
        nameFilters: ["Device files (*.gmap)"]
        onPicked: (selected) => _lib.lib.importPack(String(selected))
    }
    FilePicker {
        id: _exportFile
        objectName: "libraryExportPicker"
        property string key: ""
        kind: "device"
        mode: "save"
        title: "Export Saved Setup"
        nameFilters: ["Device files (*.gmap)"]
        defaultSuffix: "gmap"
        onPicked: (selected) => _lib.lib.exportSetup(key, String(selected))
    }
    FilePicker {
        id: _exportCurrentFile
        objectName: "libraryExportCurrentPicker"
        property string key: ""
        kind: "device"
        mode: "save"
        title: "Export Current Setup"
        nameFilters: ["Device files (*.gmap)"]
        defaultSuffix: "gmap"
        onPicked: (selected) => _lib.lib.exportCurrent(key, String(selected))
    }

    // S39: a device file (.gmap) dropped on the window is imported.
    DropArea {
        id: _drop
        objectName: "libraryDrop"
        anchors.fill: parent
        function gmapOf(urls) {
            for (var i = 0; i < urls.length; i++) {
                var url = String(urls[i]).toLowerCase()
                if (url.endsWith(".gmap"))
                    return String(urls[i])
            }
            return ""
        }
        onEntered: (drag) => { drag.accepted = drag.hasUrls && gmapOf(drag.urls).length > 0 }
        onDropped: (drop) => {
            var url = gmapOf(drop.urls)
            if (url.length && _lib.lib) {
                _lib.lib.importPack(url)
                drop.accept()
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        ThemedMenuBar {
            id: _menuBar
            Layout.fillWidth: true
            ThemedMenu {
                id: _fileMenu
                title: "File"
                ThemedMenuItem { text: "Import Device…"; enabled: !_lib.busy; onTriggered: _importFile.open() }
                ThemedMenuItem {
                    text: "Export Saved Setup…"
                    enabled: _lib.isSetup && !_lib.busy && !_lib.several
                    onTriggered: {
                        _lib.exportSaved()
                    }
                }
                ThemedMenuItem {
                    text: "Open Library Folder"
                    enabled: _lib.lib && _lib.lib.folderText.length > 0
                    onTriggered: Qt.openUrlExternally(_lib.lib.fileUrl(_lib.lib.folderText))
                }
                ThemedMenuSeparator {}
                ThemedMenuItem { text: "Close"; onTriggered: _lib.close() }
            }
            ThemedMenu {
                id: _editMenu
                title: "Edit"
                // D-10-STATUS-LAST: plain Undo / Redo, the change in the tooltip.
                ThemedMenuItem {
                    id: _undoItem
                    objectName: "libraryUndoItem"
                    text: "Undo"
                    hint: "Ctrl+Z"
                    shown: _lib.undoText.length > 0
                    enabled: !_lib.busy && _lib.undoText.length > 0
                    onTriggered: _lib.undo()
                    ToolTip.visible: hovered && _lib.undoTitle.length > 0
                    ToolTip.text: _lib.undoTitle
                }
                ThemedMenuItem {
                    id: _redoItem
                    objectName: "libraryRedoItem"
                    text: "Redo"
                    hint: "Ctrl+Y"
                    shown: _lib.redoText.length > 0
                    enabled: !_lib.busy && _lib.redoText.length > 0
                    onTriggered: _lib.redo()
                    ToolTip.visible: hovered && _lib.redoTitle.length > 0
                    ToolTip.text: _lib.redoTitle
                }
                ThemedMenuSeparator {}
                ThemedMenuItem { text: "Rename…"; hint: "F2"; enabled: _lib.hasSel && !_lib.busy && !_lib.several; onTriggered: _lib.startRename() }
                ThemedMenuItem { text: "Delete…"; danger: true; enabled: _lib.canDelete; onTriggered: _lib.askDelete() }
                ThemedMenuSeparator {}
                ThemedMenuItem { text: "Tidy Library…"; enabled: !_lib.busy; onTriggered: _tidyDlg.openNow() }
            }
            ThemedMenu {
                id: _deviceMenu
                title: "Device"
                ThemedMenuItem {
                    text: "Save to Device Library…"
                    enabled: _lib.canSave
                    onTriggered: _lib.openSave()
                }
                ThemedMenuSeparator {}
                ThemedMenuItem { text: "Copy to Another Stick…"; enabled: _lib.canCopy; onTriggered: _lib.openCopy() }
                ThemedMenuItem { text: "Swap with Another Stick…"; enabled: !_lib.busy && !_lib.several && _lib.deviceConnected; onTriggered: _lib.openSwap() }
                ThemedMenuItem { text: "Change vJoy Output…"; enabled: _lib.canOutput; onTriggered: _lib.openOutput() }
            }
            ThemedMenu {
                id: _viewMenu
                title: "View"
                Repeater {
                    model: [["connected", "Connected"], ["not_connected", "Not connected"],
                            ["deleted", "Deleted"], ["autosaves", "Autosaves"]]
                    delegate: ThemedMenuItem {
                        required property var modelData
                        text: modelData[1]
                        checkable: true
                        checked: _lib.lib ? _lib.lib.filters[modelData[0]] === true : true
                        onTriggered: _lib.lib.setFilter(modelData[0], !(_lib.lib.filters[modelData[0]] === true))
                    }
                }
                ThemedMenuSeparator {}
                ThemedMenuItem { text: "Expand All"; onTriggered: _lib.lib.setAllOpen(true) }
                ThemedMenuItem { text: "Collapse All"; onTriggered: _lib.lib.setAllOpen(false) }
                ThemedMenuSeparator {}
                ThemedMenuItem { text: "Search…"; hint: "Ctrl+F"; onTriggered: _search.focusField() }
            }
            ThemedMenu {
                id: _settingsMenu
                title: "Settings"
                ThemedMenuItem { text: "Device Library Settings…"; enabled: !_lib.busy; onTriggered: _settingsDlg.openNow() }
            }
            ThemedMenu {
                id: _helpMenu
                title: "Help"
                ThemedMenuItem { text: "Help"; hint: "F1"; onTriggered: _lib.openGuide() }
            }
        }

        SplitView {
            id: _split
            objectName: "librarySplit"
            Layout.fillWidth: true
            Layout.fillHeight: true
            orientation: Qt.Horizontal

            // S3: the divider's place is remembered as the list's share.
            property bool applying: false

            function applyRatio() {
                if (!_lib.lib || width < 8)
                    return
                applying = true
                _listPane.SplitView.preferredWidth = Math.round(width * _lib.lib.splitRatio)
                applying = false
            }

            function saveRatio() {
                if (applying || !_lib.lib || width < 8 || _listPane.width <= 0)
                    return
                _lib.lib.setSplitRatio(_listPane.width / width)
            }

            onWidthChanged: applyRatio()
            onResizingChanged: if (!resizing) saveRatio()

            // | Left: filters, search, the list (S3)
            Pane {
                id: _listPane
                objectName: "libraryListPane"
                // Its width comes from the kept share (_split.applyRatio).
                SplitView.minimumWidth: Style.dp(260)
                padding: Style.dp(12)
                background: Rectangle { color: Style.bgPage }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: Style.dp(8)

                    Flow {
                        Layout.fillWidth: true
                        spacing: Style.dp(6)
                        Repeater {
                            model: [["connected", "Connected"], ["not_connected", "Not connected"],
                                    ["deleted", "Deleted"], ["autosaves", "Autosaves"]]
                            delegate: Rectangle {
                                id: _chip
                                required property var modelData
                                objectName: "libraryFilter_" + modelData[0]
                                readonly property bool on: _lib.lib ? _lib.lib.filters[modelData[0]] === true : true
                                implicitWidth: _chipText.implicitWidth + Style.dp(18)
                                implicitHeight: Style.dp(24)
                                width: implicitWidth
                                height: implicitHeight
                                radius: height / 2
                                color: on ? Style.alpha(Style.accent, 0.12) : Style.clear
                                border.color: on ? Style.accent : Style.line
                                function toggle() { _lib.lib.setFilter(modelData[0], !on) }
                                Label {
                                    id: _chipText
                                    anchors.centerIn: parent
                                    text: (_chip.on ? "✓ " : "") + _chip.modelData[1]
                                    font.pixelSize: Style.dp(12)
                                    color: _chip.on ? Style.fgStrong : Style.fgMuted
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: _chip.toggle()
                                }
                            }
                        }
                    }

                    // S5, 01 S141: the shared search box (Ctrl+F, ×, Esc).
                    SearchBox {
                        id: _search
                        objectName: "librarySearch"
                        Layout.fillWidth: true
                        tagWindow: "library"
                        placeholder: "Search names, descriptions, profiles, modes, vJoy…  (Ctrl+F)"
                        count: _list.count
                        onQueryChanged: if (_lib.lib) _lib.lib.setSearch(query)
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        color: Style.bgCard
                        border.color: Style.line
                        radius: Style.dp(4)
                        clip: true

                        EmptyState {
                            objectName: "libraryEmpty"
                            anchors.fill: parent
                            anchors.margins: Style.dp(12)
                            visible: _list.count === 0
                            text: _search.query.length ? "Nothing matches the search." : "No devices to show."
                        }

                        ListView {
                            id: _list
                            objectName: "libraryList"
                            anchors.fill: parent
                            anchors.margins: 1
                            model: _lib.lib ? _lib.lib.rows : []
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar {}

                            // S6: the internal inputs' heading (D-10-INTERNAL-NAME), under a thin
                            // divider after the last device; not clickable.
                            section.property: "section"
                            section.delegate: Item {
                                required property string section
                                width: ListView.view.width
                                height: section === "builtin" ? Style.dp(30) : 0
                                visible: section === "builtin"
                                Rectangle {
                                    objectName: "libraryBuiltInDivider"
                                    width: parent.width
                                    height: 1
                                    color: Style.line
                                }
                                Label {
                                    objectName: "libraryBuiltInHeading"
                                    anchors.left: parent.left
                                    anchors.leftMargin: Style.dp(10)
                                    anchors.bottom: parent.bottom
                                    anchors.bottomMargin: Style.dp(5)
                                    text: "INTERNAL INPUTS"
                                    font.pixelSize: Style.dp(11)
                                    font.letterSpacing: Style.dp(1)
                                    color: Style.fgMuted
                                }
                            }

                            delegate: Rectangle {
                                id: _row
                                required property var modelData
                                required property int index
                                readonly property bool isDev: modelData.kind === "device"
                                // Selected (one of several too, S50), hovered,
                                // pressed, being changed (S43).
                                readonly property bool isSel: _lib.picked.indexOf(modelData.key) >= 0
                                readonly property bool isBusy: _lib.lib !== null
                                    && _lib.lib.busyKeys.indexOf(modelData.key) >= 0
                                objectName: "libraryRow_" + modelData.key
                                width: ListView.view.width
                                height: isDev ? Style.dp(58) : Style.dp(42)
                                color: isSel ? Style.bgSelected
                                    : _rowMouse.pressed ? Style.alpha(Style.accent, 0.22)
                                    : _rowMouse.containsMouse ? Style.bgHover
                                    : (isDev ? Style.bgCard : Style.bgWell)

                                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Style.line }
                                Rectangle { visible: _row.isSel; width: Style.dp(3); height: parent.height; color: Style.accent }

                                MouseArea {
                                    id: _rowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    // S50: Ctrl-click adds or takes away, Shift-click a range.
                                    onClicked: (mouse) => _lib.lib.pick(_row.modelData.key,
                                        (mouse.modifiers & Qt.ControlModifier) ? "toggle"
                                        : (mouse.modifiers & Qt.ShiftModifier) ? "range" : "")
                                    // S40: a saved setup opens Copy; a device opens or closes.
                                    onDoubleClicked: {
                                        if (_row.isDev) {
                                            _lib.lib.toggleOpen(_row.modelData.key)
                                        } else {
                                            _lib.lib.select(_row.modelData.key)
                                            if (_row.modelData.builtIn !== true)
                                                _lib.openCopy()
                                        }
                                    }
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: _row.isDev ? Style.dp(8) : Style.dp(34)
                                    anchors.rightMargin: Style.dp(12)
                                    spacing: Style.dp(8)

                                    // The caret (S10).
                                    Text {
                                        visible: _row.isDev
                                        objectName: "libraryCaret_" + _row.modelData.key
                                        Layout.preferredWidth: Style.dp(18)
                                        text: _row.modelData.hasChildren ? (_row.modelData.open ? "" : "") : ""
                                        font.family: Style.iconFont
                                        font.pixelSize: Style.dp(13)
                                        color: Style.fgSoft
                                        MouseArea {
                                            anchors.fill: parent
                                            anchors.margins: -Style.dp(6)
                                            enabled: _row.modelData.hasChildren === true
                                            onClicked: _lib.lib.toggleOpen(_row.modelData.key)
                                        }
                                    }
                                    // A device's small picture, its icon when it has none (S6).
                                    DeviceThumb {
                                        visible: _row.isDev
                                        objectName: "libraryThumb_" + _row.modelData.key
                                        source: _row.isDev ? (_row.modelData.photo || "") : ""
                                        glyph: _row.modelData.icon === "keyboard" ? "" : ""
                                    }
                                    // Saved setup (save mark) or autosave (S10).
                                    Text {
                                        visible: !_row.isDev
                                        text: _row.modelData.mark === "autosave" ? "" : ""
                                        font.family: Style.iconFont
                                        font.pixelSize: Style.dp(14)
                                        color: _row.modelData.mark === "autosave" ? Style.fgMuted : Style.info
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 0
                                        Label {
                                            objectName: "libraryRowName_" + _row.modelData.key
                                            Layout.fillWidth: true
                                            text: _row.modelData.label || _row.modelData.name
                                            elide: Text.ElideRight
                                            font.bold: _row.isDev
                                            color: Style.fgStrong
                                        }
                                        Label {
                                            Layout.fillWidth: true
                                            text: _row.isDev ? _row.modelData.description : _row.modelData.sub
                                            visible: text.length > 0
                                            elide: Text.ElideRight
                                            font.pixelSize: Style.dp(12)
                                            color: Style.fgMuted
                                        }
                                        // S6: a device's saved setups, under its name and description.
                                        Label {
                                            objectName: "libraryRowCount_" + _row.modelData.key
                                            visible: _row.isDev
                                            Layout.fillWidth: true
                                            text: _row.isDev ? (_row.modelData.countText || "") : ""
                                            elide: Text.ElideRight
                                            font.pixelSize: Style.dp(11)
                                            color: Style.fgMuted
                                        }
                                    }
                                    BusyIndicator {
                                        objectName: "libraryRowBusy_" + _row.modelData.key
                                        visible: _row.isBusy
                                        running: visible
                                        Layout.preferredWidth: Style.dp(16)
                                        Layout.preferredHeight: Style.dp(16)
                                    }
                                    Label {
                                        visible: !_row.isDev
                                        text: _row.isDev ? "" : _row.modelData.date
                                        font.pixelSize: Style.dp(12)
                                        color: Style.fgMuted
                                    }
                                    Rectangle {
                                        // S6: no Connected / Not connected badge on a built-in.
                                        visible: _row.isDev && _row.modelData.builtIn !== true
                                        implicitWidth: _state.implicitWidth + Style.dp(14)
                                        implicitHeight: Style.dp(20)
                                        radius: height / 2
                                        color: Style.clear
                                        border.color: _state.color
                                        Label {
                                            id: _state
                                            anchors.centerIn: parent
                                            text: _row.modelData.stateLabel || ""
                                            font.pixelSize: Style.dp(11)
                                            color: _row.modelData.state === "connected" ? Style.okText
                                                : _row.modelData.state === "deleted" ? Style.fgMuted : Style.fgSoft
                                        }
                                    }
                                }
                            }
                        }

                        // Right-clicks on the list (S43, S46): a row's menu,
                        // or the empty space's. Left clicks pass through.
                        MouseArea {
                            id: _listMenuArea
                            objectName: "libraryListMenuArea"
                            anchors.fill: _list
                            acceptedButtons: Qt.RightButton
                            onClicked: (mouse) => {
                                var row = _list.itemAt(mouse.x + _list.contentX, mouse.y + _list.contentY)
                                // The built-in heading is no row (S6).
                                _lib.rightClickAt(row && row.modelData ? String(row.modelData.key) : "", _listMenuArea, mouse.x, mouse.y)
                            }
                        }
                    }
                }
            }

            // | Right: what is selected (S8, S11)
            Pane {
                SplitView.fillWidth: true
                SplitView.minimumWidth: Style.dp(400)
                padding: Style.dp(16)
                background: Rectangle { color: Style.bgPage }

                Label {
                    anchors.centerIn: parent
                    visible: !_lib.hasSel
                    color: Style.fgMuted
                    text: "Select a device or a saved setup."
                }

                ScrollView {
                    id: _detailsScroll
                    objectName: "libraryDetails"
                    anchors.fill: parent
                    visible: _lib.hasSel
                    contentWidth: availableWidth
                    contentHeight: _detailsColumn.implicitHeight
                    // The pane scrolls when its buttons don't fit (gripe 54), and its bar stays
                    // in sight then: the style hides a bar with nothing to scroll.
                    ScrollBar.vertical.policy: ScrollBar.AlwaysOn
                    clip: true

                    ColumnLayout {
                        id: _detailsColumn
                        // Beside the scroll bar, not under it. Every text wraps and the
                        // pairs go under each other in a narrow pane: one line wider than
                        // the pane laid the whole column out too wide (gripe 54).
                        width: _detailsScroll.availableWidth - Style.dp(14)
                        spacing: Style.dp(8)
                        readonly property bool narrow: width < Style.dp(430)

                        Label {
                            text: _lib.details.crumb || ""
                            font.pixelSize: Style.dp(12)
                            color: Style.fgMuted
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Label {
                                id: _nameLabel
                                objectName: "libraryName"
                                visible: !_lib.renaming
                                Layout.fillWidth: true
                                text: _lib.details.name || ""
                                font.pixelSize: Style.dp(20)
                                font.bold: true
                                color: Style.fgStrong
                                elide: Text.ElideRight
                            }
                            RenameField {
                                id: _nameField
                                objectName: "libraryNameField"
                                Layout.fillWidth: true
                                font.pixelSize: Style.dp(18)
                                // A refusal comes back as the model's result
                                // and shows in the message line.
                                onRenamed: (newName) => {
                                    if (_lib.renameKey.length)
                                        _lib.lib.rename(_lib.renameKey, newName)
                                }
                            }
                            ToolButton {
                                objectName: "libraryRenameButton"
                                visible: !_lib.renaming
                                text: ""
                                font.family: Style.iconFont
                                enabled: !_lib.busy
                                ToolTip.visible: hovered
                                ToolTip.text: "Rename (F2)"
                                onClicked: _lib.startRename()
                            }
                        }
                        // Edited in place (S11; no Edit Description…).
                        TextArea {
                            id: _description
                            objectName: "libraryDescription"
                            Layout.fillWidth: true
                            Layout.minimumHeight: Style.dp(60)
                            wrapMode: TextEdit.Wrap
                            placeholderText: "Add a description"
                            // Which item the text is for, and the text as
                            // it was read: a change is kept for that item
                            // even when the selection moves first.
                            property string forKey: ""
                            property string loaded: ""
                            function load() {
                                forKey = _lib.details.key || ""
                                loaded = _lib.details.description || ""
                                text = loaded
                            }
                            function commit() {
                                if (forKey.length && text !== loaded) {
                                    loaded = text
                                    _lib.lib.describe(forKey, text)
                                }
                            }
                            onEditingFinished: commit()
                            Connections {
                                target: _lib.lib
                                function onChanged() {
                                    if ((_lib.details.key || "") !== _description.forKey) {
                                        _description.commit()
                                        _description.load()
                                    } else if (!_description.activeFocus) {
                                        _description.load()
                                    }
                                }
                            }
                            Component.onCompleted: load()
                        }

                        // A device (S8).
                        ColumnLayout {
                            visible: _lib.isDevice
                            Layout.fillWidth: true
                            spacing: Style.dp(4)
                            Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: (_lib.details.stateLabel || "") + " · " + (_lib.details.countText || ""); color: Style.fgSoft }
                            // A built-in input with nothing saved (S6, item 61).
                            Label {
                                objectName: "libraryNothingSaved"
                                visible: text.length > 0
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                text: _lib.details.emptyText || ""
                                color: Style.fgMuted
                            }
                            Label { objectName: "libraryDeviceInputs"; visible: (_lib.details.inputs || "").length > 0; text: "Inputs: " + (_lib.details.inputs || ""); color: Style.fgSoft }
                            Label { objectName: "libraryDeviceSeen"; visible: (_lib.details.lastSeen || "").length > 0; text: "Last seen " + (_lib.details.lastSeen || ""); color: Style.fgSoft }
                        }

                        // A saved setup (S11).
                        ColumnLayout {
                            visible: _lib.isSetup
                            Layout.fillWidth: true
                            spacing: Style.dp(6)
                            Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: _lib.details.kept || ""; font.pixelSize: Style.dp(12); color: Style.fgMuted }
                            Label { text: "Holds"; font.bold: true; color: Style.fgStrong; Layout.topMargin: Style.dp(6) }
                            GridLayout {
                                columns: _detailsColumn.narrow ? 1 : 2
                                columnSpacing: Style.dp(24)
                                rowSpacing: Style.dp(2)
                                Repeater {
                                    model: _lib.details.holdsLabels || []
                                    delegate: Label { required property var modelData; text: "✓ " + modelData; color: Style.fg }
                                }
                            }
                            Repeater {
                                model: _lib.details.bindings || []
                                delegate: Label {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                    text: "✓ " + modelData
                                    color: Style.fg
                                }
                            }
                            Label {
                                visible: text.length > 0
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                text: _lib.details.sends || ""
                                font.pixelSize: Style.dp(12)
                                color: Style.fgSoft
                            }
                            Label {
                                visible: (_lib.details.holds || []).length === 0
                                text: "It holds nothing."
                                color: Style.fgMuted
                            }
                            RowLayout {
                                Layout.topMargin: Style.dp(6)
                                spacing: Style.dp(14)
                                Rectangle {
                                    Layout.preferredWidth: Style.dp(170)
                                    Layout.preferredHeight: Style.dp(150)
                                    Layout.alignment: Qt.AlignTop
                                    color: Style.bgWell
                                    border.color: Style.line
                                    radius: Style.dp(3)
                                    Image {
                                        objectName: "libraryPhoto"
                                        anchors.fill: parent
                                        anchors.margins: Style.dp(4)
                                        visible: (_lib.details.photo || "").length > 0
                                        source: visible ? _lib.lib.fileUrl(_lib.details.photo) : ""
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                    }
                                    Column {
                                        objectName: "libraryPhotoPlaceholder"
                                        anchors.centerIn: parent
                                        visible: (_lib.details.photo || "").length === 0
                                        spacing: Style.dp(6)
                                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: ""; font.family: Style.iconFont; font.pixelSize: Style.dp(34); color: Style.fgMuted }
                                        Label { text: "Background image"; font.pixelSize: Style.dp(11); color: Style.fgMuted }
                                    }
                                }
                                ColumnLayout {
                                    Layout.alignment: Qt.AlignTop
                                    Layout.fillWidth: true
                                    spacing: Style.dp(3)
                                    // "Activity", not "History": Tools › History is the saved-changes window.
                                    Label { text: "Activity"; font.bold: true; color: Style.fgStrong }
                                    Repeater {
                                        model: _lib.details.history || []
                                        delegate: RowLayout {
                                            required property var modelData
                                            spacing: Style.dp(10)
                                            Label { text: modelData.at; font.pixelSize: Style.dp(12); color: Style.fgMuted }
                                            Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: modelData.text; font.pixelSize: Style.dp(12); color: Style.fgSoft }
                                        }
                                    }
                                }
                            }
                        }

                        // The actions (S11).
                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.topMargin: Style.dp(10)
                            spacing: Style.dp(8)
                            Button {
                                visible: _lib.isDevice && !_lib.several
                                objectName: "librarySaveButton"
                                Layout.fillWidth: true
                                text: "Save to Device Library…"
                                enabled: _lib.canSave
                                onClicked: _lib.openSave()
                            }
                            Button {
                                // S6: a built-in input's Restore (its newest saved
                                // setup, or the selected one).
                                visible: _lib.builtIn && !_lib.several
                                objectName: "libraryRestoreButton"
                                Layout.fillWidth: true
                                text: "Restore…"
                                enabled: !_lib.busy && (_lib.isSetup || _lib.details.count > 0)
                                onClicked: _lib.isSetup ? _lib.askRestore() : _lib.askRestoreNewest()
                            }
                            Button {
                                objectName: "libraryCopyButton"
                                // S50: one row only; hidden with several.
                                visible: !_lib.several && !_lib.builtIn
                                Layout.fillWidth: true
                                text: "Copy to Another Stick…"
                                highlighted: true
                                enabled: _lib.canCopy
                                onClicked: _lib.openCopy()
                            }
                            GridLayout {
                                Layout.fillWidth: true
                                columns: _detailsColumn.narrow ? 1 : 2
                                visible: !_lib.several && !_lib.builtIn
                                DisabledReason { target: _swapButton; reason: _lib.swapReason }
                                DisabledReason { target: _outputButton; reason: _lib.outputReason }
                                Button {
                                    id: _swapButton
                                    objectName: "librarySwapButton"
                                    Layout.fillWidth: true
                                    text: "Swap with Another Stick…"
                                    enabled: !_lib.busy && !_lib.several && _lib.deviceConnected
                                    onClicked: _lib.openSwap()
                                }
                                Button {
                                    id: _outputButton
                                    objectName: "libraryOutputButton"
                                    Layout.fillWidth: true
                                    text: "Change vJoy Output…"
                                    enabled: _lib.canOutput
                                    onClicked: _lib.openOutput()
                                }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                Button {
                                    id: _exportButton
                                    objectName: "libraryExportButton"
                                    visible: !_lib.several
                                    Layout.fillWidth: true
                                    text: "Export…"
                                    enabled: !_lib.busy && !_lib.several && (_lib.isSetup || _lib.builtIn)
                                    onClicked: {
                                        if (_lib.isDevice) {
                                            _lib.exportCurrent()
                                            return
                                        }
                                        _lib.exportSaved()
                                    }
                                }
                                DisabledReason {
                                    target: _exportButton
                                    reason: _lib.busy ? _lib.busyReason
                                                      : "Pick one saved setup to export."
                                }
                                DisabledReason { target: _deleteButton; reason: _lib.deleteReason }
                                DangerButton {
                                    id: _deleteButton
                                    objectName: "libraryDeleteButton"
                                    visible: !(_lib.isDevice && _lib.builtIn)
                                    Layout.fillWidth: true
                                    // S15: a device's delete follows its state.
                                    text: _lib.isDevice && !_lib.several
                                          ? (_lib.deviceConnected ? "Delete Saved Setups…" : "Remove from Library…")
                                          : "Delete…"
                                    enabled: _lib.canDelete
                                    onClicked: _lib.askDelete()
                                }
                            }
                        }
                    }
                }
            }
        }

        // The last change's outcome (01 S142); S54's Undo link does what
        // Edit › Undo does.
        MessageLine {
            id: _message
            objectName: "libraryMessage"
            Layout.fillWidth: true
            // The Undo link only while there is something to undo.
            busy: _lib.busy || _lib.undoText.length === 0
        }

        // The status bar (S4).
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: Style.dp(28)
            color: Style.bgWell
            Rectangle { width: parent.width; height: 1; color: Style.line }
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Style.dp(12)
                anchors.rightMargin: Style.dp(12)
                spacing: Style.dp(12)
                BusyIndicator {
                    visible: _lib.busy
                    running: visible
                    Layout.preferredWidth: Style.dp(18)
                    Layout.preferredHeight: Style.dp(18)
                }
                Label {
                    id: _libStatus
                    objectName: "libraryStatus"
                    text: (_lib.busy ? "Working…     " : "") + (_lib.lib ? _lib.lib.statusText : "")
                    font.pixelSize: Style.dp(12)
                    color: Style.fgSoft
                    // Shows in full (devices, setups, autosaves, size): the Undo/Redo
                    // bar and the folder path give way first. Only in a narrow window
                    // does it shorten (to 55% of the row at least).
                    elide: Text.ElideRight
                    Layout.fillWidth: false
                    Layout.maximumWidth: Math.max(0, _lib.width - Style.dp(48))
                }
                // S53a: the last change, or what was just undone, with the
                // shared Undo / Redo pair (01 S143).
                UndoBar {
                    id: _lastChange
                    objectName: "libraryLastChange"
                    // Gives way first: only what the status leaves (the folder path
                    // then takes nothing and shortens to nothing).
                    Layout.maximumWidth: Math.max(0, Math.min(_lib.width / 3,
                        _lib.width - Style.dp(24) - Style.dp(40) - _libStatus.implicitWidth))
                    Layout.minimumWidth: 0
                    // Wide only for its text: else the two buttons were spread apart.
                    Layout.fillWidth: lastChange.length > 0 || undone.length > 0
                    canUndo: !_lib.busy && _lib.undoText.length > 0
                    canRedo: !_lib.busy && _lib.redoText.length > 0
                    undoTip: _lib.undoTitle
                    redoTip: _lib.redoTitle
                    lastChange: _lib.undoTitle.length ? "Last change: " + _lib.undoTitle : ""
                    undone: _lib.justUndid && _lib.redoTitle.length ? "Undone: " + _lib.redoTitle : ""
                    onUndo: _lib.undo()
                    onRedo: _lib.redo()
                }
                // Takes what the status and the last change leave, to the right edge,
                // and shortens its front when that is less than the folder's text.
                Label {
                    objectName: "libraryFolderText"
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    horizontalAlignment: Text.AlignRight
                    elide: Text.ElideLeft
                    text: _lib.lib && _lib.lib.folderText.length ? "Library folder: " + _lib.lib.folderText : ""
                    font.pixelSize: Style.dp(12)
                    color: Style.fgMuted
                }
            }
        }
    }

    // | Dialogs

    DialogLibraryCopy { id: _copyDlg; lib: _lib.lib }
    DialogLibrarySwap { id: _swapDlg; lib: _lib.lib }
    DialogLibraryOutput { id: _outputDlg; lib: _lib.lib }
    DialogLibrarySettings { id: _settingsDlg; lib: _lib.lib }
    DialogLibraryTidy { id: _tidyDlg; lib: _lib.lib }

    // S48: Restore asks first (not a delete: the shared red question is
    // for deletes, 01 S140).
    Dialog {
        id: _restoreDlg
        objectName: "libraryRestoreDialog"
        property string body: ""
        property var go: null
        anchors.centerIn: Overlay.overlay
        width: Math.min(_lib.width - Style.dp(40), Style.dp(520))
        modal: true
        function ask(heading, text, run) {
            title = heading
            body = text
            go = run
            open()
        }
        Label { width: parent.width; wrapMode: Text.Wrap; text: _restoreDlg.body }
        footer: DialogButtonBox {
            Button { text: "Cancel"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
            Button {
                objectName: "libraryRestoreDialogGo"
                text: "Restore"
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
        }
        onAccepted: {
            var run = go
            go = null
            if (typeof run === "function")
                run()
        }
    }

    // S12: Save to Device Library…: the module file now, and one saved
    // setup per ticked profile.
    Dialog {
        id: _saveDlg
        objectName: "librarySaveDialog"
        title: "Save to Device Library"
        anchors.centerIn: Overlay.overlay
        width: Math.min(_lib.width - Style.dp(40), Style.dp(560))
        modal: true
        property string key: ""
        property string deviceName: ""
        property bool hasModule: false
        property var profiles: []
        property int ticket: 0
        function openFor(d) {
            key = d.deviceKey
            deviceName = d.kind === "setup" ? d.deviceName : d.name
            hasModule = (d.module || "").length > 0
            profiles = []
            skippedNotes = []
            // The open profile always, ticked (S12, as Copy: D-10-PROFILES).
            ticket = _lib.lib.profilesUsing([d.guid || ""], true)
            open()
        }
        // Ticks change the list in place: counted on each toggle.
        property bool anyTicked: false
        property var skippedNotes: []
        function recount() { anyTicked = profiles.some(p => p.checked) }
        function ticked() {
            var out = []
            // The open profile that was never saved has path "" (S33).
            for (var i = 0; i < profiles.length; i++)
                if (profiles[i].checked && (profiles[i].path.length || profiles[i].open))
                    out.push(profiles[i].path)
            return out
        }
        Connections {
            target: _lib.lib
            function onResult(res) {
                if (res.op !== "profiles" || res.ticket !== _saveDlg.ticket)
                    return
                var list = []
                var skipped = []
                for (var i = 0; i < (res.profiles || []).length; i++) {
                    var p = res.profiles[i]
                    // A profile that can't be read can't be saved from: not offered, but named (10 S34).
                    if ((p.problem || "").length > 0) {
                        skipped.push(p.name + " can't be read, so it stays as it is.")
                        continue
                    }
                    list.push({ name: p.name, path: p.path, open: p.open, checked: p.open === true })
                }
                _saveDlg.skippedNotes = skipped
                _saveDlg.profiles = list
                _saveDlg.recount()
            }
        }
        ColumnLayout {
            width: parent.width
            spacing: Style.dp(6)
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: _saveDlg.hasModule
                      ? "Saves " + _saveDlg.deviceName + "'s module file now, plus its bindings from each profile you tick. You get one saved setup per profile, named after the profile."
                      : "Saves " + _saveDlg.deviceName + "'s bindings from each profile you tick. You get one saved setup per profile, named after the profile. It has no module file here."
            }
            Repeater {
                model: _saveDlg.profiles
                delegate: CheckBox {
                    required property var modelData
                    required property int index
                    text: modelData.name + (modelData.open ? "  (open)" : "")
                    checked: modelData.checked
                    onToggled: { _saveDlg.profiles[index].checked = checked; _saveDlg.recount() }
                }
            }
            Repeater {
                model: _saveDlg.skippedNotes
                delegate: Label {
                    required property string modelData
                    objectName: "librarySaveSkipped"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: modelData
                    color: Style.warn
                    font.pixelSize: Style.dp(12)
                }
            }
            Label {
                visible: _saveDlg.profiles.length === 0
                text: _saveDlg.hasModule ? "None of your profiles use this device yet, so only the module file is saved."
                                         : "None of your profiles use this device yet, so there's nothing to save."
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
            }
        }
        footer: DialogButtonBox {
            Button { text: "Cancel"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
            Button {
                objectName: "librarySaveDialogSave"
                text: "Save"
                // Something to keep: the module file, or a ticked profile.
                enabled: !_lib.busy && (_saveDlg.hasModule || _saveDlg.anyTicked)
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
        }
        onAccepted: _lib.lib.saveToLibrary(key, ticked())
    }
}
