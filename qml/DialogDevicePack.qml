// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI
import "helpers.js" as Helpers
import "confirm.js" as Confirm
import "window_actions.js" as WindowActions

ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _win

    // Opens at the size it was left at (capped to the screen).
    ToolWindowMemory {
        host: _win
        name: "devicePack"
        defaultWidth: Style.fitWidth(Style.dp(860), Screen)
        defaultHeight: Style.fitHeight(Style.dp(780), Screen)
    }
    width: 860
    height: 780
    minimumWidth: Style.fitWidth(Style.dp(720), Screen)
    minimumHeight: Style.fitHeight(Style.dp(640), Screen)
    title: "Export / Import Device"

    Shortcut { sequence: "Esc"; onActivated: {} }
    Shortcut { sequence: "Return"; onActivated: {} }
    Shortcut { sequence: "Enter"; onActivated: {} }
    color: Style.background
    U.Universal.theme: Style.theme

    property string mode: "export"
    // The .gmap file open on the Import tab (08 S111, D-FIXLIST-B2).
    property string fileUrl: ""
    property string status: ""
    property string exportPhoto: ""
    property string exportName: ""
    property string exportSize: ""
    property string importPhoto: ""
    property string importName: ""
    // The {} starting values of packInfo, checks, targets, folded,
    // exportTicks, packNotes and preview are set in Component.onCompleted:
    // a {} here is a binding, and the window assigns them later
    // (qt.qml.binding.removal). Bindings read them guarded.
    property var packInfo: null
    property var sections: []
    property var checks: null
    property var targets: null
    // The "Put it on" row's id when a row was chosen; "" when the target was
    // typed (08 S106a).
    property string importGuid: ""
    // Where Import puts the file (D-FIXLIST-B2 3a): "new" makes a new device
    // folder ("(2)" for a taken name); "existing" merges onto a device here.
    property string importTarget: "new"
    // The device openFor("import", ...) suggested ({name, guid}); a file
    // opened after it goes onto that device.
    property var suggestedTarget: null
    property int tickRev: 0
    property int openRev: 0
    property var folded: null
    // Export: the device's modes with wires ({name, count}) and which are
    // selected; the folder of the last export (Show Folder).
    property var exportModes: []
    property var exportTicks: null
    property int exportRev: 0
    property string exportFolder: ""
    // Import: the file's notes, and whether Restore Import is offered.
    property var packNotes: null
    // Drivers the pack needs that aren't found (vJoy, a vJoy device, Xbox).
    property var packDrivers: []
    property bool canUndo: false
    // The file the last import came from: choosing it again doesn't end Restore Import.
    property string _importedUrl: ""
    // What the warning before Import showed (preview from the program).
    property var preview: null
    // Why the chosen device can't be exported ("" when it can), and the shown
    // state of Export: no profile open, the key of the device the page shows.
    property string exportProblem: ""
    property bool noProfile: false
    property string _exportKey: ""
    // What the size and the modes were when the size was last asked.
    property string _sizeSig: ""
    // True while reloadDevices rebuilds the list: the combos change on their own then.
    property bool _reloading: false
    // One click, one import: set from the click until the import is done.
    property bool _importing: false
    // Whether the message line shows the result of an action (Wrote..., imported,
    // restored): changing tab or refreshing keeps it.
    property bool _statusIsResult: false
    readonly property string noProfileText: "No profile is open, so the file won't include any actions. Open a profile first if you want them."
    readonly property bool running: !!(backend && backend.gremlinActive)

    ListModel { id: _deviceModel }
    // The pieces read the device list through this (an id is not visible to another file).
    readonly property alias deviceModel: _deviceModel
    // The Rust DevicePackModel (Gremlin.Backend); it lives as long as this window.
    readonly property DevicePackModel _hw: DevicePackModel {}
    Connections {
        target: _hw
        function onPackExported(raw) { _win.showExportResult(raw) }
    }

    // The open window follows the world: another profile, a device plugged in,
    // unplugged, renamed or deleted, a module file changed (the audit's 2, A3-4).
    // Each tells the window to read again; the choices made here stay.
    readonly property ViewerDeviceModel _devices: ViewerDeviceModel {}
    readonly property ModuleFileWatch _fileWatch: ModuleFileWatch {}
    readonly property DeviceNames _names: ModelFactory.create("DeviceNames", _win, {})
    Connections {
        target: _win._devices
        ignoreUnknownSignals: true
        function onModelReset() { Qt.callLater(_win.refreshAll) }
    }
    Connections {
        target: _win._fileWatch
        ignoreUnknownSignals: true
        function onChanged() { Qt.callLater(_win.refreshAll) }
    }
    Connections {
        target: _win._names
        ignoreUnknownSignals: true
        function onChanged() { Qt.callLater(_win.refreshAll) }
    }
    Connections {
        target: backend
        ignoreUnknownSignals: true
        function onProfileChanged() { Qt.callLater(_win.refreshAll) }
    }
    Connections {
        target: typeof signal !== "undefined" ? signal : null
        ignoreUnknownSignals: true
        function onConfigChanged() { Qt.callLater(_win.refreshAll) }
        function onModeRenamed(oldName, newName) { Qt.callLater(_win.refreshAll) }
        function onModeDeleted(name) { Qt.callLater(_win.refreshAll) }
    }
    // Coming back to the window reads everything again (a mode added, wires
    // changed in the main window).
    onActiveChanged: {
        if (!active)
            return
        reloadDevices()
    }

    // 01 S142: what just happened, on the shared message line; after an
    // import its link is Restore Import (08 S80).
    function say(text, failed, undoable) {
        status = text
        if (undoable)
            _message.show(text, !!failed, "Restore Import", _win.undoImport)
        else
            _message.show(text, !!failed)
    }

    // A line of information, not a result: the page may replace it.
    function inform(text) {
        say(text, false)
        _statusIsResult = false
    }

    // The result of an action stays on the line when the tab changes.
    function sayResult(text, failed, undoable) {
        say(text, failed, undoable)
        _statusIsResult = true
    }

    // 08 S107: how a background export ended, and what it left out.
    function showExportResult(raw) {
        var info = _parse(raw)
        var text = info.ok
                ? ("Wrote " + info.path + (info.sizeText ? " (" + info.sizeText + ")." : "."))
                : (info.error || "Export failed.")
        var left = info.ok ? (info.leftOut || []) : []
        if (left.length)
            text += " Left out: " + left.join("; ") + "."
        sayResult(text, !info.ok)
        exportFolder = info.ok ? (info.folderUrl || "") : ""
    }

    function _parse(raw) {
        try {
            return JSON.parse(raw)
        } catch (e) {
            return { ok: false, error: "Bad response" }
        }
    }

    // A row's key: its Windows id, else its name (twins share a name, 08 S106a).
    function rowKey(row) {
        if (!row)
            return ""
        return String(row.guid || "").length ? "id:" + row.guid : "name:" + (row.name || "")
    }

    // Reads the devices again; the chosen device, the Put it on row, the selected
    // modes and the typed text stay (found by their keys and names).
    function reloadDevices() {
        var i0 = _exportPage.exportDevice.currentIndex
        var kept = (i0 >= 0 && i0 < _deviceModel.count) ? rowKey(_deviceModel.get(i0)) : ""
        var info = _parse(_hw.packDevices())
        var rows = (info && info.devices) ? info.devices : []
        _reloading = true
        _deviceModel.clear()
        for (var i = 0; i < rows.length; ++i)
            _deviceModel.append(rows[i])
        var pick = -1
        for (var k = 0; kept.length && k < rows.length; ++k) {
            if (rowKey(rows[k]) === kept) {
                pick = k
                break
            }
        }
        if (pick < 0 && rows.length > 0) {
            // The first device that can be exported: one without a module
            // file, or with a damaged one, has nothing to pack (08 S106).
            pick = 0
            for (var j = 0; j < rows.length; ++j) {
                if (rows[j].canExport) {
                    pick = j
                    break
                }
            }
        }
        if (_exportPage.exportDevice.currentIndex !== pick)
            _exportPage.exportDevice.currentIndex = pick
        // The Put it on row keeps its device (the one model is cleared above).
        _importPage.importDevice.currentIndex = importTarget === "existing"
                ? rowFor(_importPage.saveAs.text.trim(), importGuid) : -1
        _reloading = false
        refreshExport()
    }

    // Reads everything again, also what the size depends on (a signal said something changed).
    function refreshAll() {
        _sizeSig = ""
        reloadDevices()
    }

    // The chosen device's name, from the list's row: currentText is the
    // label ("(2)", "(file damaged)") and, when the choice is set from code,
    // still the one before while currentIndexChanged runs.
    function exportDeviceName() {
        var i = _exportPage.exportDevice.currentIndex
        if (i < 0 || i >= _deviceModel.count)
            return ""
        return _deviceModel.get(i).name || ""
    }

    // The name as the list shows it ("Gladiator (2)" for a twin): the header and
    // the file name keep a twin apart.
    function exportDeviceLabel() {
        var i = _exportPage.exportDevice.currentIndex
        if (i < 0 || i >= _deviceModel.count)
            return ""
        var row = _deviceModel.get(i)
        return (row.damaged ? row.name : (row.label || row.name)) || ""
    }

    // The chosen device's Windows id ("" when it has none): Export exports
    // that device, not the first of its name (08 S106a).
    function exportDeviceGuid() {
        var i = _exportPage.exportDevice.currentIndex
        if (i < 0 || i >= _deviceModel.count)
            return ""
        return String(_deviceModel.get(i).guid || "")
    }

    // Why Export is grey ("" when it isn't).
    function exportReason() {
        if (_hw.packExporting)
            return "An export is still being written."
        if (!exportName.length)
            return "Choose a device."
        if (!exportSize.length)
            return exportProblem.length ? exportProblem : "This device has no module file yet."
        return ""
    }

    // Export in the background (08 S107): the window stays usable, Export is
    // disabled and "Exporting…" shows until packExported says how it went.
    // It exports what is there now: everything is read again first.
    function startExport(dest, replace) {
        if (_hw.packExporting)
            return
        refreshAll()
        var why = exportReason()
        if (why.length) {
            say(why, true)
            return
        }
        var info = _parse(_hw.exportPackAsync(exportDeviceName(), dest, exportOptions(replace === true)))
        if (info.ask) {
            // The name got ".gmap" and that file is there: the Save dialog didn't ask.
            _undoGate.confirmThen("Replace File?", info.error || "", "Replace",
                                  function() { startExport(dest, true) }, null, true)
            return
        }
        if (!info.ok) {
            say(info.error || "Export failed.", true)
            return
        }
        inform("")
        exportFolder = ""
    }

    // The size of what would be written now, for the selected modes.
    function refreshSize() {
        var size = _parse(_hw.peekPackSize(exportDeviceName(), exportDeviceGuid(), exportOptions(false)))
        if (size.ok) {
            exportSize = size.sizeText || ""
            exportProblem = ""
        } else {
            exportSize = ""
            exportProblem = size.error || "This device can't be exported."
        }
    }

    // The line under the page: a problem always, else the no-profile note; a
    // result of an earlier action stays while the device stays.
    function showExportState(changed) {
        if (exportProblem.length) {
            inform(exportProblem)
            return
        }
        if (!changed && _statusIsResult)
            return
        inform(noProfile ? noProfileText : "")
    }

    function refreshExport() {
        if (mode !== "export" || _reloading)
            return
        var name = exportDeviceName()
        var key = name.length ? rowKey(_deviceModel.get(_exportPage.exportDevice.currentIndex)) : ""
        // Another device: its own note, folder and checkboxes. The same one read again
        // keeps them (08 S107; the Note belongs to the device, Made by to the user).
        var changed = key !== _exportKey
        _exportKey = key
        if (changed) {
            exportFolder = ""
            _exportPage.note.text = ""
            _sizeSig = ""
        }
        var oldTicks = exportTicks || {}
        exportName = exportDeviceLabel()
        exportPhoto = ""
        exportModes = []
        exportTicks = {}
        exportProblem = ""
        noProfile = false
        if (!name.length) {
            exportSize = ""
            exportProblem = "Choose a device."
            inform(exportProblem)
            return
        }
        // By the row's id: a twin's own file, not the first one's (08 S106a).
        var info = _parse(_hw.peekPackDeviceById(name, exportDeviceGuid()))
        if (!info.ok) {
            exportSize = ""
            exportProblem = info.error || "This device has no module file yet."
            _sizeSig = ""
            inform(exportProblem)
            return
        }
        exportPhoto = info.photoUrl || ""
        exportModes = info.modes || []
        var ticks = {}
        for (var m = 0; m < exportModes.length; ++m) {
            var modeName = exportModes[m].name
            ticks[modeName] = changed ? true : oldTicks[modeName] !== false
        }
        exportTicks = ticks
        noProfile = !_hw.packHasProfile()
        // The size is asked again when something it depends on changed.
        var sig = JSON.stringify([key, info.bytes, exportModes, ticks, noProfile])
        if (sig !== _sizeSig) {
            _sizeSig = sig
            refreshSize()
        }
        exportRev = exportRev + 1
        showExportState(changed)
    }

    function exportOptions(replace) {
        var modes = []
        for (var m = 0; m < exportModes.length; ++m) {
            if (exportTicks[exportModes[m].name] === true)
                modes.push(exportModes[m].name)
        }
        return JSON.stringify({
            modes: modes,
            author: _exportPage.author.text,
            note: _exportPage.note.text,
            guid: exportDeviceGuid(),
            replace: replace === true
        })
    }

    // A name with its white space folded and its case dropped: the program finds a
    // device by it ("osc" and "OSC" are one).
    function foldName(text) {
        return String(text || "").split(/\s+/).filter(function(part) { return part.length > 0 })
                                 .join(" ").toLowerCase()
    }

    // The first row with this device name (the list shows labels).
    function importRowOf(name) {
        var want = foldName(name)
        if (!want.length)
            return -1
        for (var i = 0; i < _deviceModel.count; ++i) {
            if (foldName(_deviceModel.get(i).name) === want)
                return i
        }
        return -1
    }

    function loadPack(info) {
        packInfo = info
        importName = info.exportedName || ""
        importPhoto = info.photoUrl || ""
        packNotes = info.notes || {}
        packDrivers = info.drivers || []
        var rows = info.sections || []
        var next = {}
        var names = {}
        for (var s = 0; s < rows.length; ++s) {
            rows[s].open = false
            if (String(rows[s].id || "").indexOf("out:") === 0)
                names[rows[s].id] = rows[s].target || rows[s].title || ""
            var items = rows[s].items || []
            for (var i = 0; i < items.length; ++i) {
                items[i].open = false
                next[items[i].id] = items[i].checked !== false
            }
        }
        // The checkboxes and output names first: the rows' boxes read them when they are made.
        checks = next
        targets = names
        sections = rows
        folded = {}
        tickRev = tickRev + 1
        openRev = openRev + 1
        say("", false)
    }

    // The names the actions use (13 S124): what the lists show.
    function exportModeNames() {
        var out = []
        for (var m = 0; m < exportModes.length; ++m)
            out.push(String(exportModes[m].name))
        return out
    }
    function setExportMode(name, on) {
        exportTicks[name] = on
        exportRev = exportRev + 1
        // The size is of what the selected modes write.
        refreshSize()
        showExportState(false)
    }
    function deviceLabels() {
        var out = []
        for (var i = 0; i < _deviceModel.count; ++i)
            out.push(String(_deviceModel.get(i).label || _deviceModel.get(i).name || ""))
        return out
    }
    function deviceRowOf(label) {
        var all = deviceLabels()
        return all.indexOf(String(label))
    }
    function sectionTitles() {
        var out = []
        for (var s = 0; s < sections.length; ++s)
            out.push(String((sections[s] && sections[s].title) || ""))
        return out
    }
    function itemNames() {
        var out = []
        for (var s = 0; s < sections.length; ++s) {
            var items = (sections[s] && sections[s].items) || []
            for (var i = 0; i < items.length; ++i)
                out.push(itemName(sections[s], items[i]))
        }
        return out
    }
    function itemName(section, item) {
        return String(section.title || "") + " / " + String(item.title || "")
    }
    function setSectionNamed(title, on) {
        for (var s = 0; s < sections.length; ++s) {
            if (String((sections[s] && sections[s].title) || "") === title) {
                setGroup(sections[s], on)
                return true
            }
        }
        return false
    }
    function setItemNamed(name, on) {
        for (var s = 0; s < sections.length; ++s) {
            var items = (sections[s] && sections[s].items) || []
            for (var i = 0; i < items.length; ++i) {
                if (itemName(sections[s], items[i]) === name) {
                    checks[items[i].id] = on
                    tickRev = tickRev + 1
                    return true
                }
            }
        }
        return false
    }
    // The import box's pick, by click or by action.
    function chooseImportDevice(index) {
        var row = _deviceModel.get(index)
        _importPage.saveAs.text = row.name || ""
        importGuid = String(row.guid || "")
    }

    function groupState(section) {
        var items = section.items || []
        var on = 0
        for (var i = 0; i < items.length; ++i) {
            if (checks[items[i].id] === true)
                on = on + 1
        }
        if (!items.length || on === 0)
            return Qt.Unchecked
        if (on === items.length)
            return Qt.Checked
        return Qt.PartiallyChecked
    }

    function setGroup(section, on) {
        var items = section.items || []
        for (var i = 0; i < items.length; ++i)
            checks[items[i].id] = on
        tickRev = tickRev + 1
    }

    function setAll(open) {
        var next = {}
        for (var s = 0; s < sections.length; ++s) {
            var section = sections[s]
            if (!section)
                continue
            next["s:" + (section.id || s)] = open
            var items = section.items || []
            for (var i = 0; i < items.length; ++i) {
                var item = items[i]
                next["r:" + (section.id || s) + "/" + ((item && item.id) || i)] = open
            }
        }
        folded = next
        openRev = openRev + 1
    }

    function toggleFold(key) {
        var next = {}
        for (var name in folded)
            next[name] = folded[name]
        next[key] = folded[key] !== true
        folded = next
        openRev = openRev + 1
    }

    function isFoldedOpen(key) {
        return (folded || {})[key] === true
    }

    function anyChecked() {
        for (var key in checks) {
            if (checks[key] === true)
                return true
        }
        return false
    }

    function missingPictures() {
        var titles = []
        var seen = {}
        var byId = {}
        for (var s = 0; s < sections.length; ++s) {
            var items = sections[s].items || []
            for (var i = 0; i < items.length; ++i)
                byId[items[i].id] = items[i]
        }
        for (var id in byId) {
            if (checks[id] !== true)
                continue
            var needs = byId[id].needs || []
            for (var n = 0; n < needs.length; ++n) {
                var pic = byId[needs[n]]
                if (!pic || checks[pic.id] === true || seen[pic.id])
                    continue
                seen[pic.id] = true
                titles.push(pic.title || "Image")
            }
        }
        return titles
    }

    function selectionJson() {
        var items = []
        var outputs = {}
        for (var s = 0; s < sections.length; ++s) {
            var section = sections[s]
            if (String(section.id || "").indexOf("out:") === 0)
                outputs[String(section.id).substring(4)] = targets[section.id] || section.target || ""
            var rows = section.items || []
            for (var i = 0; i < rows.length; ++i) {
                if (checks[rows[i].id] === true)
                    items.push(rows[i].id)
            }
        }
        // target: "new" or "existing" (D-FIXLIST-B2 3a).
        return JSON.stringify({ items: items, outputs: outputs, targetGuid: importGuid,
                                target: importTarget })
    }

    // One click, one import: the flag is set at the click and cleared when the
    // import is done (or the "Unsaved Changes" question was answered No).
    function runImport() {
        if (_importing)
            return
        _importing = true
        var chosen = JSON.parse(selectionJson())
        chosen.links = _warn.links.chosen
        // Read from the preview: the warning has closed by now.
        chosen.createLogical = (preview.missingLogical || []).length > 0 && _warn.createLogical.checked
        var target = _importPage.saveAs.text
        var url = fileUrl
        var info = _parse(_hw.importPack(url, target, JSON.stringify(chosen)))
        // A profile in the old layout is updated first (16 Q69): the import runs again once it is.
        if (info.old_layout === true) {
            _importing = false
            var main = Helpers.mainWindow()
            if (main)
                main.convertOne(String(info.path || ""), function(done) { if (done) runImport() })
            return
        }
        // An import that wrote nothing keeps the one before it undoable.
        canUndo = _hw.canUndoPackImport()
        _importing = false
        // The profile runs (04 S49): nothing was done; say why.
        if (info.silent) {
            sayResult("The profile is running. Stop the profile to import.", true)
            return
        }
        if (info.ok && info.partial) {
            // The files are in and the wires are not: a failure, with the way back.
            _importedUrl = String(url)
            sayResult(info.report || "The files were imported, but the actions weren't.",
                      true, canUndo)
            reloadDevices()
            return
        }
        sayResult(info.ok ? (info.report || "Imported.") : (info.error || "Import failed."),
                  !info.ok, info.ok && canUndo)
        if (info.ok) {
            _importedUrl = String(url)
            reloadDevices()
        }
    }

    function undoImport() {
        var info = _parse(_hw.undoPackImport(false))
        if (info.ask) {
            // A file saved again since the import (08 Q5): ask first.
            _undoGate.confirmThen("Restore Import?", info.error || "", "Restore Import",
                                  function() { _showUndo(_parse(_hw.undoPackImport(true))) },
                                  null, true)
            return
        }
        _showUndo(info)
    }

    function _showUndo(info) {
        // The profile runs (04 S49): nothing was done; say why.
        if (info.silent) {
            sayResult("The profile is running. Stop the profile first.", true)
            return
        }
        sayResult(info.ok ? (info.report || "Restored the device as it was before the import.") : (info.error || "Restore Import failed."), !info.ok)
        canUndo = _hw.canUndoPackImport()
        reloadDevices()
    }

    // The device the question names: the row's label (a twin has "(2)") while the
    // typed text still names it, else the name.
    function deviceShown(p) {
        if (importGuid.length) {
            var row = rowFor("", importGuid)
            if (row >= 0 && foldName(_deviceModel.get(row).name) === foldName(_importPage.saveAs.text))
                return _deviceModel.get(row).label || _deviceModel.get(row).name
        }
        return p.device || _importPage.saveAs.text
    }

    // What else the file brings or needs (the preview's lists), for both questions.
    function extraLines(p) {
        var lines = []
        var other = p.otherDevices || []
        for (var o = 0; o < other.length; ++o)
            lines.push("Uses another device: " + other[o] + ".")
        if ((p.missingOsc || []).length)
            lines.push("Will be added to OSC: " + p.missingOsc.join(", ") + ".")
        if ((p.oscTargets || []).length)
            lines.push("Send OSC targets that will be added: " + p.oscTargets.join(", ") + ".")
        var wrong = p.wrongModes || []
        if (wrong.length)
            lines.push("A Change Mode goes to a mode that isn't here: " + wrong.join(", ") + ".")
        return lines
    }

    // The title over the programs and profiles the file only has the paths of (08 S137).
    function linksTitle(links) {
        var profiles = links.filter(function(link) { return link.kind === "profile" }).length
        if (!profiles)
            return "Starts programs"
        return profiles === links.length ? "Opens profiles" : "Starts programs and opens profiles"
    }

    // The warning before Import: what will be replaced, and what is kept.
    function warningText(p) {
        if (importTarget === "new")
            return newDeviceText(p)
        var lines = []
        var device = deviceShown(p)
        var pieces = p.pieces || []
        var modes = p.modes || []
        // Checked controls are added, not replaced (08 Q3).
        if (p.addsChecks)
            lines.push("Import adds the file's selected controls to the ones selected on "
                       + device + ". None are cleared.")
        if (pieces.length || modes.length || !p.addsChecks)
            lines.push("Import replaces these on " + device + ":")
        for (var i = 0; i < pieces.length; ++i)
            lines.push("\u2022 " + pieces[i])
        for (var m = 0; m < modes.length; ++m) {
            var mode = modes[m]
            lines.push("\u2022 The actions of " + device + " in " + mode.name
                       + ": " + mode.here + " here, " + mode.pack + " from the file.")
        }
        var moves = p.moves || []
        for (var v = 0; v < moves.length; ++v)
            lines.push("Actions that send to " + moves[v].from + " will send to " + moves[v].to + ".")
        if ((p.leftOut || []).length)
            lines.push(device + " doesn't have " + p.leftOut.join(", ") + ": those are left out.")
        if (p.missingLogical && p.missingLogical.length)
            lines.push("Some actions send to Logical Device inputs that don't exist here: "
                       + p.missingLogical.join(", ") + ".")
        var drivers = p.drivers || []
        for (var d = 0; d < drivers.length; ++d)
            lines.push(drivers[d])
        lines = lines.concat(extraLines(p))
        var missing = missingPictures()
        if (missing.length)
            lines.push("The map uses an image you haven't selected (" + missing.join(", ")
                       + "), so those chips will have no image.")
        return lines.join("\n")
    }

    // What always stays in view under the question's list: saving and taking it back.
    function warningFoot(p) {
        if (importTarget === "new")
            return "You can remove the new device with Restore Import until an import changes something, you open another file or you close this window."
        var lines = []
        var modes = p.modes || []
        if (p.hasModuleFile)
            lines.push("The previous module file is kept in the imported folder inside the device's folder.")
        if (modes.length)
            lines.push("The profile changes on disk only when you save it.")
        lines.push("You can restore the device as it was with Restore Import until an import changes something, you open another file or you close this window.")
        return lines.join("\n")
    }

    // Before Import as a new device: the folder it makes; nothing is replaced.
    function newDeviceText(p) {
        var lines = []
        var device = p.device || _importPage.saveAs.text
        lines.push("Import makes a new device folder, " + device
                   + ", with the pieces you selected. It doesn't replace anything on your other devices.")
        if (p.missingLogical && p.missingLogical.length)
            lines.push("Some actions send to Logical Device inputs that don't exist here: "
                       + p.missingLogical.join(", ") + ".")
        var drivers = p.drivers || []
        for (var d = 0; d < drivers.length; ++d)
            lines.push(drivers[d])
        lines = lines.concat(extraLines(p))
        var missing = missingPictures()
        if (missing.length)
            lines.push("The map uses an image you haven't selected (" + missing.join(", ")
                       + "), so those chips will have no image.")
        return lines.join("\n")
    }

    // Why Import is grey ("" when it isn't): the first thing missing.
    function importReason() {
        var rev = tickRev
        if (running)
            return "Stop the profile to import."
        if (_importing)
            return "An import is being done."
        if (!fileUrl.length)
            return "Choose a file first."
        if ((packInfo || {}).ok !== true)
            return "The program couldn't read this file."
        if (!_importPage.saveAs.text.trim().length)
            return importTarget === "new" ? "Type a name for the new device."
                                          : "Type the device's name or pick it above."
        if (!anyChecked())
            return "Select at least one row."
        return ""
    }

    // The file's own name, as the chooser gave it ("left stick.gmap").
    function fileNameOf(url) {
        var text = String(url || "")
        var name = text.substring(text.lastIndexOf("/") + 1)
        try {
            return decodeURIComponent(name)
        } catch (e) {
            return name
        }
    }

    function askImport() {
        var p = _parse(_hw.previewPackImport(fileUrl, _importPage.saveAs.text, selectionJson()))
        if (!p.ok) {
            say(p.error || "This file can't be read.", true)
            return
        }
        // An import that can't be done is refused here, before the question.
        if (String(p.refused || "").length) {
            say(p.refused, true)
            return
        }
        if (p.unchanged === true) {
            // Nothing selected would change the device: no question, no backup,
            // and the earlier Restore Import stays (08 S77, S116).
            _ignored.inform("Import Ignored",
                "\"" + fileNameOf(fileUrl) + "\" matches what's already on "
                + deviceShown(p) + ", so there's nothing to import.")
            return
        }
        preview = p
        _warn.warnText.text = warningText(p)
        _warn.warnFoot.text = warningFoot(p)
        _warn.createLogical.checked = true
        // 13 S123: action.run with confirm answers this question Yes at once (as Import).
        var answer = Confirm.takeAutoYes(_warn.title)
        if (answer === "yes" || answer === "discard") {
            runImport()
            return
        }
        _warn.open()
    }

    // The device file's default name: "<device>.gmap" in the export folder, the name the
    // program shows (its alias or twin name, found by its id; 08 AU-64).
    function exportHint(name, guid) {
        var hint = String(_hw.defaultExportUrl(name, guid || "") || "")
        if (!hint.length)
            return ""
        var cut = hint.lastIndexOf("/")
        var dot = hint.lastIndexOf(".")
        var base = dot > cut ? hint.substring(0, dot) : hint
        // The Device Pack's "<name>_map" stem: the file is named after the device.
        if (base.length > 4 && base.substring(base.length - 4) === "_map")
            base = base.substring(0, base.length - 4)
        return base + ".gmap"
    }

    // The row for a device: by its Windows id, else the first of its name.
    function rowFor(name, guid) {
        var want = String(guid || "").replace(/[{}]/g, "").toLowerCase()
        if (want.length) {
            for (var i = 0; i < _deviceModel.count; ++i) {
                var g = String(_deviceModel.get(i).guid || "").replace(/[{}]/g, "").toLowerCase()
                if (g === want)
                    return i
            }
        }
        return importRowOf(String(name || ""))
    }

    // The As a new device / Onto an existing device choice.
    function setTarget(target) {
        importTarget = target === "existing" ? "existing" : "new"
        if (importTarget === "new") {
            // A new folder named after the file's device.
            _importPage.importDevice.currentIndex = -1
            importGuid = ""
            if (packInfo.ok === true)
                _importPage.saveAs.text = packInfo.suggestedName || importName
        } else {
            // The device the file goes onto at first, while the name still names it.
            var here = packInfo.match
            if (!importGuid.length && here && foldName(here.name) === foldName(_importPage.saveAs.text))
                importGuid = String(here.guid || "")
            var row = rowFor(_importPage.saveAs.text.trim(), importGuid)
            _importPage.importDevice.currentIndex = row
            if (row >= 0)
                importGuid = String(_deviceModel.get(row).guid || "")
        }
    }

    // Opens a .gmap on the Import tab: Onto an existing device when the file's
    // own device has a folder here or exactly one device has its name, else As
    // a new device (08 S59a); a device suggested by openFor wins for the first
    // file only.
    function openFile(url) {
        fileUrl = String(url)
        var info = _parse(_hw.peekPackZip(fileUrl))
        if (info.ok) {
            // Another file that opens ends Restore Import for the import before it
            // (08 S82); one that can't be opened leaves it as it was (D-XI-FIXES 22).
            if (fileUrl !== _importedUrl)
                _hw.keepPackImport()
        }
        canUndo = _hw.canUndoPackImport()
        if (!info.ok) {
            // ONE-TIME (OT-8): a pack from the old layout is updated first, then opened
            // again (16 Q69, 13 S161).
            if (info.old_layout) {
                var oldUrl = fileUrl
                Helpers.mainWindow().convertOne(info.path, function(done) { if (done) openFile(oldUrl) })
            }
            // Nothing stays open: the list empties, Import is off and the
            // message names the file and the reason (08 S115, D-XI-FIXES 1).
            var failedName = fileNameOf(fileUrl)
            fileUrl = ""
            loadPack({})
            var why = String(info.error || "This file can't be read.")
            if (!/[.!?]$/.test(why))
                why += "."
            say(failedName + ": " + why + " Nothing is open.", true)
            return
        }
        mode = "import"
        _pages.currentIndex = 1
        loadPack(info)
        var hint = suggestedTarget
        // The card's device is a suggestion for the first file only.
        suggestedTarget = null
        if (hint && String(hint.name || "").length) {
            importTarget = "existing"
            _importPage.saveAs.text = hint.name
            importGuid = String(hint.guid || "")
            _importPage.importDevice.currentIndex = rowFor(hint.name, hint.guid)
            return
        }
        var here = info.match
        importTarget = here ? "existing" : "new"
        // The name box holds the file's device name also when this PC has no such device.
        _importPage.saveAs.text = here ? here.name : (info.suggestedName || info.exportedName || "")
        // The row's own id: a twin has the same name (08 S106a).
        importGuid = here ? String(here.guid || "") : ""
        _importPage.importDevice.currentIndex = here ? rowFor(here.name, here.guid) : -1
    }

    // The chosen device isn't in the list (a card whose file is gone): say so
    // instead of keeping the device that was open before.
    function showNoDevice(name) {
        _reloading = true
        _exportPage.exportDevice.currentIndex = -1
        _reloading = false
        _exportKey = ""
        exportName = ""
        exportPhoto = ""
        exportSize = ""
        exportModes = []
        exportTicks = {}
        noProfile = false
        exportProblem = (name.length ? name : "This device") + " has no module file yet."
        inform(exportProblem)
    }

    // Home's Export Device... / Import Device... (D-FIXLIST-B2 5a): open on
    // that tab with that device chosen (Export) or suggested (Import). The list
    // is read again first: a stale one would keep the device that was open before.
    function openFor(tab, deviceName, guid) {
        var name = String(deviceName || "")
        var id = String(guid || "")
        reloadDevices()
        if (tab === "import") {
            suggestedTarget = name.length ? { name: name, guid: id } : null
            _pages.currentIndex = 1
            if (name.length) {
                importTarget = "existing"
                _importPage.saveAs.text = name
                importGuid = id
                _importPage.importDevice.currentIndex = rowFor(name, id)
            }
            return
        }
        suggestedTarget = null
        _pages.currentIndex = 0
        if (name.length || id.length) {
            var row = rowFor(name, id)
            if (row < 0) {
                showNoDevice(name)
                return
            }
            if (_exportPage.exportDevice.currentIndex !== row) {
                _exportPage.exportDevice.currentIndex = row
                return
            }
        }
        refreshExport()
    }

    // | The window's actions (13 S118-S127): its buttons, tabs, folds and the questions' answers.
    property string _actions: ""
    function act(id, args) { return Commands.runOwn(_actions, id, args || ({})) }
    // The export button's click: read again, check, then ask for the file name.
    function startExportClick() {
        // What is there now: read again before the name is asked.
        _win.refreshAll()
        var why = _win.exportReason()
        if (why.length) {
            _win.say(why, true)
            return
        }
        _save.currentFile = _win.exportHint(_win.exportDeviceName(), _win.exportDeviceGuid())
        _save.open()
    }
    function _act(id, text, rule, why, fn, extra) {
        var spec = { id: id, text: text, args: [], enabled: rule,
                     reason: function() { return rule() ? "" : (typeof why === "function" ? why() : why) },
                     run: function() { fn(); return {} } }
        for (var k in (extra || {}))
            spec[k] = extra[k]
        return spec
    }
    function _declare() {
        _actions = Commands.openWindow(_win, "devicePack")
        var always = function() { return true }
        Commands.defineActions(_actions, [
            _act("devicePack.tab.export", "Export", always, "", function() { _pages.currentIndex = 0 },
                 { checked: function() { return _pages.currentIndex === 0 } }),
            _act("devicePack.tab.import", "Import", always, "", function() { _pages.currentIndex = 1 },
                 { checked: function() { return _pages.currentIndex === 1 } }),
            _act("devicePack.export", "Export…", function() { return exportReason().length === 0 },
                 function() { return exportReason() }, startExportClick),
            _act("devicePack.showFolder", "Show Folder", function() { return exportFolder.length > 0 },
                 "Nothing has been exported yet.", function() { _hw.showFolder(exportFolder) }),
            _act("devicePack.chooseFile", "Choose File…", always, "", function() { _pick.open() }),
            _act("devicePack.target.new", "As a new device", always, "", function() { setTarget("new") },
                 { checked: function() { return importTarget === "new" } }),
            _act("devicePack.target.existing", "Onto an existing device", always, "", function() { setTarget("existing") },
                 { checked: function() { return importTarget === "existing" } }),
            _act("devicePack.openAll", "Open All", function() { return sections.length > 0 }, "Open a file first.",
                 function() { setAll(true) }),
            _act("devicePack.closeAll", "Close All", function() { return sections.length > 0 }, "Open a file first.",
                 function() { setAll(false) }),
            { id: "devicePack.export.device", text: "Device",
              args: [{ name: "value", type: "choice", required: true, about: "The device to export, as the box lists it.",
                       choices: function() { return deviceLabels() } }],
              enabled: function() { return mode === "export" }, reason: function() { return "Open the Export tab first." },
              run: function(a) { _exportPage.exportDevice.currentIndex = deviceRowOf(a.value); return {} } },
            { id: "devicePack.export.mode", text: "Actions in these modes",
              args: [{ name: "row", type: "choice", required: true, about: "The mode, as the checkbox shows it.",
                       choices: function() { return exportModeNames() } },
                     { name: "checked", type: "bool", required: true, about: "True to put that mode's actions in the file." }],
              enabled: function() { return exportModes.length > 0 }, reason: function() { return "Choose a device with modes first." },
              run: function(a) { setExportMode(String(a.row), a.checked); return {} } },
            { id: "devicePack.import.device", text: "Put it on",
              args: [{ name: "value", type: "choice", required: true, about: "The device that gets the changes, as the box lists it.",
                       choices: function() { return deviceLabels() } }],
              enabled: function() { return importTarget === "existing" },
              reason: function() { return "Choose 'Onto an existing device' first." },
              run: function(a) {
                  var row = deviceRowOf(a.value)
                  _importPage.importDevice.currentIndex = row
                  chooseImportDevice(row)
                  return {}
              } },
            { id: "devicePack.import.section", text: "Select a section",
              args: [{ name: "row", type: "choice", required: true, about: "The section's shown title.",
                       choices: function() { return sectionTitles() } },
                     { name: "checked", type: "bool", required: true, about: "True to include every row in it." }],
              enabled: function() { return sections.length > 0 }, reason: function() { return "Open a file first." },
              run: function(a) { setSectionNamed(String(a.row), a.checked); return {} } },
            { id: "devicePack.import.row", text: "Select a row",
              args: [{ name: "row", type: "choice", required: true, about: "The row, as \"<section> / <row>\".",
                       choices: function() { return itemNames() } },
                     { name: "checked", type: "bool", required: true, about: "True to include that row." }],
              enabled: function() { return sections.length > 0 }, reason: function() { return "Open a file first." },
              run: function(a) { setItemNamed(String(a.row), a.checked); return {} } },
            { id: "devicePack.toggleFold", text: "Open or close", args: [{ name: "row", type: "string", required: true,
                about: "The section's or row's key, as the list shows it." }],
              enabled: always, reason: function() { return "" },
              run: function(a) { toggleFold(String(a.row)); return {} } },
            // Opens the question below (_warn): answered with the two warn actions.
            _act("devicePack.import", "Import", function() { return importReason().length === 0 },
                 function() { return importReason() }, askImport, { destructive: true, undoable: true }),
            _act("devicePack.restoreImport", "Restore Import", function() { return canUndo && !running && !_importing },
                 "There is no import to restore.", undoImport),
            _act("devicePack.warn.cancel", "Cancel", function() { return _warn.visible }, "No question is open.",
                 function() { _warn.close() }),
            _act("devicePack.warn.confirm", "Import", function() { return _warn.visible && !_importing },
                 "No question is open.", function() { _warn.close(); runImport() },
                 { destructive: true, undoable: true })
        ])
    }
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)

    // Opened with {mode: "import"} (Tools, Home card): on the Import tab.
    Component.onCompleted: {
        _declare()
        packInfo = {}
        checks = {}
        targets = {}
        folded = {}
        exportTicks = {}
        packNotes = {}
        preview = {}
        if (mode === "import")
            _pages.currentIndex = 1
        reloadDevices()
        // An export that ended while the window was closed (it belongs to the program).
        var late = _hw.takePackExportResult()
        if (String(late).length)
            showExportResult(late)
    }
    // Closing keeps the last import: Restore Import is no longer offered.
    onClosing: {
        _actions = WindowActions.closeWindow(_actions)
        _hw.keepPackImport()
        // The preview pictures in %TEMP% go with the window.
        _hw.dropPackPreview()
    }

    // 01 S143: both open in the last folder used for Device Packs.
    FilePicker {
        id: _save
        kind: "device"
        mode: "save"
        title: "Export Device"
        defaultSuffix: "gmap"
        nameFilters: ["Device files (*.gmap)"]
        folder: _hw.exportFolderUrl()
        onPicked: (selected) => startExport(String(selected), false)
    }

    FilePicker {
        id: _pick
        kind: "device"
        mode: "open"
        title: "Import Device"
        // One format: the .gmap device file (D-FIXLIST-B2 2a).
        nameFilters: ["Device files (*.gmap)"]
        folder: _hw.exportFolderUrl()
        onPicked: (selected) => openFile(String(selected))
    }

    // Restore Import over a file changed since the import asks first.
    DismissibleDialog { id: _undoGate }

    // An import that would change nothing (08 S116): a notice with its own OK (message.ok).
    DismissibleDialog {
        id: _ignored
        objectName: "packIgnored"
    }

    // Import is destructive: it replaces the selected pieces on this machine
    // (checked controls are added, 08 Q3).
    DevicePackWarnDialog {
        id: _warn
        _win: _win
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(16)
        // A low window, or one with a message, gives its rows the room of the gap below.
        anchors.bottomMargin: _win.height < Style.dp(760) || _message.visible
                              ? Style.dp(16) : Style.dp(62)
        spacing: Style.dp(10)

        Label {
            text: "Export / Import Device"
            font.pixelSize: Style.dp(22)
            font.bold: true
            color: Style.foreground
        }
        // 08 Q4: the import changes the profile and files while it runs.
        RunningNote {}
        Label {
            text: mode === "export"
                  ? "Export saves the device, its map and images, and the actions in the modes you select. It doesn't change anything on the device."
                  : "Select a section to include every row in it. A partial selection means only some rows are included. Nothing is written until you import."
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            color: Style.fgMuted
        }

        TabBar {
            id: _pages
            Layout.fillWidth: true
            onCurrentIndexChanged: {
                mode = currentIndex === 0 ? "export" : "import"
                if (mode === "export")
                    refreshExport()
            }
            TabButton { actionId: "devicePack.tab.export"; text: "Export"; width: implicitWidth; onClicked: _win.act(actionId) }
            TabButton { actionId: "devicePack.tab.import"; text: "Import"; width: implicitWidth; onClicked: _win.act(actionId) }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: _pages.currentIndex

            DevicePackExportPage {
                id: _exportPage
                _win: _win
            }

            DevicePackImportPage {
                id: _importPage
                _win: _win
            }
        }

        MessageLine {
            id: _message
            objectName: "packMessage"
            Layout.fillWidth: true
            busy: _hw.packExporting === true
            // About 3 lines: a long import report (a line per mode) scrolls here, so the
            // list above keeps its room (D-XI-FIXES 23).
            maxTextHeight: Style.dp(60)
        }
    }
}
