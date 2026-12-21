// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Elite window's actions (13 S119-S126, 15 S42): the one list the window's controls and the
// control API's action.run share. Main.qml adds them under its own owner when it opens:
//   Commands.defineActions(_actions, _actionList.declare())
// so every id stays plugin.eliteDangerous.<verb>[.<object>] (P + "...") and a click (act(id))
// runs the same function as an API call.
// `win` is the Elite window (Main.qml): its state, read as win.<name>; the window's code parts
// (ReplyHandler ... CommandActions) are called by their ids, as Main.qml's own items do.
// The other properties are the window's pieces the actions open, close or read.

import QtQuick

QtObject {
    property var win: null
    property var importPick: null
    property var kbProps: null
    property var exportPick: null
    property var tabs: null
    property var findUses: null
    property var missingBox: null
    property var hardwareBox: null
    property var conflictsView: null
    property var snapList: null
    property var movePopup: null

    function _rowArg(about, choices) {
        return [{ name: "row", type: "choice", required: true, about: about, choices: choices }]
    }

    // Import, Properties, the Keybinds menu, Make Active and Undo in Elite.
    function _keybindsActions() {
        var P = win._idp
        var needKb = function (a) { return _kbCode.kbByRow(a.row) !== null }
        var kbWhy = qsTr("No keybinds with that name in the Keybinds drop-down.")
        var kbRow = _rowArg(qsTr("The keybinds as the Keybinds drop-down shows them."),
                            function () { return _kbCode.kbRowNames() })
        return [
            { id: P + "import.keybinds", text: qsTr("Import Keybinds…"),
              args: [{ name: "path", type: "string", required: false,
                       about: qsTr("A keybinds file to import; without it the file picker opens.") }],
              run: function (a) { if (a.path) _kbCode.importKeybinds(a.path); else importPick.open() } },
            { id: P + "keybinds.properties", text: qsTr("Properties…"),
              enabled: function () { return !!_kbCode.kbItem() },
              reason: function () { return qsTr("No keybinds are chosen.") },
              run: function () { _kbCode.openProperties() } },
            { id: P + "keybinds.properties.close", text: qsTr("Close"),
              run: function () { kbProps.close() } },
            { id: P + "keybinds.rename", text: qsTr("Rename"),
              args: [{ name: "name", type: "string", required: true,
                       about: qsTr("The friendly name Gremlin shows for the chosen keybinds; empty brings back the default name.") }],
              enabled: function () { return !!_kbCode.kbItem() },
              reason: function () { return qsTr("No keybinds are chosen.") },
              run: function (a) { _kbCode.renameKeybinds(String(a.name === undefined ? "" : a.name)) } },
            { id: P + "keybinds.menu.properties", text: qsTr("Properties…"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { _kbCode.selectKb(_kbCode.kbByRow(a.row)); _kbCode.openProperties() } },
            { id: P + "keybinds.menu.rename", text: qsTr("Rename…"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { _kbCode.selectKb(_kbCode.kbByRow(a.row)); win._renameNext = true; _kbCode.openProperties() } },
            { id: P + "keybinds.menu.makeActive", text: qsTr("Make Active"), args: kbRow,
              enabled: function (a) { return needKb(a) && !_kbCode.kbByRow(a.row).active && !win._filesBusy },
              reason: function () { return qsTr("These keybinds are already active, or Elite's files are busy.") },
              run: function (a) { _kbCode.selectKb(_kbCode.kbByRow(a.row)); _kbCode.makeActive() } },
            { id: P + "keybinds.menu.undoInElite", text: qsTr("Undo in Elite"), undoable: true, args: kbRow,
              enabled: function (a) { return needKb(a) && !!_kbCode.kbByRow(a.row).active && win._filesUndo && !win._filesBusy },
              reason: function () { return qsTr("These are not the active keybinds, or there is no change to Elite's files to undo.") },
              run: function (a) { _kbCode.selectKb(_kbCode.kbByRow(a.row)); _filesCode.undoFiles() } },
            { id: P + "keybinds.menu.compare", text: qsTr("Compare with Active"), args: kbRow,
              enabled: function (a) { return needKb(a) && !_kbCode.kbByRow(a.row).active },
              reason: function () { return qsTr("These are the active keybinds.") },
              run: function (a) {
                  _kbCode.selectKb(_kbCode.kbByRow(a.row))
                  win._compareWith = win._kb.active
                  tabs.currentIndex = 4
                  _kbCode.loadCompare() } },
            { id: P + "keybinds.menu.duplicate", text: qsTr("Duplicate"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { win.ask("duplicate_keybinds", { keybinds: _kbCode.kbByRow(a.row).id }, "duplicated") } },
            { id: P + "keybinds.menu.export", text: qsTr("Export…"),
              args: kbRow.concat([{ name: "path", type: "string", required: false,
                                    about: qsTr("Where to save the .binds copy; without it a save dialog opens.") }]),
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) {
                  var it = _kbCode.kbByRow(a.row)
                  if (a.path) { _kbCode.exportKeybinds(it, String(a.path)); return }
                  exportPick.target = it
                  exportPick.currentFile = "file:///" + _kbCode.exportName(it)
                  exportPick.open() } },
            { id: P + "keybinds.menu.showInFolder", text: qsTr("Show in Folder"), args: kbRow,
              enabled: needKb, reason: function () { return kbWhy },
              run: function (a) { win.ask("keybinds_file", { keybinds: _kbCode.kbByRow(a.row).id }, "keybindsfile") } },
            { id: P + "keybinds.menu.delete", text: qsTr("Delete"), destructive: true, args: kbRow,
              enabled: function (a) { return needKb(a) && _kbCode.kbByRow(a.row).source === "imported" },
              reason: function (a) { return needKb(a) ? qsTr("Your own keybinds are Elite's files; Gremlin does not delete them.") : kbWhy },
              run: function (a) { _kbCode.deleteKeybinds(_kbCode.kbByRow(a.row)) } },
            { id: P + "make.active", text: qsTr("Make Active"),
              enabled: function () { return !!_kbCode.kbItem() && !_kbCode.kbItem().active && !win._filesBusy },
              reason: function () { return qsTr("These keybinds are already active, or Elite's files are busy.") },
              run: function () { _kbCode.makeActive() } },
            { id: P + "undo.files", text: qsTr("Undo in Elite"), undoable: true,
              enabled: function () { return win._filesUndo && !win._filesBusy },
              reason: function () { return qsTr("There is no change to Elite's files to undo.") },
              run: function () { _filesCode.undoFiles() } }
        ]
    }

    // The tabs, Compare, Not bound and the group folding.
    function _viewActions() {
        var P = win._idp
        return [
            { id: P + "tab.select", text: qsTr("Tab"),
              args: _rowArg(qsTr("The tab's shown name."), function () { return _rowsCode.tabNames() }),
              run: function (a) {
                  var n = _rowsCode.tabNames().map(function (x) { return x.toLowerCase() }).indexOf(String(a.row).toLowerCase())
                  if (n >= 0) tabs.currentIndex = n } },
            { id: P + "compare.onlyDifferences", text: qsTr("Only Differences"),
              args: [{ name: "value", type: "bool", required: true, about: qsTr("On or off.") }],
              checked: function () { return win._compareOnlyDiff },
              run: function (a) { win._compareOnlyDiff = !!a.value; _kbCode.loadCompare() } },
            { id: P + "filter.notBound", text: qsTr("Not bound"),
              args: [{ name: "value", type: "bool", required: true, about: qsTr("On or off.") }],
              checked: function () { return win._notBound },
              run: function (a) { win._notBound = !!a.value; _rowsCode.rebuild() } },
            { id: P + "groups.openAll", text: qsTr("Open All"), run: function () { _rowsCode.setAll(true) } },
            { id: P + "groups.closeAll", text: qsTr("Close All"), run: function () { _rowsCode.setAll(false) } },
            { id: P + "group.toggle", text: qsTr("Open or close a group"),
              args: _rowArg(qsTr("The group's shown name."), function () { return _rowsCode.groupNames() }),
              run: function (a) { _rowsCode.toggleGroup(a.row) } },
            { id: P + "group.closeOthers", text: qsTr("Close Other Groups"),
              args: _rowArg(qsTr("The group to leave open."), function () { return _rowsCode.groupNames() }),
              run: function (a) { _cmdCode.doGroupAction("close-others", a.row) } }
        ]
    }

    // A picked command: select, Map to Control, the right-click menu actions, the preview, In Use and the vJoy Order check.
    function _commandsActions() {
        var P = win._idp
        var noRun = qsTr("The profile is running. Stop it first.")
        var needCmd = function (a) { return _rowsCode.cmdByRow(a.row) !== null }
        var cmdWhy = qsTr("No command with that name in this tab.")
        var cmdArg = _rowArg(qsTr("The command's shown name."), function () { return _rowsCode.cmdNames() })
        return [
            { id: P + "command.select", text: qsTr("Select Command"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); _cmdCode.pick(JSON.stringify(r.cmd), r.group) } },
            { id: P + "command.map", text: qsTr("Map to Control…"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); win._menuCmd = r.cmd; _cmdCode.doCmdAction("bind", r.cmd, r.group) } },
            { id: P + "command.findUses", text: qsTr("Find uses…"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); _cmdCode.doCmdAction("find", r.cmd, r.group) } },
            { id: P + "command.goTo", text: qsTr("Go to Binding"), args: cmdArg,
              enabled: function (a) { return needCmd(a) && !!_rowsCode.linkedIds()[_rowsCode.cmdByRow(a.row).cmd.id] },
              reason: function () { return qsTr("This command is not mapped yet.") },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); _cmdCode.doCmdAction("goto", r.cmd, r.group) } },
            { id: P + "command.removeBinding", text: qsTr("Remove Binding"), args: cmdArg,
              destructive: true, undoable: true,
              enabled: function (a) { return needCmd(a) && !!_rowsCode.linkedIds()[_rowsCode.cmdByRow(a.row).cmd.id] },
              reason: function () { return qsTr("This command is not mapped yet.") },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); _cmdCode.doCmdAction("remove", r.cmd, r.group) } },
            { id: P + "command.copyName", text: qsTr("Copy Name"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); _cmdCode.doCmdAction("copy-name", r.cmd, r.group) } },
            { id: P + "command.copyKey", text: qsTr("Copy Key"), args: cmdArg,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); _cmdCode.doCmdAction("copy-key", r.cmd, r.group) } },
            { id: P + "command.rebind", text: qsTr("Rebind in Elite…"), args: cmdArg,
              destructive: true, undoable: true,
              enabled: needCmd, reason: function () { return cmdWhy },
              run: function (a) { var r = _rowsCode.cmdByRow(a.row); _cmdCode.doCmdAction("rebind", r.cmd, r.group) } },
            { id: P + "press.control", text: qsTr("Press to Bind Control"),
              enabled: function () { return !plugin.profileRunning },
              reason: function () { return qsTr("The profile is running. Stop it to press a control.") },
              run: function () { _cmdCode.startPress("map") } },
            { id: P + "preview.addBeside", text: qsTr("Add beside what it does now"),
              run: function () { win._replace = false; _cmdCode.applyPreview() } },
            { id: P + "preview.replace", text: qsTr("Replace what it does now"),
              run: function () { win._replace = true; _cmdCode.applyPreview() } },
            { id: P + "map", text: qsTr("Map to Control"),
              enabled: function () {
                  return !!win._request && !!win._preview && !win._preview.refused && !plugin.profileRunning
                      && (!win._inUse || win._inUseOk) },
              reason: function () {
                  return plugin.profileRunning ? noRun : !win._control ? qsTr("Bind a control first.")
                      : (win._preview && win._preview.refused) || qsTr("Pick a command and bind a control first.") },
              run: function () { _cmdCode.map() } },
            { id: P + "undo", text: qsTr("Undo"), undoable: true,
              enabled: function () { return plugin.canUndo && !plugin.profileRunning },
              reason: function () { return plugin.profileRunning ? noRun : qsTr("Nothing to undo yet.") },
              run: function () { _cmdCode.undo() } },
            { id: P + "inUse.map.useAnyway", text: qsTr("Use Anyway"), run: function () { win._inUseOk = true } },
            { id: P + "inUse.map.changeMine", text: qsTr("Change Mine"), run: function () { _cmdCode.changeMine("map") } },
            { id: P + "inUse.map.changeOther", text: qsTr("Change the other command"),
              run: function () { _cmdCode.changeOther("map") } },
            { id: P + "inUse.rebind.useAnyway", text: qsTr("Use Anyway"), run: function () { _cmdCode.doRebind() } },
            { id: P + "inUse.rebind.changeMine", text: qsTr("Change Mine"), run: function () { _cmdCode.changeMine("rebind") } },
            { id: P + "inUse.rebind.changeOther", text: qsTr("Change the other command"),
              run: function () { _cmdCode.changeOther("rebind") } },
            { id: P + "order.check", text: qsTr("Check"),
              args: _rowArg(qsTr("The Elite vJoy device, as shown (Elite's vJoy 1)."), function () {
                  return (win._order.devices || []).map(function (d) { return qsTr("Elite's vJoy %1").arg(d.eliteIndex + 1) }) }),
              enabled: function () { return !plugin.profileRunning },
              reason: function () { return noRun },
              run: function (a) {
                  var d = win._order.devices || []
                  for (var i = 0; i < d.length; i++)
                      if (qsTr("Elite's vJoy %1").arg(d[i].eliteIndex + 1).toLowerCase() === String(a.row).toLowerCase()) {
                          win._check = null; _cmdCode.startPress("order:" + i); return }
              } },
            { id: P + "order.useVjoy", text: qsTr("Use vJoy device"),
              args: [{ name: "vjoy", type: "int", required: true,
                       about: qsTr("One of the vJoy devices the last Check offered.") }],
              enabled: function () { return !!win._check && (win._check.picks || []).length > 0 },
              reason: function () { return qsTr("Check an Elite vJoy device first.") },
              run: function (a) {
                  if ((win._check.picks || []).indexOf(a.vjoy) < 0)
                      return { error: qsTr("The last Check offered vJoy devices %1.").arg(win._check.picks.join(", ")),
                               code: "bad_args" }
                  _hwCode.useVjoy(win._check.index, a.vjoy)
              } }
        ]
    }

    // The folder rows, Watch and the changed commands (Update).
    function _foldersActions() {
        var P = win._idp
        var noRun = qsTr("The profile is running. Stop it first.")
        return [
            { id: P + "folder.use", text: qsTr("Use This Folder"),
              args: [{ name: "path", type: "string", required: true, about: qsTr("The bindings folder.") }],
              run: function (a) { win.ask("set_settings", { bindingsFolder: a.path }, "set_settings", "folder") } },
            { id: P + "folder.readAgain", text: qsTr("Read Again"), run: function () { _reload.reloadAll() } },
            { id: P + "folder.open", text: qsTr("Open Folder"),
              enabled: function () { return _filesCode.folderOpenPath(false).length > 0 && plugin.pathExists(_filesCode.folderOpenPath(false)) },
              reason: function () { return qsTr("The folder does not exist.") },
              run: function () { _filesCode.openFolder(_filesCode.folderOpenPath(false)) } },
            { id: P + "game.use", text: qsTr("Use This Game Folder"),
              args: [{ name: "path", type: "string", required: true, about: qsTr("Elite's game folder.") }],
              run: function (a) { win.ask("set_settings", { gameFolder: a.path }, "set_settings", "game") } },
            { id: P + "game.open", text: qsTr("Open Folder"),
              enabled: function () { return _filesCode.folderOpenPath(true).length > 0 && plugin.pathExists(_filesCode.folderOpenPath(true)) },
              reason: function () { return qsTr("The folder does not exist.") },
              run: function () { _filesCode.openFolder(_filesCode.folderOpenPath(true)) } },
            { id: P + "folder.allowWrite", text: qsTr("Allow writing to this folder"),
              args: [{ name: "value", type: "bool", required: true, about: qsTr("On or off.") }],
              enabled: function () { return win._typedFolder },
              reason: function () { return qsTr("Only a folder you typed needs this.") },
              checked: function () { return win._settings.allowWriteBindingsFolder === true },
              run: function (a) {
                  var s = win._settings
                  s.allowWriteBindingsFolder = !!a.value
                  win._settings = s
                  win.askQuiet("save_settings", { allowWriteBindingsFolder: !!a.value }, "saved") } },
            { id: P + "watch", text: qsTr("Watch Elite's keybinds in the background"),
              args: [{ name: "value", type: "bool", required: true, about: qsTr("On or off.") }],
              checked: function () { return win._settings.watch !== false },
              run: function (a) {
                  var s = win._settings
                  s.watch = !!a.value
                  win._settings = s
                  win.askQuiet("save_settings", { watch: !!a.value }, "saved") } },
            { id: P + "update", text: qsTr("Update"),
              args: _rowArg(qsTr("The changed command's shown name."), function () { return win._changed.map(function (c) { return c.name }) }),
              enabled: function () { return !plugin.profileRunning },
              reason: function () { return noRun },
              run: function (a) {
                  for (var i = 0; i < win._changed.length; i++)
                      if (String(win._changed[i].name).toLowerCase() === String(a.row).toLowerCase()) { _cmdCode.updateOne(win._changed[i]); return } } },
            { id: P + "update.all", text: qsTr("Update All"),
              enabled: function () { return !plugin.profileRunning && win._changed.length > 0 },
              reason: function () { return plugin.profileRunning ? noRun : qsTr("Nothing changed in Elite.") },
              run: function () { _cmdCode.updateAll() } }
        ]
    }

    // Snapshots, the Hardware move, Find uses, Missing devices and Hardware.
    function _snapshotsActions() {
        var P = win._idp
        return [
            { id: P + "snapshot.restore", text: qsTr("Restore"), destructive: true, undoable: true,
              args: _rowArg(qsTr("The snapshot's shown date, or its name."), function () { return win._snapshots.map(function (s) { return s.when }) }),
              enabled: function () { return !win._filesBusy },
              reason: function () { return qsTr("Elite's files are busy.") },
              run: function (a) {
                  for (var i = 0; i < win._snapshots.length; i++)
                      if (win._snapshots[i].name === a.row || win._snapshots[i].when === a.row) {
                          win.ask("restore_plan", { name: win._snapshots[i].name }, "snapshotplan"); return } } },
            { id: P + "snapshot.delete", text: qsTr("Delete"), destructive: true, undoable: false,
              args: _rowArg(qsTr("The snapshot's shown date, or its name."), function () { return win._snapshots.map(function (s) { return s.when }) }),
              enabled: function () { return !win._filesBusy },
              reason: function () { return qsTr("Elite's files are busy.") },
              run: function (a) {
                  for (var i = 0; i < win._snapshots.length; i++)
                      if (win._snapshots[i].name === a.row || win._snapshots[i].when === a.row) {
                          snapList.requestDelete(win._snapshots[i].name); return } } },
            { id: P + "move.apply", text: qsTr("Apply"),
              enabled: function () { return !!win._movePlan && (win._movePlan.files || []).length > 0 && !win._filesBusy },
              reason: function () { return qsTr("There is no move to apply.") },
              run: function () { _hwCode.doMove() } },
            { id: P + "move.cancel", text: qsTr("Cancel"), run: function () { movePopup.close() } },
            { id: P + "findUses.goTo", text: qsTr("Go to Binding"),
              args: _rowArg(qsTr("The binding as shown: device, input, mode."), function () {
                  return findUses.rows.map(function (b) { return findUses.rowText(b) }) }),
              enabled: function () { return findUses.opened },
              reason: function () { return qsTr("Open Find uses first.") },
              run: function (a) {
                  for (var i = 0; i < findUses.rows.length; i++)
                      if (findUses.rowText(findUses.rows[i]) === a.row) {
                          plugin.goToBinding(JSON.stringify(findUses.rows[i])); findUses.close(); return } } },
            { id: P + "findUses.close", text: qsTr("Close"), run: function () { findUses.close() } },
            { id: P + "missing.details", text: qsTr("Details…"), run: function () { missingBox.showDetails() } },
            { id: P + "report.dismiss", text: qsTr("Dismiss"),
              enabled: function () { return !!win._missing.logSignature && !win._missing.logSeen },
              reason: function () { return qsTr("Elite has no new load report to dismiss.") },
              run: function () { _reload.dismissReport() } },
            { id: P + "missing.close", text: qsTr("Close"), run: function () { missingBox.hideDetails() } },
            { id: P + "missing.showInHardware", text: qsTr("Show in Hardware"),
              args: _rowArg(qsTr("The not-found device's Elite name."), function () { return missingBox.notFoundRows() }),
              run: function (a) { missingBox.showInHardware(a.row) } },
            { id: P + "hardware.reset", text: qsTr("Reset to Default"),
              enabled: function () { return hardwareBox.offDefault },
              reason: function () { return qsTr("The hardware is already at its default.") },
              run: function () { win._hwPicks = ({}) } },
            { id: P + "hardware.apply", text: qsTr("Apply"),
              enabled: function () { return hardwareBox.dirty },
              reason: function () { return qsTr("Change a hardware choice first.") },
              run: function () { _hwCode.applyHardware() } }
        ]
    }

    // Conflicts, Accepted Not bound and Browse.
    function _conflictsActions() {
        var P = win._idp
        var cmdWhy = qsTr("No command with that name in this tab.")
        var cmdArg = _rowArg(qsTr("The command's shown name."), function () { return _rowsCode.cmdNames() })
        return [
            { id: P + "conflict.goTo", text: qsTr("Go to"),
              args: _rowArg(qsTr("A command in a conflict, by shown name."), function () { return _conflictsCode.conflictCmdNames() }),
              run: function (a) { _conflictsCode.goToCommand(_conflictsCode.conflictId(a.row)) } },
            { id: P + "conflict.change", text: qsTr("Change"),
              args: _rowArg(qsTr("A command in a conflict, by shown name."), function () { return _conflictsCode.conflictCmdNames() }),
              run: function (a) { _conflictsCode.changeConflict(_conflictsCode.conflictId(a.row)) } },
            { id: P + "conflict.keepBoth", text: qsTr("Keep Both"),
              args: _rowArg(qsTr("The pair as shown: first command / second command."), function () { return conflictsView.pairNames() }),
              run: function (a) { conflictsView.keepBoth(a.row) } },
            { id: P + "conflict.undoKeep", text: qsTr("Undo"),
              args: _rowArg(qsTr("The accepted pair as shown: first command / second command."), function () { return conflictsView.acceptedNames() }),
              run: function (a) { conflictsView.undoKeep(a.row) } },
            { id: P + "unbound.accept", text: qsTr("Accept Not Bound"), args: cmdArg,
              run: function (a) {
                  var r = _rowsCode.cmdByRow(a.row)
                  if (!r) return { error: cmdWhy, code: "bad_args" }
                  if (!_rowsCode.isUnbound(r.cmd))
                      return { error: qsTr("%1 already has a key or button, or is already accepted.").arg(r.cmd.name),
                               code: "bad_args" }
                  _conflictsCode.acceptUnbound(r.cmd)
              } },
            { id: P + "unbound.acceptGroup", text: qsTr("Accept All Not Bound in This Group"),
              args: _rowArg(qsTr("The group's shown name."), function () { return _rowsCode.groupNames() }),
              run: function (a) {
                  if (_rowsCode.groupNames().indexOf(a.row) < 0)
                      return { error: qsTr("No group with that name in this tab."), code: "bad_args" }
                  _conflictsCode.acceptGroupUnbound(a.row)
              } },
            { id: P + "unbound.undo", text: qsTr("Undo"),
              args: _rowArg(qsTr("The accepted not-bound command's shown name."), function () { return conflictsView.unboundNames() }),
              run: function (a) {
                  if (!conflictsView.undoUnboundRow(a.row))
                      return { error: qsTr("No accepted not-bound command with that name."), code: "bad_args" }
              } },
            { id: P + "unbound.goTo", text: qsTr("Go to"),
              args: _rowArg(qsTr("The accepted not-bound command's shown name."), function () { return conflictsView.unboundNames() }),
              run: function (a) {
                  var id = _conflictsCode.unboundId(a.row)
                  if (!id) return { error: qsTr("No accepted not-bound command with that name."), code: "bad_args" }
                  _conflictsCode.goToCommand(id)
              } },
            { id: P + "folder.browse", text: qsTr("Browse\u2026"),
              args: [{ name: "path", type: "string", required: false,
                       about: qsTr("A folder to put in the box without opening the chooser.") }],
              run: function (a) { _filesCode.browseFolder(false, a.path) } },
            { id: P + "gameFolder.browse", text: qsTr("Browse\u2026"),
              args: [{ name: "path", type: "string", required: false,
                       about: qsTr("A folder to put in the box without opening the chooser.") }],
              run: function (a) { _filesCode.browseFolder(true, a.path) } }
        ]
    }

    function declare() {
        return _keybindsActions().concat(_viewActions(), _commandsActions(), _foldersActions(),
                                         _snapshotsActions(), _conflictsActions())
    }
}
