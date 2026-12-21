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
// known and its configurations, with a details pane whose place the pages
// (Save, Import, Make Active, Copy...) take (S77). Its model (context
// property deviceLibrary) is the only thing it talks to.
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
    // The shared Rename box is open (01 S135).
    readonly property bool renaming: _details.renaming

    ToolWindowMemory {
        host: _lib
        name: "device-library"
        defaultWidth: Style.fitWidth(Style.dp(1180), Screen)
        defaultHeight: Style.fitHeight(Style.dp(720), Screen)
    }

    // Esc: out of the larger map, then back from a page, then the window closes (S77).
    EscapeCloses { host: _lib; enabled: !_lib.pageOpen && !_details.large }
    Shortcut {
        sequences: [StandardKey.Cancel]
        enabled: _lib.pageOpen || _details.large
        onActivated: {
            if (_lib.pageOpen)
                _lib.leavePage()
            else
                _details.wantsLarge = false
        }
    }
    // program.exit asks this (13 S61): a page with edits not yet sent asks before closing.
    function hasUnsavedWork() { return pageOpen && page.dirty && !_sent }

    onClosing: (close) => {
        if (!pageOpen || !page.dirty || _sent) {
            Commands.closeWindow(_actions)
            return
        }
        close.accepted = false
        leaveThen(function() { _lib.close() })
    }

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

    Component.onCompleted: {
        _declare()
        if (lib)
            lib.refresh()
    }
    Component.onDestruction: Commands.closeWindow(_actions)

    // | The window's actions (13 S118-S127): one list for the menu items, the buttons,
    // the rows and the control API; a control's click runs its action. Ids: library.<verb>.
    property string _actions: ""
    // Runs one of the window's own actions (what a click does).
    function act(id, args) { return Commands.runOwn(_actions, id, args || ({})) }
    // The shown name of a device or configuration row (a fold line has none).
    function _nameOf(r) { return String(r.title || r.label || r.name || "") }
    function _rowNames() {
        var names = []
        var rows = lib ? lib.rows : []
        for (var i = 0; i < rows.length; i++)
            if (rows[i].kind !== "fold" && _nameOf(rows[i]).length)
                names.push(_nameOf(rows[i]))
        return names
    }
    // The row's key for a shown name (no case) or a key; "" none, "?" several.
    function _keyOfRow(name) {
        var want = String(name || "").toLowerCase()
        var found = ""
        var rows = lib ? lib.rows : []
        for (var i = 0; i < rows.length; i++) {
            var r = rows[i]
            if (String(r.key).toLowerCase() === want)
                return String(r.key)
            if (r.kind === "fold")
                continue
            if (_nameOf(r).toLowerCase() === want)
                found = found.length ? "?" : String(r.key)
        }
        return found
    }
    // Selects the row an action names (S124); an error answer when it can't.
    function _useRow(args) {
        if (!args || args.row === undefined || args.row === "")
            return null
        var key = _keyOfRow(args.row)
        if (key === "")
            return { error: "No row called '" + args.row + "'.", code: "not_found" }
        if (key === "?")
            return { error: "More than one row is called '" + args.row + "'; give its key.", code: "bad_args" }
        if (picked.length !== 1 || picked[0] !== key)
            lib.select(key)
        return null
    }
    // An action on the selected row, or on the row it names.
    function _rowAction(id, text, rule, why, fn, extra) {
        var spec = {
            id: id, text: text,
            args: [{ name: "row", type: "string", required: false,
                     about: "The row's shown name; without it the selected row is used.",
                     choices: _rowNames }],
            enabled: function(a) { return a && a.row ? !busy : rule() },
            reason: function(a) { return busy ? busyReason : why },
            run: function(a) {
                var bad = _useRow(a)
                if (bad)
                    return bad
                fn()
                return {}
            }
        }
        for (var k in (extra || {}))
            spec[k] = extra[k]
        return spec
    }
    function _plain(id, text, rule, why, fn, extra) {
        var spec = { id: id, text: text, args: [], enabled: rule, reason: function() { return busy ? busyReason : why },
                     run: function() { fn(); return {} } }
        for (var k in (extra || {}))
            spec[k] = extra[k]
        return spec
    }
    // An action of the open page: it needs page[fn]; run returns what that gives ({} or {error, code}).
    function _pageSet(id, text, fn, args, rule, why, run) {
        return { id: id, text: text, args: args,
                 enabled: function() { return pageOpen && typeof page[fn] === "function" && rule() },
                 reason: function() { return !pageOpen ? "No page is open." : typeof page[fn] !== "function" ? "This page has no such box." : why },
                 run: function(a) { var r = run(a); return r && r.error ? r : {} } }
    }
    function _pageField(id, text, which) {
        return _pageSet(id, text, "setField",
                        [{ name: "text", type: "string", required: true, about: "The new text." }],
                        function() { return page.hasField(which) }, "This page has no such box.",
                        function(a) { return page.setField(which, String(a.text)) })
    }
    function _filterAction(id, text, key) {
        return _plain(id, text, function() { return true }, "", function() { lib.setFilter(key, !(lib.filters[key] === true)) },
                      { checked: function() { return lib ? lib.filters[key] === true : true } })
    }
    function _tabAction(name, text) {
        return _plain("library.tab." + name, text,
                      function() { return hasSel && !pageOpen && !several && (name !== "compare" || _details.canCompare) },
                      name === "compare" ? "Select a device or configuration that can be compared." : sel1,
                      function() { _details.tab = name }, { checked: function() { return _details.tab === name } })
    }
    readonly property string sel1: "Select one device or configuration first."
    // The action a card link runs (LibraryCard): the Compare tab or one of the buttons.
    function linkAction(what) { return what === "compare" ? "library.tab.compare" : (_buttonActions[what] || "") }
    function _declare() {
        _actions = Commands.openWindow(_lib, "library")
        var sel = "Select a device or configuration first."
        var one = "Select one device or configuration first."
        Commands.defineActions(_actions, [
            { id: "library.select", text: "Select", args: [{ name: "row", type: "string", required: true,
                about: "The row's shown name or key.", choices: _rowNames }],
              enabled: function() { return !busy && !pageOpen }, reason: function() { return busy ? busyReason : "Leave the page first." },
              run: function(a) {
                  var key = _keyOfRow(a.row)
                  if (key === "") return { error: "No row called '" + a.row + "'.", code: "not_found" }
                  if (key === "?") return { error: "More than one row is called '" + a.row + "'.", code: "bad_args" }
                  leaveThen(function() { lib.pick(key, "") })
                  return {}
              } },
            { id: "library.toggle", text: "Open or close", args: [{ name: "row", type: "string", required: true,
                about: "The device's or fold line's shown name or key.", choices: _rowNames }],
              enabled: function() { return true }, reason: function() { return "" },
              run: function(a) {
                  var key = _keyOfRow(a.row)
                  if (key === "") return { error: "No row called '" + a.row + "'.", code: "not_found" }
                  if (key === "?") return { error: "More than one row is called '" + a.row + "'.", code: "bad_args" }
                  lib.toggleOpen(key)
                  return {}
              } },
            _plain("library.import", "Import Device…", function() { return !busy }, "", function() { _importFile.open() }),
            _rowAction("library.export", "Export…", function() { return canExport }, one, exportNow),
            _plain("library.openFolder", "Open Library Folder", function() { return !!lib && lib.folderText.length > 0 },
                   "The Library has no folder yet.", function() { Qt.openUrlExternally(lib.fileUrl(lib.folderText)) }),
            _plain("library.close", "Close", function() { return true }, "", function() { _lib.close() }),
            _plain("library.undo", "Undo", function() { return free && undoText.length > 0 }, "Nothing to undo.", undo),
            _plain("library.redo", "Redo", function() { return free && redoText.length > 0 }, "Nothing to redo.", redo),
            _rowAction("library.rename", "Rename…", function() { return hasSel && free && !several }, one, startRename),
            _rowAction("library.resetName", "Reset Name", function() { return hasSel && free && !several && !isSetup && details.renamed === true },
                       "Select a device that has your own name.", resetName),
            _rowAction("library.delete", "Delete…", function() { return canDelete }, sel, askDelete,
                       { destructive: true, undoable: true }),
            _plain("library.tidy", "Tidy Library…", function() { return !busy }, "", function() { openPage("tidy", null) }),
            _rowAction("library.save", "Save Configuration to Library…", function() { return canSave }, one, openSave),
            _rowAction("library.makeActive", "Make Active",
                       function() { return !busy && isSetup && !isActive && !several && stickHere },
                       "Select a saved configuration for a connected stick first.", openMakeActive),
            _rowAction("library.editBindings", "Edit Bindings…", function() { return !busy && !several && stickHere },
                       "Select a connected device first.", editBindings),
            _rowAction("library.copy", "Copy to Another Stick…", function() { return canCopy }, one, openCopy),
            _rowAction("library.swap", "Swap with Another Stick…", function() { return canSwap }, "Select a connected stick first.", openSwap),
            _rowAction("library.output", "Change vJoy Output…", function() { return canOutput }, one, openOutput),
            _rowAction("library.clearSetup", "Clear Setup…", function() { return free && hasSel && isDevice }, "Select a device first.",
                       askClearSetup, { destructive: true, undoable: true }),
            _filterAction("library.filter.connected", "Connected", "connected"),
            _filterAction("library.filter.notConnected", "Not connected", "not_connected"),
            _filterAction("library.filter.deleted", "Deleted", "deleted"),
            _plain("library.expandAll", "Expand All", function() { return true }, "", function() { lib.setAllOpen(true) }),
            _plain("library.collapseAll", "Collapse All", function() { return true }, "", function() { lib.setAllOpen(false) }),
            _plain("library.search", "Search…", function() { return true }, "", function() { _search.focusField() }),
            _plain("library.settings", "Device Library Settings…", function() { return !busy }, "", function() { openPage("settings", null) }),
            _plain("library.help", "Help", function() { return true }, "", openGuide),
            _tabAction("overview", "Overview"), _tabAction("bindings", "Bindings"),
            _tabAction("map", "Device Map"), _tabAction("compare", "Compare"),
            _plain("library.map.larger", "Open Larger", function() { return hasSel && !pageOpen }, "Select a device first.",
                   function() { _details.wantsLarge = !_details.wantsLarge }, { checked: function() { return _details.wantsLarge } }),
            _plain("library.profiles.tickAll", "Tick All",
                   function() { return pageOpen && typeof page.profilesTickAll === "function" },
                   "This page has no list of profiles.", function() { page.profilesTickAll() }),
            _plain("library.page.accept", "OK", function() { return pageOpen && page.mainEnabled && !busy }, "Nothing to accept.", acceptPage),
            _plain("library.page.cancel", "Cancel", function() { return pageOpen }, "No page is open.", leavePage),
            _plain("library.page.back", "Back", function() { return pageOpen }, "No page is open.", leavePage),
            // The open page's own boxes and ticks (to-do 216): each asks the page, which does what
            // its control does.
            _pageField("library.page.name", "Name", "name"),
            _pageField("library.page.description", "Description", "description"),
            _pageField("library.page.madeBy", "Made by", "madeBy"),
            _pageSet("library.page.edits", "What to do with your edits", "setEdits",
                     [{ name: "value", type: "choice", required: true, about: "What to do with the edits made since the configuration was saved.",
                        choices: ["new", "replace", "drop"] }],
                     function() { return page.edited !== null }, "The active configuration has no edits.",
                     function(a) { return page.setEdits(a.value) }),
            _pageSet("library.page.target", "To", "setTarget",
                     [{ name: "value", type: "choice", required: true, about: "The stick, as the box shows it.",
                        choices: function() { return pageOpen && typeof page.targetNames === "function" ? page.targetNames() : [] } }],
                     function() { return true }, "",
                     function(a) { return page.setTarget(a.value) }),
            _pageSet("library.page.part", "What to copy or swap", "setPart",
                     [{ name: "part", type: "choice", required: true, about: "The part, as its tick shows it.",
                        choices: function() { return lib ? lib.partList.map(function(p) { return p.label }) : [] } },
                      { name: "checked", type: "bool", required: true, about: "Ticked or not." }],
                     function() { return true }, "",
                     function(a) {
                         var m = Commands.matchRow(lib.partList, a.part, function(p) { return p.label }, function(p) { return p.key })
                         return page.setPart(m.key, a.checked === true)
                     }),
            _pageSet("library.page.mode", "Mode", "setMode",
                     [{ name: "mode", type: "choice", required: true, about: "The mode's name.",
                        choices: function() { return pageOpen && typeof page.modeNames === "function" ? page.modeNames() : [] } },
                      { name: "checked", type: "bool", required: true, about: "Ticked or not." }],
                     function() { return true }, "",
                     function(a) { return page.setMode(a.mode, a.checked === true) }),
            _pageSet("library.page.profile", "Profile", "setProfile",
                     [{ name: "profile", type: "choice", required: true, about: "The profile's shown name.",
                        choices: function() { return pageOpen && typeof page.profileNames === "function" ? page.profileNames() : [] } },
                      { name: "checked", type: "bool", required: true, about: "Ticked or not." }],
                     function() { return true }, "",
                     function(a) { return page.setProfile(a.profile, a.checked === true) }),
            _pageSet("library.page.create", "Create the missing Logical Device inputs", "setCreate",
                     [{ name: "checked", type: "bool", required: true, about: "Ticked or not." }],
                     function() { return page.createShown() }, "Nothing is missing.",
                     function(a) { return page.setCreate(a.checked === true) }),
            _pageSet("library.page.swapOther", "Swap with the other stick too", "setSwapOther",
                     [{ name: "checked", type: "bool", required: true, about: "Ticked or not." }],
                     function() { return page.swapOtherShown() }, "No other stick is affected.",
                     function(a) { return page.setSwapOther(a.checked === true) }),
            _pageSet("library.page.item", "Item to tidy", "setItem",
                     [{ name: "item", type: "choice", required: true, about: "The line, as it is shown.",
                        choices: function() { return pageOpen && typeof page.itemNames === "function" ? page.itemNames() : [] } },
                      { name: "checked", type: "bool", required: true, about: "Ticked or not." }],
                     function() { return true }, "",
                     function(a) { return page.setItem(a.item, a.checked === true) }),
            _plain("library.compare.onlyDifferent", "Only what's different",
                   function() { return hasSel && !pageOpen && !several && _details.tab === "compare" }, "Open the Compare tab first.",
                   function() {}, { args: [{ name: "checked", type: "bool", required: true, about: "Ticked or not." }],
                                    run: function(a) { _details.setOnlyDifferent(a.checked === true); return {} } }),
            _plain("library.bindings.find", "Find an input or action",
                   function() { return hasSel && !pageOpen && !several && _details.tab === "bindings" }, "Open the Bindings tab first.",
                   function() {}, { args: [{ name: "text", type: "string", required: true, about: "What to find; empty clears it." }],
                                    run: function(a) { _details.setFind(String(a.text)); return {} } }),
            // The row menu's own items (S43-S50).
            _rowAction("library.editDescription", "Edit Description", function() { return hasSel && free && !several }, one,
                       function() { _details.editDescription() }),
            _rowAction("library.remove", "Remove from Library…",
                       function() { return free && hasSel && isDevice && !builtIn && !deviceConnected && !several },
                       "Select a device that isn't plugged in.", askRemove, { destructive: true, undoable: true }),
            _rowAction("library.deleteConfigurations", "Delete Configurations…",
                       function() { return free && hasSel && isDevice && deviceConnected && !several && _kept(details.key).length > 0 },
                       "Select a connected device that has saved configurations.", askDeleteSetups,
                       { destructive: true, undoable: true }),
            _rowAction("library.showInHistory", "Show in History", function() { return hasSel && !several }, one,
                       function() { toMain("history", isSetup ? details.deviceKey : details.key) }),
            _rowAction("library.moduleSetup.open", "Open Module Setup…", function() { return hasSel && !several && isDevice && stickHere },
                       "Select a connected device first.", function() { toMain("moduleSetup", details.key) }),
            _rowAction("library.deviceMap.open", "Open Device Mapping Editor",
                       function() { return hasSel && !several && isDevice && stickHere },
                       "Select a connected device first.", function() { toMain("deviceMappingEditor", details.key) }),
            _rowAction("library.showOnHome", "Show on Home", function() { return hasSel && !several && isDevice && stickHere },
                       "Select a connected device first.", function() { toMain("home", details.key) })
        ])
    }
    // The detail buttons' ids (LibraryButtons) and the actions they run.
    readonly property var _buttonActions: ({
        "save": "library.save", "active": "library.makeActive", "editBindings": "library.editBindings",
        "copy": "library.copy", "export": "library.export", "swap": "library.swap", "output": "library.output",
        "clear": "library.clearSetup", "delete": "library.delete", "remove": "library.delete",
        "main": "library.page.accept", "cancel": "library.page.cancel"
    })
    function runButton(id) { act(_buttonActions[id]) }
    onActiveChanged: if (active && lib && !busy) lib.refresh()

    // Opens on a device and, for the card menu items, its page (S2).
    function openOn(deviceName, guid, action) {
        if (!lib)
            return
        // Opened from the menu again: an open page stays.
        if (pageOpen && !deviceName.length && !guid.length)
            return
        leaveThen(function() { _openOn(deviceName, guid, action) })
    }
    function _openOn(deviceName, guid, action) {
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
        else if (action === "save") {
            if (canSave)
                openSave()
            else
                showMessage(saveReason, true)
        }
    }

    // | Pages (S77): one at a time, in the details' place

    property string pageKey: ""
    readonly property bool pageOpen: pageKey.length > 0
    readonly property var page: _pages[pageKey] || null
    readonly property var _pages: ({
        "save": _savePage, "import": _importPage, "active": _activePage, "copy": _copyPage,
        "swap": _swapPage, "output": _outputPage, "tidy": _tidyPage, "settings": _settingsPage
    })
    // The page's change was asked for; its result closes the page.
    property bool _sent: false
    // Edit Bindings on a configuration that isn't active: the device whose bindings open once
    // it is (S80).
    property string _editAfter: ""

    function openPage(name, d, editAfter) {
        leaveThen(function() {
            // Open before it reads: a file refused at once closes it again.
            _editAfter = editAfter || ""
            pageKey = name
            _pages[name].openFor(d)
        })
    }
    function closePage() {
        pageKey = ""
        _sent = false
        _editAfter = ""
    }
    function leavePage() { leaveThen(function() {}) }
    // Leaves the open page, asking first when something was typed or changed, then runs.
    function leaveThen(run) {
        if (pageOpen && page.dirty && !_sent) {
            Confirm.ask(_lib, {
                title: "Leave this page?",
                text: "What you typed or chose here isn't saved.",
                note: "Nothing in the Device Library changes.",
                action: "Leave Page",
                cancelText: "Stay",
                onAccept: function() { _lib.closePage(); run() }
            })
            return
        }
        if (pageOpen)
            closePage()
        run()
    }
    function acceptPage() {
        if (!pageOpen || !page.mainEnabled || busy)
            return
        _sent = true
        page.accept()
    }
    // The page's own change came back: done, it closes; failed, it stays.
    function _pageResult(op, ok) {
        if (!_sent || op !== (pageKey === "active" ? "makeActive" : pageKey))
            return
        _sent = false
        if (!ok)
            return
        var key = _editAfter
        closePage()
        if (key.length)
            Qt.callLater(function() { _lib.toMain("editBindings", key) })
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
        Confirm.ask(_lib, {
            title: title,
            text: text,
            undoable: true,
            note: "You can restore it from Tools › History.",
            action: action,
            onAccept: run
        })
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
    function _stepTitle(text, word) {
        return text.indexOf(word + " ") === 0 ? text.slice(word.length + 1)
            : (text === word ? "" : text)
    }
    function undo() {
        if (lib && free && undoText.length) {
            justUndid = true
            lib.undo()
        }
    }
    function redo() {
        if (lib && free && redoText.length) {
            justUndid = false
            lib.redo()
        }
    }
    function _undoHeader() {
        return [
            { label: "Undo", enabled: free && undoText.length > 0, actionId: "library.undo",
              run: function() { _lib.act("library.undo") } },
            { label: "Redo", enabled: free && redoText.length > 0, actionId: "library.redo",
              run: function() { _lib.act("library.redo") } }
        ]
    }

    // A text box with the focus keeps its own keys (Delete, Ctrl+Z).
    function _typing() {
        var f = activeFocusItem
        return !!f && ("cursorPosition" in f)
    }

    // S55: Delete… on a configuration, Remove from Library… on a device not
    // plugged in; nothing on a plugged-in stick or a built-in input.
    function deleteKey() {
        if (_typing() || Confirm.isOpen(_lib) || renaming || !canDelete)
            return
        if (isDevice && !several && (deviceConnected || builtIn))
            return
        askDelete()
    }

    // What each change says when it is done.
    readonly property var doneText: ({
        "copy": "Copied. The program kept an autosaved configuration of the stick first, and Edit › Undo puts it back.",
        "swap": "Swapped. The program kept an autosaved configuration of each stick first, and Edit › Undo puts them back.",
        "output": "The vJoy output changed. Edit › Undo puts it back.",
        "undo": "Undone.",
        "redo": "Redone.",
        "import": "The configuration is in the Device Library. Your stick doesn't change until you choose Make Active.",
        "export": "The configuration was exported.",
        "delete": "Deleted.",
        "tidy": "The Library was tidied.",
        "save": "The configuration is saved in the Device Library.",
        "settings": "Device Library Settings saved.",
        "remove": "Removed from the Library.",
        "deleteSetups": "The configurations were deleted. The stick keeps its settings.",
        "deleteMany": "Deleted.",
        "resetName": "The name is back to the device's own name. Edit › Undo puts your name back.",
        "makeActive": "It's the active configuration now. Edit › Undo puts everything back.",
        "exportCurrent": "The device's settings were exported."
    })
    // Answers to questions, not changes: whoever asked reads them.
    readonly property var _reads: ["profiles", "contents", "mapDoc", "compare", "lookAtFile"]

    Connections {
        target: _lib.lib
        function onResult(res) {
            var op = res.op
            // A file of another kind is refused before it is read, with no ticket for the page.
            var refused = op === "lookAtFile" && res.ok !== true && res.ticket === undefined
            if (refused)
                _lib.closePage()
            else if (_lib._reads.indexOf(op) >= 0 || op.indexOf("plan") === 0)
                return
            _lib._pageResult(op, res.ok === true)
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
    // S6: an internal input (Keyboard, OSC, the Logical Device) has no Copy, Swap, Change vJoy
    // Output or Remove.
    readonly property bool builtIn: hasSel && details.builtIn === true
    // Nothing runs and no page is open: what changes the Library at once can be used.
    readonly property bool free: !busy && !pageOpen
    readonly property bool isAutosave: isSetup && details.autosave === true
    readonly property bool isActive: isSetup && details.active === true
    // Its own stick is here: plugged in, or a module file (S48, D-OFFLINE-EDIT).
    readonly property bool stickHere: hasSel && (details.connected === true || builtIn
        || (details.module || "").length > 0)
    // Copy takes a configuration, or a device's current settings (S22): on a
    // device with none here (deleted, from a device file), its newest configuration.
    readonly property bool canCopy: !busy && hasSel && !several && !builtIn
        && (isSetup || details.hasCurrent === true || details.count > 0)
    // S75: what the device has now (a module file, or plugged in: its bindings); an
    // autosaved configuration is kept for good.
    readonly property bool canSave: !busy && hasSel && !several
        && (isAutosave || details.hasCurrent === true)
    readonly property bool canExport: !busy && hasSel && !several
        && (isSetup || details.hasCurrent === true)
    readonly property bool canSwap: !busy && !several && deviceConnected && !builtIn
    // S30: any stick with an id, plugged in or not.
    readonly property bool canOutput: !busy && hasSel && !several && !builtIn && (details.guid || "").length > 0
    // S15: a configuration; a device not connected (Remove from Library); a
    // connected one's configurations (Delete Configurations). S50: several.
    readonly property var picked: lib ? lib.selectedKeys : []
    readonly property bool several: picked.length > 1
    readonly property bool canDelete: free && hasSel && !(isDevice && builtIn)
        && (several ? manyAction().length > 0
                    : (isSetup || !deviceConnected || _kept(details.key).length > 0))

    // Why Swap, Change vJoy Output and Delete can't be used now (01 S206).
    readonly property string busyReason: "Wait until the Library finishes."
    readonly property string swapReason: busy ? busyReason
        : !hasSel ? "Pick a device first."
        : "You can only swap a stick that's plugged in."
    readonly property string outputReason: busy ? busyReason
        : "Pick a device or one of its configurations first."
    readonly property string deleteReason: busy ? busyReason
        : !hasSel ? "Pick a device or a configuration first."
        : several ? "Remove from Library only works on devices that aren't plugged in."
        : "This device has no configurations to delete."
    readonly property string saveReason: busy ? busyReason
        : "There's nothing to save yet. Set the device up first."
    readonly property string exportReason: busy ? busyReason
        : "There's nothing to export yet. Set the device up first."
    readonly property string copyReason: busy ? busyReason
        : "This device has nothing to copy yet."
    // A device file's stick that isn't here (S70).
    readonly property string stickReason: busy ? busyReason
        : "This stick isn't on this PC. Use Copy to Another Stick instead."

    // The details' buttons (S80).
    readonly property var detailButtons: {
        if (!hasSel)
            return []
        if (several) {
            var remove = manyAction() !== "delete"
            return [{ id: remove ? "remove" : "delete", text: remove ? "Remove from Library…" : "Delete…",
                      kind: "danger", enabled: canDelete, tip: deleteReason }]
        }
        var save = { id: "save", text: "Save Configuration to Library…", kind: isAutosave && !isActive ? "plain" : "main",
                     enabled: canSave, tip: saveReason }
        var edit = { id: "editBindings", text: "Edit Bindings…", kind: "plain", enabled: !busy && stickHere, tip: stickReason }
        var copy = { id: "copy", text: "Copy to Another Stick…", kind: "plain", enabled: canCopy, tip: copyReason }
        var exporting = { id: "export", text: "Export…", kind: "plain", enabled: canExport, tip: exportReason }
        var activate = { id: "active", text: "Make Active", kind: "main", enabled: !busy && stickHere, tip: stickReason }
        var red = isSetup ? { id: "delete", text: "Delete…", kind: "danger", enabled: canDelete, tip: deleteReason }
            : deviceConnected ? { id: "clear", text: "Clear Setup…", kind: "danger", enabled: free, tip: busyReason }
            : { id: "remove", text: "Remove from Library…", kind: "danger", enabled: canDelete, tip: deleteReason }
        if (isAutosave)
            return isActive ? [save, edit, exporting, red] : [activate, edit, save, exporting, red]
        if (builtIn)
            return isDevice ? [save, edit, exporting] : [isActive ? save : activate, edit, exporting, red]
        return [isDevice || isActive ? save : activate, edit, copy, exporting, red]
    }
    readonly property var detailMore: {
        if (!hasSel || several || builtIn || isAutosave)
            return []
        var output = { id: "output", text: "Change vJoy Output…", enabled: canOutput, tip: outputReason }
        return isSetup ? [output]
            : [{ id: "swap", text: "Swap with Another Stick…", enabled: canSwap, tip: swapReason }, output]
    }
    readonly property var _buttonRuns: ({
        "save": openSave, "active": openMakeActive, "editBindings": editBindings, "copy": openCopy,
        "export": exportNow, "swap": openSwap, "output": openOutput, "clear": askClearSetup,
        "delete": askDelete, "remove": askDelete
    })

    function openCopy() {
        // The question first: staying on a page keeps the selection.
        if (hasSel)
            leaveThen(_openCopy)
    }
    function _openCopy() {
        if (isDevice && details.hasCurrent !== true) {
            var newest = lib.newestSetup(details.key)
            if (!newest.length) {
                showMessage(details.name + " has nothing to copy. It isn't set up here and has no configuration.", true)
                return
            }
            lib.select(newest)
        }
        openPage("copy", details)
    }
    function openSwap() { if (hasSel) openPage("swap", details) }
    function openOutput() { if (hasSel) openPage("output", details) }
    // An autosaved configuration is kept as it is; anything else saves what its device has now.
    function openSave() {
        if (!hasSel)
            return
        openPage("save", isDevice || isAutosave ? details
            : { kind: "device", key: details.deviceKey, deviceKey: details.deviceKey,
                name: details.deviceName, guid: details.guid, module: details.module })
    }
    function openMakeActive() { if (isSetup) openPage("active", details) }
    function openImport(url) { openPage("import", { url: String(url) }) }
    function editBindings() {
        if (!hasSel)
            return
        if (isDevice || isActive)
            toMain("editBindings", details.deviceKey)
        else
            openPage("active", details, details.deviceKey)
    }
    // F2 / Rename…: the shared Rename box (01 S135) on the selected item;
    // what it saves goes to that item (10 S7: a device's Home card too).
    function startRename() {
        if (!hasSel || !free || several || renaming)
            return
        _details.startRename()
    }
    // Reset Name (10 S68): takes the user's name off the selected device, no
    // question first (History can restore it).
    function resetName() {
        if (!hasSel || !free || several || isSetup || details.renamed !== true)
            return
        _lib.lib.resetName(details.key)
    }
    // Edit › Delete… and the details' Delete…: what S15 gives the
    // selection (on a connected device, its configurations).
    function askDelete() {
        if (!canDelete)
            return
        if (several)
            askMany()
        else if (isSetup) {
            var key = details.key
            askConfirm("Delete the configuration “" + (details.title || details.name) + "”?",
                       "The Device Library no longer keeps it."
                       + (isActive ? " The stick keeps its settings." : ""),
                       "Delete Configuration", function() { _lib.lib.deleteItem(key) })
        }
        else if (!deviceConnected)
            askRemove()
        else
            askDeleteSetups()
    }

    // | Deleting by the device's state (S15, S47): each asks first and
    // names what goes.

    // What the Library keeps of a device: "3 configurations and 2 autosaved configurations",
    // "" for nothing.
    function _kept(key) {
        var all = lib ? lib.configurationsOf(key) : []
        var autosaved = 0
        for (var i = 0; i < all.length; i++)
            if (all[i].autosave === true)
                autosaved += 1
        var own = all.length - autosaved
        var out = []
        if (own)
            out.push(own === 1 ? "1 configuration" : own + " configurations")
        if (autosaved)
            out.push(autosaved === 1 ? "1 autosaved configuration" : autosaved + " autosaved configurations")
        return out.join(" and ")
    }

    // A not connected device: it and all its configurations, and its module
    // file here first, as Home's Delete Device does (autosave first,
    // refused while the profile runs).
    function askRemove() {
        var key = details.key
        var plan = lib.removalPlan(key)
        var kept = _kept(key)
        var heading = "Remove " + details.name
            + (kept.length ? " and its " + kept : "")
            + " from the Library?"
        // Delete Device's autosave goes too; History keeps it all (S51).
        var body = plan.module_file ? "Its folder here (settings, map, images) is removed too." : ""
        askConfirm(heading, body, "Remove from Library", function() { _lib.runRemove([key]) })
    }

    // A connected device: Clear Setup is Home's Delete Device for it.
    function askClearSetup() {
        var key = details.key
        askConfirm("Clear the setup of " + details.name + "?",
                   "This works like Delete Device on Home. The program first keeps an autosaved configuration, "
                   + "then removes the module file and its bindings. The stick stays plugged in, "
                   + "with no setup.",
                   "Clear Setup", function() { _lib.runClearSetup(key) })
    }

    function askDeleteSetups() {
        var key = details.key
        askConfirm("Delete " + details.name + "'s " + _kept(key) + "?",
                   "The Device Library no longer keeps them. The stick keeps its settings.",
                   "Delete Configurations", function() { _lib.lib.deleteSavedSetups(key) })
    }

    // S50: what Delete… / Remove from Library… does to several rows ("" when
    // neither applies: devices that are connected).
    function manyAction() {
        if (!lib || picked.length < 2)
            return ""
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
    // A device's icon when it has no picture.
    function _glyphOf(row) { return row && row.icon === "keyboard" ? "\uF451" : "\uF448" }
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
        var files = 0
        for (var i = 0; i < keys.length; i++) {
            var row = _rowOf(keys[i])
            if (!row)
                continue
            var kept = what === "remove" ? _kept(keys[i]) : ""
            if (what === "remove" && lib.removalPlan(keys[i]).module_file)
                files += 1
            lines.push("•  " + (row.title || row.label || row.name) + (kept.length ? "  (" + kept + ")" : ""))
        }
        if (what === "delete")
            askConfirm("Delete these " + keys.length + " configurations?",
                       lines.join("\n") + "\n\nThe Device Library no longer keeps them.",
                       "Delete Configurations", function() { _lib.lib.deleteMany(keys) })
        else
            askConfirm("Remove these " + keys.length + " devices and their configurations from the Library?",
                       lines.join("\n")
                       + (files ? "\n\nA device folder that's still here is removed too, as Delete Device does on Home. "
                                  + "The program keeps an autosaved configuration first." : ""),
                       "Remove from Library", function() { _lib.runRemove(keys) })
    }

    // To the main window (Main.qml libraryAction): Home's Delete Device,
    // Module Setup, Device Mapping Editor, Device Bindings, Show on Home (S15, S44, S80). Its Result.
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
        showMessage("The setup is cleared. The program kept an autosaved configuration first.", false, true)
    }

    // The suggested file name for the selection: a device file (.gmap,
    // S60; D-FIXLIST-B2: the only kind written or read).
    function _packName() {
        return (details.title || details.name).replace(/[\\/:*?"<>|]/g, "_") + ".gmap"
    }
    function exportNow() {
        if (isSetup)
            exportSaved()
        else if (isDevice)
            exportCurrent()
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

    // A right-click menu row that runs one of the window's actions (its click is the action).
    function _menuRow(id, text, enabled, opts) {
        var o = opts || {}
        o.actionId = id
        return MenuModel.action(text, function() { _lib.act(id) }, enabled, o)
    }

    function rowMenuModel() {
        if (!lib)
            return MenuModel.menu("", "", [], [])
        if (!menuKey.length)
            return MenuModel.menu("library-space", "Device Library", [
                _menuRow("library.import", "Import Device…", !busy),
                _menuRow("library.expandAll", "Expand All"),
                _menuRow("library.collapseAll", "Collapse All"),
                _menuRow("library.settings", "Device Library Settings…", !busy)
            ], [], _lib._undoHeader())
        var d = details
        var row = _rowOf(menuKey)
        if (several) {
            var what = manyAction()
            var title = picked.length + (row && row.kind === "device" ? " devices" : " configurations")
            return MenuModel.menu("library-many", title, [
                what === "delete" ? _menuRow("library.delete", "Delete…", free, { danger: true }) : null,
                what === "remove" ? _menuRow("library.delete", "Remove from Library…", free, { danger: true }) : null,
                // A plugged-in stick among them: Remove greyed out, its tooltip
                // says why, not an empty menu (D-10-MENU-TIPS).
                what === "" && row && row.kind === "device"
                    ? MenuModel.action("Remove from Library…", function() {}, false, {
                          actionId: "library.delete",
                          shownOff: true,
                          tip: "Remove from Library only works on devices that aren't plugged in." })
                    : null
            ], [], _lib._undoHeader())
        }
        if (d.kind === "setup") {
            // A device file's stick that isn't here: greyed, and the tooltip says the way (S70).
            var tip = { shownOff: true, tip: stickHere ? "" : stickReason }
            return MenuModel.menu("library-setup", d.title || d.name, [
                isActive ? null
                    : _menuRow("library.makeActive", "Make Active", !busy && stickHere, tip),
                isActive || isAutosave
                    ? _menuRow("library.save", "Save Configuration to Library…", canSave) : null,
                _menuRow("library.editBindings", "Edit Bindings…", !busy && stickHere, tip),
                isAutosave ? null
                    : _menuRow("library.copy", "Copy to Another Stick…", canCopy),
                _menuRow("library.export", "Export…", canExport),
                isAutosave ? null
                    : _menuRow("library.output", "Change vJoy Output…", canOutput),
                _menuRow("library.rename", "Rename…", free, { hint: "F2" }),
                _menuRow("library.editDescription", "Edit Description", free),
                _menuRow("library.showInHistory", "Show in History"),
                _menuRow("library.delete", "Delete…", free, { danger: true })
            ], [], _lib._undoHeader())
        }
        if (builtIn)
            return MenuModel.menu("library-builtin", d.name + " · Internal input", [
                _menuRow("library.save", "Save Configuration to Library…", canSave),
                _menuRow("library.editBindings", "Edit Bindings…", !busy),
                _menuRow("library.export", "Export…", canExport),
                _menuRow("library.rename", "Rename…", free, { hint: "F2" }),
                d.renamed === true ? _menuRow("library.resetName", "Reset Name", free) : null,
                _menuRow("library.editDescription", "Edit Description", free)
            ], [], _lib._undoHeader())
        var connected = d.connected === true
        // D-10-DELETE-CLARITY: the title names the state the delete items
        // depend on; each one's tooltip says what it does (D-10-MENU-TIPS).
        var stateText = connected ? "Connected" : (d.state === "deleted" ? "Deleted" : "Not connected")
        return MenuModel.menu("library-device", d.name + " · " + stateText, [
            _menuRow("library.save", "Save Configuration to Library…", canSave),
            _menuRow("library.editBindings", "Edit Bindings…", !busy && stickHere),
            _menuRow("library.copy", "Copy to Another Stick…", canCopy),
            _menuRow("library.export", "Export…", canExport),
            _menuRow("library.swap", "Swap with Another Stick…", canSwap),
            _menuRow("library.output", "Change vJoy Output…", canOutput),
            _menuRow("library.rename", "Rename…", free, { hint: "F2" }),
            d.renamed === true ? _menuRow("library.resetName", "Reset Name", free) : null,
            _menuRow("library.editDescription", "Edit Description", free),
            // It has a card on Home: plugged in, or a module file here.
            _menuRow("library.moduleSetup.open", "Open Module Setup…", stickHere),
            _menuRow("library.deviceMap.open", "Open Device Mapping Editor", stickHere),
            _menuRow("library.showOnHome", "Show on Home", stickHere),
            _menuRow("library.showInHistory", "Show in History"),
            row && row.hasChildren
                ? MenuModel.action(row.open ? "Collapse" : "Expand", function() { _lib.act("library.toggle", { row: d.key }) },
                                  true, { actionId: "library.toggle" })
                : null,
            connected ? null
                : _menuRow("library.remove", "Remove from Library…", free,
                                   { danger: true, tip: "The Library no longer keeps it or its configurations" }),
            connected
                ? _menuRow("library.clearSetup", "Clear Setup…", free,
                                   { danger: true, tip: "This removes its settings. The stick stays plugged in." })
                : null,
            connected && _kept(d.key).length > 0
                ? _menuRow("library.deleteConfigurations", "Delete Configurations…", free,
                                   { danger: true, tip: "This removes only the configurations. Its settings stay." })
                : null
        ], [], _lib._undoHeader())
    }

    // A right-click on the list: on a row, it is selected first (unless it
    // is one of several selected), then its menu opens; elsewhere, the
    // empty space's menu.
    function rightClickAt(key, item, x, y) {
        if (!key.length) {
            menuKey = ""
            _rowMenu.openAt(item, x, y)
            return
        }
        leaveThen(function() {
            if (picked.indexOf(key) < 0)
                lib.select(key)
            menuKey = key
            _rowMenu.openAt(item, x, y)
        })
    }

    // The Menu key and Shift+F10: the menu on the selected row.
    function openMenuOnSelection() {
        if (!lib || pageOpen)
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
    Shortcut { sequence: "F2"; enabled: !_lib.pageOpen; onActivated: _lib.startRename() }
    // S53: a text box being typed in keeps its own Ctrl+Z. Off while a page is open (S77), as
    // Rename and Delete are.
    Shortcut { sequences: [StandardKey.Undo]; enabled: !_lib.pageOpen && !_lib._typing(); onActivated: _lib.undo() }
    Shortcut { sequences: ["Ctrl+Y", "Ctrl+Shift+Z"]; enabled: !_lib.pageOpen && !_lib._typing(); onActivated: _lib.redo() }
    Shortcut { sequence: StandardKey.Delete; enabled: !_lib.pageOpen; onActivated: _lib.deleteKey() }
    // S43: the selected row's menu from the keyboard.
    Shortcut { sequences: ["Menu", "Shift+F10"]; enabled: !_lib.pageOpen; onActivated: _lib.openMenuOnSelection() }

    ContextMenu {
        id: _rowMenu
        objectName: "libraryRowMenu"
        build: _lib.rowMenuModel
    }

    // S53: Library changes finish in the background, after the menu's own
    // refresh; the open menu follows them (Undo/Redo, items going off/on).
    // If what it was for is gone (an undo took the configuration away), it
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
        onPicked: (selected) => _lib.openImport(selected)
    }
    FilePicker {
        id: _exportFile
        objectName: "libraryExportPicker"
        property string key: ""
        kind: "device"
        mode: "save"
        title: "Export Configuration"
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
        title: "Export Device"
        nameFilters: ["Device files (*.gmap)"]
        defaultSuffix: "gmap"
        onPicked: (selected) => _lib.lib.exportCurrent(key, String(selected))
    }

    // S39: a device file (.gmap) dropped on the window opens the Import page (S76).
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
                drop.accept()
                _lib.openImport(url)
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
                ThemedMenuItem { actionId: "library.import"; owner: _lib._actions }
                ThemedMenuItem { actionId: "library.export"; owner: _lib._actions }
                ThemedMenuItem { actionId: "library.openFolder"; owner: _lib._actions }
                ThemedMenuSeparator {}
                ThemedMenuItem { actionId: "library.close"; owner: _lib._actions }
            }
            ThemedMenu {
                id: _editMenu
                title: "Edit"
                // D-10-STATUS-LAST: plain Undo / Redo, the change in the tooltip.
                ThemedMenuItem {
                    id: _undoItem
                    objectName: "libraryUndoItem"
                    actionId: "library.undo"; owner: _lib._actions
                    hint: "Ctrl+Z"
                    shown: _lib.undoText.length > 0
                    ToolTip.visible: hovered && _lib.undoTitle.length > 0
                    ToolTip.text: _lib.undoTitle
                }
                ThemedMenuItem {
                    id: _redoItem
                    objectName: "libraryRedoItem"
                    actionId: "library.redo"; owner: _lib._actions
                    hint: "Ctrl+Y"
                    shown: _lib.redoText.length > 0
                    ToolTip.visible: hovered && _lib.redoTitle.length > 0
                    ToolTip.text: _lib.redoTitle
                }
                ThemedMenuSeparator {}
                ThemedMenuItem { actionId: "library.rename"; owner: _lib._actions; hint: "F2" }
                ThemedMenuItem { actionId: "library.delete"; owner: _lib._actions; danger: true }
                ThemedMenuSeparator {}
                ThemedMenuItem { actionId: "library.tidy"; owner: _lib._actions }
            }
            ThemedMenu {
                id: _deviceMenu
                title: "Device"
                ThemedMenuItem { actionId: "library.save"; owner: _lib._actions }
                ThemedMenuItem { actionId: "library.makeActive"; owner: _lib._actions }
                ThemedMenuItem { actionId: "library.editBindings"; owner: _lib._actions }
                ThemedMenuSeparator {}
                ThemedMenuItem { actionId: "library.copy"; owner: _lib._actions }
                ThemedMenuItem { actionId: "library.swap"; owner: _lib._actions }
                ThemedMenuItem { actionId: "library.output"; owner: _lib._actions }
            }
            ThemedMenu {
                id: _viewMenu
                title: "View"
                Repeater {
                    model: ["connected", "notConnected", "deleted"]
                    delegate: ThemedMenuItem {
                        required property string modelData
                        actionId: "library.filter." + modelData; owner: _lib._actions
                    }
                }
                ThemedMenuSeparator {}
                ThemedMenuItem { actionId: "library.expandAll"; owner: _lib._actions }
                ThemedMenuItem { actionId: "library.collapseAll"; owner: _lib._actions }
                ThemedMenuSeparator {}
                ThemedMenuItem { actionId: "library.search"; owner: _lib._actions; hint: "Ctrl+F" }
            }
            ThemedMenu {
                id: _settingsMenu
                title: "Settings"
                ThemedMenuItem { actionId: "library.settings"; owner: _lib._actions }
            }
            ThemedMenu {
                id: _helpMenu
                title: "Help"
                ThemedMenuItem { actionId: "library.help"; owner: _lib._actions; hint: "F1" }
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
                // Less where the window itself is small (a large UI scale on a small screen).
                SplitView.minimumWidth: Math.min(Style.dp(260), _split.width * 0.35)
                // The larger map takes its place.
                visible: !_details.large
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
                                    ["deleted", "Deleted"]]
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
                                    property string actionId: "library.filter." + (_chip.modelData[0] === "not_connected" ? "notConnected" : _chip.modelData[0])
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: _lib.act(actionId)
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
                                // "Autosaved Configurations (N)" (S74): a click opens or closes it.
                                readonly property bool isFold: modelData.kind === "fold"
                                readonly property bool isAutosave: modelData.autosave === true
                                // Selected (one of several too, S50), hovered,
                                // pressed, being changed (S43).
                                readonly property bool isSel: _lib.picked.indexOf(modelData.key) >= 0
                                readonly property bool isBusy: _lib.lib !== null
                                    && _lib.lib.busyKeys.indexOf(modelData.key) >= 0
                                objectName: isFold ? "libraryFold_" + modelData.device : "libraryRow_" + modelData.key
                                width: ListView.view.width
                                height: isDev ? Style.dp(58) : Style.dp(44)
                                color: isSel ? Style.bgSelected
                                    : _rowMouse.pressed ? Style.alpha(Style.accent, 0.22)
                                    : _rowMouse.containsMouse ? Style.bgHover
                                    : (isDev ? Style.bgCard : Style.bgWell)

                                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Style.line }
                                Rectangle { visible: _row.isSel; width: Style.dp(3); height: parent.height; color: Style.accent }

                                MouseArea {
                                    id: _rowMouse
                                    // A plain click is library.select (library.toggle on a fold line); Ctrl and Shift
                                    // clicks (several rows, S50) stay here, they have no action.
                                    property string actionId: _row.isFold ? "library.toggle" : "library.select"
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    // S50: Ctrl-click adds or takes away, Shift-click a range.
                                    onClicked: (mouse) => {
                                        var key = _row.modelData.key
                                        if (_row.isFold) {
                                            _lib.act("library.toggle", { row: String(key) })
                                            return
                                        }
                                        var how = (mouse.modifiers & Qt.ControlModifier) ? "toggle"
                                            : (mouse.modifiers & Qt.ShiftModifier) ? "range" : ""
                                        if (how === "")
                                            _lib.act("library.select", { row: String(key) })
                                        else
                                            _lib.leaveThen(function() { _lib.lib.pick(key, how) })
                                    }
                                    // S40: a configuration opens Copy; a device opens or closes.
                                    onDoubleClicked: {
                                        if (_row.isDev || _row.isFold) {
                                            _lib.lib.toggleOpen(_row.modelData.key)
                                        } else if (!_lib.pageOpen && !_lib.busy) {
                                            _lib.lib.select(_row.modelData.key)
                                            // An autosaved one is kept or made active, not copied.
                                            if (!_lib.builtIn && !_lib.isAutosave)
                                                _lib.openCopy()
                                        }
                                    }
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: Style.dp(_row.isDev ? 8 : _row.isAutosave ? 62 : 38)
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
                                            property string actionId: "library.toggle"
                                            enabled: _row.modelData.hasChildren === true
                                            onClicked: _lib.act(actionId, { row: String(_row.modelData.key) })
                                        }
                                    }
                                    // A device's small picture, its icon when it has none (S6).
                                    DeviceThumb {
                                        // In a very narrow list the name needs its room.
                                        visible: _row.isDev && _row.width >= Style.dp(230)
                                        objectName: "libraryThumb_" + _row.modelData.key
                                        source: _row.isDev ? (_row.modelData.photo || "") : ""
                                        glyph: _lib._glyphOf(_row.modelData)
                                    }
                                    // The fold's caret; a clock for an autosaved configuration.
                                    Text {
                                        visible: _row.isFold || _row.isAutosave
                                        Layout.preferredWidth: Style.dp(16)
                                        horizontalAlignment: Text.AlignHCenter
                                        text: _row.isAutosave ? "\uF293" : _row.modelData.open ? "\uF282" : "\uF285"
                                        font.family: Style.iconFont
                                        font.pixelSize: Style.dp(13)
                                        color: _row.isAutosave ? Style.fgMuted : Style.fgSoft
                                    }
                                    // A configuration's round mark, filled green on the active one (S74).
                                    Rectangle {
                                        id: _mark
                                        readonly property bool on: _row.modelData.active === true
                                        visible: !_row.isDev && !_row.isFold && !_row.isAutosave
                                        Layout.leftMargin: Style.dp(2)
                                        Layout.rightMargin: Style.dp(2)
                                        implicitWidth: Style.dp(12)
                                        implicitHeight: Style.dp(12)
                                        radius: width / 2
                                        color: Style.clear
                                        border.width: Math.max(1, Style.dp(1))
                                        border.color: on ? Style.okText : Style.fgMuted
                                        Rectangle {
                                            visible: _mark.on
                                            anchors.fill: parent
                                            anchors.margins: Style.dp(3)
                                            radius: width / 2
                                            color: Style.okText
                                        }
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 0
                                        Label {
                                            objectName: "libraryRowName_" + _row.modelData.key
                                            Layout.fillWidth: true
                                            text: _row.modelData.title || _row.modelData.label || _row.modelData.name || ""
                                            textFormat: Text.PlainText
                                            elide: Text.ElideRight
                                            font.bold: _row.isDev
                                            // One with no name shows its date, in grey.
                                            color: _row.isFold || _row.modelData.unnamed === true ? Style.fgMuted : Style.fgStrong
                                        }
                                        Label {
                                            Layout.fillWidth: true
                                            text: (_row.isDev ? _row.modelData.description : _row.modelData.sub) || ""
                                            textFormat: Text.PlainText
                                            visible: text.length > 0
                                            elide: Text.ElideRight
                                            font.pixelSize: Style.dp(12)
                                            color: Style.fgMuted
                                        }
                                        // S6: a device's configurations, under its name and description.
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
                                        visible: text.length > 0
                                        text: _row.isFold && _row.modelData.date ? "newest " + _row.modelData.date : ""
                                        font.pixelSize: Style.dp(12)
                                        color: Style.fgMuted
                                    }
                                    StatePill {
                                        // S6: no Connected / Not connected tag on an internal input.
                                        visible: text.length > 0
                                        text: _row.isDev ? (_row.modelData.builtIn !== true ? (_row.modelData.stateLabel || "") : "")
                                            : _row.modelData.active === true ? "Active" : ""
                                        tone: !_row.isDev || _row.modelData.state === "connected" ? "ok"
                                            : _row.modelData.state === "deleted" ? "muted" : "soft"
                                    }
                                }
                            }
                        }

                        // Right-clicks on the list (S43, S46): a row's menu,
                        // or the empty space's. Left clicks pass through.
                        MouseArea {
                            id: _listMenuArea
                            objectName: "libraryListMenuArea"
                            property string noAction: "Right-click only opens the row menu, whose items have actions."
                            anchors.fill: _list
                            acceptedButtons: Qt.RightButton
                            onClicked: (mouse) => {
                                var row = _list.itemAt(mouse.x + _list.contentX, mouse.y + _list.contentY)
                                // The internal inputs' heading (S6) and the fold line are nothing to pick.
                                _lib.rightClickAt(row && row.modelData && !row.isFold ? String(row.modelData.key) : "",
                                                  _listMenuArea, mouse.x, mouse.y)
                            }
                        }
                    }
                }
            }

            // | Right: what is selected (S78), or the open page (S77)
            Pane {
                SplitView.fillWidth: true
                SplitView.minimumWidth: Math.min(Style.dp(400), _split.width * 0.6)
                padding: Style.dp(16)
                bottomPadding: Style.dp(10)
                background: Rectangle { color: Style.bgPage }

                Label {
                    anchors.centerIn: parent
                    visible: !_lib.hasSel && !_lib.pageOpen
                    color: Style.fgMuted
                    text: "Select a device or a configuration."
                }

                LibraryDetails {
                    id: _details
                    anchors.fill: parent
                    lib: _lib.lib
                    active: _lib.hasSel && !_lib.pageOpen
                    visible: active
                    single: !_lib.several
                    glyph: _lib._glyphOf(_lib._rowOf(_lib.details.deviceKey || ""))
                    buttons: _lib.detailButtons
                    moreButtons: _lib.detailMore
                    onChosen: (id) => _lib.runButton(id)
                }

                ColumnLayout {
                    anchors.fill: parent
                    visible: _lib.pageOpen
                    spacing: Style.dp(10)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(12)
                        AbstractButton {
                            id: _back
                            objectName: "libraryPageBack"
                            text: "Back"
                            focusPolicy: Qt.StrongFocus
                            padding: Style.dp(4)
                            contentItem: Row {
                                spacing: Style.dp(6)
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: "\uF284"
                                    font.family: Style.iconFont
                                    font.pixelSize: Style.dp(13)
                                    color: Style.fg
                                }
                                Label {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: _back.text
                                    font.underline: _back.hovered || _back.visualFocus
                                    color: Style.fg
                                }
                            }
                            property string actionId: "library.page.back"
                            onClicked: _lib.act(actionId)
                        }
                        Label {
                            objectName: "libraryPageCrumb"
                            Layout.fillWidth: true
                            text: _lib.page ? _lib.page.crumb : ""
                            textFormat: Text.PlainText
                            elide: Text.ElideMiddle
                            font.pixelSize: Style.dp(12)
                            color: Style.fgMuted
                        }
                    }
                    Label {
                        objectName: "libraryPageTitle"
                        Layout.fillWidth: true
                        text: _lib.page ? _lib.page.title : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: Style.dp(19)
                        font.bold: true
                        color: Style.fgStrong
                    }
                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        LibraryPageSave { id: _savePage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "save"; visible: active }
                        LibraryPageImport { id: _importPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "import"; visible: active }
                        LibraryPageActive { id: _activePage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "active"; visible: active }
                        LibraryPageCopy { id: _copyPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "copy"; visible: active }
                        LibraryPageSwap { id: _swapPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "swap"; visible: active }
                        LibraryPageOutput { id: _outputPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "output"; visible: active }
                        LibraryPageTidy { id: _tidyPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "tidy"; visible: active }
                        LibraryPageSettings { id: _settingsPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "settings"; visible: active }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 1
                        color: Style.line
                    }
                    LibraryButtons {
                        Layout.fillWidth: true
                        items: !_lib.page ? [] : [
                            { id: "main", text: _lib.page.mainText, kind: _lib.page.mainDanger ? "danger" : "main",
                              enabled: _lib.page.mainEnabled && !_lib.busy, tip: _lib.busy ? _lib.busyReason : "" },
                            { id: "cancel", text: "Cancel", kind: "plain" }
                        ]
                        onChosen: (id) => _lib.runButton(id)
                    }
                }
            }
        }

        // The last change's outcome (01 S142); S54's Undo link does what
        // Edit › Undo does.
        MessageLine {
            id: _message
            objectName: "libraryMessage"
            undoActionId: "library.undo"
            Layout.fillWidth: true
            // The Undo link only while there is something to undo.
            busy: !_lib.free || _lib.undoText.length === 0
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
                    // Shows in full (devices, configurations, size): the Undo/Redo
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
                    canUndo: _lib.free && _lib.undoText.length > 0
                    canRedo: _lib.free && _lib.redoText.length > 0
                    undoTip: _lib.undoTitle
                    redoTip: _lib.redoTitle
                    lastChange: _lib.undoTitle.length ? "Last change: " + _lib.undoTitle : ""
                    undone: _lib.justUndid && _lib.redoTitle.length ? "Undone: " + _lib.redoTitle : ""
                    undoActionId: "library.undo"
                    redoActionId: "library.redo"
                    onUndo: _lib.act("library.undo")
                    onRedo: _lib.act("library.redo")
                }
                // Takes what the status and the last change leave, to the right edge,
                // and shortens its front when that is less than the folder's text.
                Label {
                    objectName: "libraryFolderText"
                    // No room for it beside Undo and Redo in a very small window.
                    visible: _lib.width >= Style.dp(700)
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
}
