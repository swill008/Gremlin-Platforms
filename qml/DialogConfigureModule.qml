// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.UI
import "helpers.js" as Helpers
import "confirm.js" as Confirm
import Gremlin.Menus
import "window_actions.js" as WindowActions
import "row_lookup.js" as RowLookup

ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _win

    // Opens at the size it was left at (capped to the screen).
    ToolWindowMemory {
        id: _sizeMemory
        host: _win
        // OSC's window has its own size, tall enough for the whole Server tab (64).
        name: _driver.isOsc ? "moduleSetupOsc" : "moduleSetup"
        defaultWidth: Style.fitWidth(Style.dp(_driver.isOsc ? 1200 : 980), Screen)
        defaultHeight: Style.fitHeight(Style.dp(_driver.isOsc ? 900 : 640), Screen)
    }

    property string direction: "source"
    property string deviceName: ""
    property string deviceGuid: ""
    property string photoUrl: ""
    // An output's Import Image: the picture kept in this window's edit (its
    // reference, "pictures/<file>"), its bottom background picture on Save.
    property string stagedPhoto: ""
    // An input module's Device Image (03 S52): the picture Add Image… /
    // Change Image… keeps in this window's edit, and a Remove Image waiting
    // for Save; nothing reaches the device's folder until Save.
    readonly property bool isInput: direction !== "dest"
    property string stagedImage: ""
    property bool imageRemoved: false
    property bool savedHasImage: false
    readonly property bool hasImage: stagedImage.length > 0 || (savedHasImage && !imageRemoved)
    property var moduleModel: null

    property string moduleFileLabel: ""
    property string moduleFileMessage: ""
    property bool claimDirty: false
    property bool allowClose: false
    // OSC Setup's tab to show ("Feedback"; the OSC page's "Feedback
    // settings…", 09 S154).
    property string oscTab: ""
    onOscTabChanged: if (_oscTabs.item && oscTab.length) _oscTabs.item.showTab(oscTab)

    // For the main window's quit: unsaved edits this window would ask about.
    function hasUnsavedWork() {
        return claimDirty && !allowClose
    }
    property string saveIntent: "close"
    property string pendingFileSlug: ""
    property var moduleFileChoices: []
    property bool _moduleFileQuiet: false

    function refreshModuleFileLabel() {
        if (!moduleModel || !deviceName.length) {
            moduleFileLabel = ""
            moduleFileChoices = []
            return
        }
        // 03 S54: the device's folder name, "(not saved yet)" when it has
        // no module file there.
        var folder = String(moduleModel.moduleFileFor(deviceGuid, deviceName) || "")
        var saved = moduleModel.moduleFileExists(deviceGuid, deviceName)
        var names = moduleModel.moduleFileNames(deviceGuid, deviceName) || []
        var choices = []
        var i
        moduleFileLabel = saved && folder.length ? folder : "(not saved yet)"
        // "Import from": the other devices' folders (03 S58).
        for (i = 0; i < names.length; i++) {
            var item = String(names[i] || "")
            if (!item.length)
                continue
            choices.push(item)
        }
        _moduleFileQuiet = true
        moduleFileChoices = choices
        if (_moduleFilePick)
            _moduleFilePick.currentIndex = -1
        _moduleFileQuiet = false
    }

    function reloadModuleControls() {
        if (_hw.setDeviceGuid)
            _hw.setDeviceGuid(deviceGuid)
        _driver.loadDevice(deviceGuid, deviceName)
        showDamage()
        claimDirty = false
        stagedImage = ""
        imageRemoved = false
        showSavedPhoto()
    }

    // The device's photo as saved (07 S127: its device image first).
    function showSavedPhoto() {
        savedHasImage = isInput && _hw.hasDeviceImage(deviceName)
        var url = _hw.profilePhotoUrl(deviceName)
        photoUrl = url.length ? (url.split("?")[0] + "?t=" + Date.now()) : ""
    }

    // No width/height binding: ToolWindowMemory sets the size once when
    // the window opens (saved size, or its default fitted to the screen);
    // a binding on Screen would re-run on another screen and undo it.
    minimumWidth: Style.fitWidth(Style.dp(800), Screen)
    minimumHeight: Style.fitHeight(Style.dp(480), Screen)
    title: direction === "dest" ? "Output Module Setup"
         : _driver.isOsc ? "OSC Module Setup" : "Input Module Setup"
    color: Style.background
    U.Universal.theme: Style.theme
    flags: Qt.Dialog | Qt.WindowTitleHint | Qt.WindowCloseButtonHint | Qt.WindowSystemMenuHint
    modality: Qt.NonModal

    // Stick HID often synthesizes Esc/Return. Do not let those click Cancel/Save.
    // Esc in a text box does nothing here either (01 S134).
    property bool leaveTextOnEscape: false
    Shortcut { sequence: "Esc"; onActivated: {} }
    // Undo and Redo for the checks and names (a name being typed keeps its
    // own Ctrl+Z). On Windows StandardKey.Redo is Ctrl+Y and Ctrl+Shift+Z;
    // listing either again makes that key ambiguous and it never fires.
    Shortcut { sequences: [StandardKey.Undo]; onActivated: _win._act("moduleSetup.undo") }
    Shortcut { sequences: [StandardKey.Redo]; onActivated: _win._act("moduleSetup.redo") }
    Shortcut { sequence: "Return"; onActivated: {} }
    Shortcut { sequence: "Enter"; onActivated: {} }

    // Made by ModelFactory, freed with this window (memory-qml-factory.md).
    readonly property HardwareProfile _hw: HardwareProfile {}
    readonly property DriverInputModel _driver: DriverInputModel {}
    Connections {
        target: _driver
        function onUserEdited() { claimDirty = true }
        // One row's checkbox or name changed: one step (a press selects too).
        function onDataChanged(topLeft, bottomRight, roles) {
            if (_win._stepping || !topLeft || !bottomRight)
                return
            // Select All / Clear All: every row at once, one step (80).
            if (topLeft.row !== bottomRight.row) {
                if (roles.indexOf(Qt.UserRole + 4) >= 0)
                    _win.noteStep(_driver.data(topLeft, Qt.UserRole + 4) ? "All selected" : "All cleared")
                return
            }
            var row = topLeft.row
            var label = _win.rowLabel(row)
            if (roles.indexOf(Qt.UserRole + 4) >= 0) {
                var claimed = _driver.data(topLeft, Qt.UserRole + 4)
                _win.noteStep(label + (claimed ? " claimed" : " removed"))
            } else if (roles.indexOf(Qt.UserRole + 5) >= 0) {
                var name = String(_driver.data(topLeft, Qt.UserRole + 5) || "")
                _win.noteStep(name.length ? label + " named " + name : label + " name cleared")
            }
        }
        // A key pressed that wasn't listed is added selected.
        function onRowsInserted(parent, first) {
            if (!_win._stepping)
                _win.noteStep(_win.rowLabel(first) + " claimed")
        }
        // Another device (or one loaded again): its steps start again (03 S43).
        function onUndoChanged() {
            if (!_driver.canUndo && !_driver.canRedo)
                _win.forgetSteps()
        }
    }

    Component.onCompleted: {
        _declare()
        if (_hw.setDeviceGuid)
            _hw.setDeviceGuid(deviceGuid)
        // A picture imported in a session that never finished (the program
        // closed first) was never saved: the saved one goes back. Only with
        // this window's own safety copy (the Device Mapping Editor keeps its own).
        _hw.cancelEditFor(deviceName, "setup")
        _driver.loadDevice(deviceGuid, deviceName)
        claimDirty = false
        _win.savedHasImage = isInput && _hw.hasDeviceImage(deviceName)
        _win.photoUrl = _hw.profilePhotoUrl(deviceName)
        showDamage()
        // Only now is it known that the window is OSC's.
        if (_driver.isOsc)
            _sizeMemory.restore()
    }

    // A damaged module file is said here, in this window (35).
    function showDamage() {
        var why = String(_hw.moduleDamage(deviceName) || "")
        _damagedNotice.show(why.length
            ? (deviceName.length ? deviceName + "'s" : "This device's") + " module file is damaged."
            : "", true)
    }

    // Import Image keeps the picture in this window's edit (its temporary
    // folder, "setup"); the device's folder is not touched until Save, so
    // Cancel leaves nothing behind (03 S52, 07 S107).
    function stashPhoto() {
        _hw.beginEditFor(deviceName, "setup")
    }

    // A chosen file that is not a picture is refused with the store's own words,
    // in a notice that is not a save failure (32).
    function pictureRefused(src) {
        var why = String(_hw.pictureRefusal(src) || "")
        _pictureNotice.show(why, true)
        return why.length > 0
    }

    function importPhoto(src) {
        if (pictureRefused(src))
            return
        stashPhoto()
        var ref = _hw.keepPhoto(deviceName, src)
        if (!ref.length)
            return
        stagedPhoto = ref
        photoUrl = _hw.imageUrl(ref)
        claimDirty = true
    }

    // Add Image… / Change Image… (input modules, 03 S52): the picture waits
    // in this window's edit until Save.
    function addImage(src) {
        if (pictureRefused(src))
            return
        stashPhoto()
        var ref = _hw.keepImage(deviceName, src)
        if (!ref.length)
            return
        stagedImage = ref
        imageRemoved = false
        photoUrl = _hw.imageUrl(ref)
        claimDirty = true
    }

    // Remove Image: waits for Save; the preview shows the photo the device
    // will have without it (07 S127).
    function removeImage() {
        stagedImage = ""
        imageRemoved = savedHasImage
        var url = _hw.generatedPhotoUrl(deviceName)
        photoUrl = url.length ? (url.split("?")[0] + "?t=" + Date.now()) : ""
        claimDirty = true
    }

    // Saved (or the file deleted): the edit is over. After a save the
    // edit was committed by saveClaim; this only drops what is left.
    function dropPhotoStash() {
        _hw.commitEditFor(deviceName, "setup")
        stagedPhoto = ""
        stagedImage = ""
        imageRemoved = false
        showSavedPhoto()
    }

    function putPhotoBack() {
        stagedPhoto = ""
        var changed = stagedImage.length > 0 || imageRemoved
        stagedImage = ""
        imageRemoved = false
        if (!_hw.cancelEditFor(deviceName, "setup") && !changed)
            return
        showSavedPhoto()
    }

    function commitModule() {
        // The picture kept in the edit: this save copies it into the
        // device's folder and names it, in the same write as the claims
        // (one History entry, 03 S52, 07 S107). An input module's is its
        // device image (or its removal); an output's Import Image its
        // bottom background picture.
        var saved = isInput
            ? _driver.saveClaim(deviceName, direction, stagedImage, imageRemoved)
            : _driver.saveClaim(deviceName, direction, stagedPhoto, false)
        if (!saved) {
            _saveGate.announce(false, _driver.saveBlockedReason()
                               || (backend ? backend.lastWriteFailure() : "The file couldn't be written, so nothing was saved. Your changes are still open here."))
            if (backend)
                backend.noteSave("The module file wasn't saved.")
            return false
        }
        // Saved: the photo this session started with is no longer needed.
        dropPhotoStash()
        // A good save leaves a readable file: the damaged line goes (35).
        showDamage()
        var profilePath = backend ? backend.profilePath() : ""
        // A profile save would leave out unfinished actions without asking:
        // keep the profile unsaved and say so; the main window's Save asks.
        var unfinished = (direction === "dest" && profilePath !== "") ? backend.unfinishedActions() : []
        if (unfinished.length) {
            if (moduleModel && moduleModel.notifyClaims)
                moduleModel.notifyClaims()
            claimDirty = false
            refreshModuleFileLabel()
            _saveGate.announce(true, "Saved to the module file. The profile wasn't saved because "
                + (unfinished.length === 1 ? "1 action isn't" : unfinished.length + " actions aren't")
                + " finished. Save the profile from the main window to choose what to do.")
            backend.noteSave("Saved the module file to " + _driver.lastSavedPath() + ". The profile wasn't saved, because some actions aren't finished.")
            return true
        }
        if (direction === "dest" && profilePath !== "" && backend.charactersReplaced()) {
            // The profile would be written with placeholders (04 S110): the main window's
            // Save asks; keep the profile unsaved and say so.
            if (moduleModel && moduleModel.notifyClaims)
                moduleModel.notifyClaims()
            claimDirty = false
            refreshModuleFileLabel()
            _saveGate.announce(true, "Saved to the module file. The profile wasn't saved, because it was opened with characters that couldn't be read. Save the profile from the main window to choose what to do.")
            backend.noteSave("Saved the module file to " + _driver.lastSavedPath() + ". The profile wasn't saved, because it holds replaced characters.")
            return true
        }
        if (direction === "dest" && profilePath !== "") {
            if (!backend.saveProfile(profilePath)) {
                // The profile may be written with another of its files not
                // (04 S13): then that message names the file.
                var problem = backend.saveProblem()
                var notWritten = problem !== "" ? problem : "The profile wasn't saved."
                _saveGate.announce(false, "Saved to the module file. " + notWritten)
                backend.noteSave("Saved the module file to " + _driver.lastSavedPath() + ". " + notWritten)
                return false
            }
        }
        if (moduleModel && moduleModel.notifyClaims)
            moduleModel.notifyClaims()
        claimDirty = false
        refreshModuleFileLabel()
        if (backend) {
            var note = "Saved the module file to " + _driver.lastSavedPath()
            if (direction === "dest" && profilePath !== "")
                note += ". Saved the profile to " + profilePath
            backend.noteSave(note)
        }
        // No "Saved" box: the status bar says it (70). What the box's OK did, closing the
        // window after Save Module or Save from the close question, is done here.
        if (saveIntent === "close" || saveIntent === "stay") {
            allowClose = true
            _win.close()
        }
        return true
    }

    // 01 S143: the Undo / Redo pair says what the last change was. Each
    // step of _driver is one edit of one row (a checkbox, a name, a key added),
    // so the names are kept here beside its steps.
    property var _undoNames: []
    property var _redoNames: []
    property string lastChangeText: ""
    property string undoneText: ""
    property bool _stepping: false


    // Declared actions (13 S119-S125): this window's key is "moduleSetup".
    property string _actions: ""
    function _act(id, args) { return Commands.runOwn(_actions, id, args || {}) }
    // A control's own key: its kind and number ("axis:1"), unique where the shown label
    // may repeat. A click passes this key, never the shown label (13 S124, T7).
    function _controlKey(row) {
        var kind = _driver.data(_driver.index(row, 0), Qt.UserRole + 1)
        var id = _driver.data(_driver.index(row, 0), Qt.UserRole + 2)
        return String(kind || "") + ":" + String(id === undefined || id === null ? "" : id)
    }
    function _controlKeyOf(i) { return _win._controlKey(i) }
    // The row a key or shown label names (the shared lookup; throws not_found, or
    // bad_args when several controls are called that).
    function _controlRow(name) {
        return RowLookup.find(RowLookup.indices(_list.count), name, _controlKeyOf, rowLabel)
    }
    function _controlKnown(name) {
        return RowLookup.ask(RowLookup.indices(_list.count), name, _controlKeyOf, rowLabel)
    }
    function _openHistory() {
        Helpers.createComponent("DialogHistory.qml", {
            filter: JSON.stringify({
                deviceId: String(moduleModel ? moduleModel.deviceIdFor(deviceGuid, deviceName) : ""),
                deviceName: deviceName
            }),
            filterLabel: deviceName
        })
    }
    function _askDeleteFile() {
        if (!moduleModel)
            return
        Confirm.ask(_win, {
            title: "Delete " + deviceName + "'s module file?",
            text: "This file holds the device's claimed inputs, calibration and device map. "
                + "The program first keeps an autosave (\"Autosave: module file deleted\") in the Device Library, and deletes nothing if it can't. "
                + "The device's images stay.",
            undoable: true,
            action: "Delete File",
            onAccept: function() {
                var message = moduleModel.deleteModuleFile(deviceGuid, deviceName)
                _win.showFileMessage(message, message.length > 0, false)
                refreshModuleFileLabel()
                if (!message.length) {
                    // The file is gone (its pictures stay, 03
                    // Q14): a kept starting photo must not come
                    // back later.
                    dropPhotoStash()
                    reloadModuleControls()
                }
            }
        })
    }
    function _declare() {
        _actions = Commands.openWindow(_win, "moduleSetup")
        var hasList = function() { return _list.count > 0 }
        Commands.defineActions(_actions, [
            { id: "moduleSetup.image", text: "Add or change the image",
              run: function() { _imageDialog.open() } },
            { id: "moduleSetup.removeImage", text: "Remove Device Image",
              enabled: function() { return isInput && hasImage },
              reason: function() { return "The device has no image." },
              run: function() { _win.removeImage() } },
            { id: "moduleSetup.claim", text: "Claim a control",
              args: [{ name: "row", type: "string", required: true, about: "The control's key (axis:1) or its shown label when only one is called that.",
                       choices: function() { return RowLookup.choices(RowLookup.indices(_list.count), _controlKeyOf, rowLabel) } },
                     { name: "on", type: "bool", required: true, about: "True to claim the control." }],
              enabled: function(a) { return !_driver.isOsc && _win._controlKnown(a.row) },
              reason: function(a) { return _driver.isOsc ? "OSC inputs aren't claimed." : "No control called " + a.row + "." },
              run: function(a) {
                  claimDirty = true
                  _driver.setClaimed(_win._controlRow(a.row), !!a.on)
              } },
            { id: "moduleSetup.moduleFile", text: "Module File",
              run: function() {
                  refreshModuleFileLabel()
                  _win.showFileMessage("", false, false)
                  _moduleFileDialog.open()
              } },
            { id: "moduleSetup.moduleFile.close", text: "Close the Module File box",
              enabled: function() { return _moduleFileDialog.opened },
              reason: function() { return "The Module File box is not open." },
              run: function() { _moduleFileDialog.close() } },
            { id: "moduleSetup.history", text: "History",
              enabled: function() { return deviceName.length > 0 },
              reason: function() { return "The device has no name yet." },
              run: function() { _win._openHistory() } },
            { id: "moduleSetup.undo", text: "Undo",
              enabled: function() { return _driver.canUndo },
              reason: function() { return "Nothing to undo." },
              run: function() { _win.undoEdit() } },
            { id: "moduleSetup.redo", text: "Redo",
              enabled: function() { return _driver.canRedo },
              reason: function() { return "Nothing to redo." },
              run: function() { _win.redoEdit() } },
            { id: "moduleSetup.cancel", text: "Cancel",
              run: function() { _win.close() } },
            { id: "moduleSetup.save", text: "Save Module",
              run: function() { saveIntent = "stay"; commitModule() } },
            { id: "moduleSetup.selectAll", text: "Select All",
              enabled: hasList, reason: function() { return "There are no controls listed." },
              run: function() { _driver.setAllClaimed(true) } },
            { id: "moduleSetup.clearAll", text: "Clear All",
              enabled: hasList, reason: function() { return "There are no controls listed." },
              run: function() { _driver.setAllClaimed(false) } },
            { id: "moduleSetup.browseFile", text: "Browse for File",
              run: function() { _moduleLoadDialog.open() } },
            { id: "moduleSetup.openFolder", text: "Open Modules Folder",
              run: function() { if (moduleModel) Qt.openUrlExternally(moduleModel.mapsFolderUrl()) } },
            { id: "moduleSetup.deleteFile", text: "Delete File",
              destructive: true, undoable: true,
              enabled: function() { return !!moduleModel },
              reason: function() { return "The module is not loaded." },
              run: function() { _win._askDeleteFile() } },
            { id: "moduleSetup.undoImport", text: "Undo the Import",
              enabled: function() { return _win._importUndoOffered },
              reason: function() { return "No import to undo." },
              run: function() { _win.undoImport() } }
        ])
    }
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)

    function rowLabel(row) {
        // The "label" role (ui driver_input_window.rs, DriverInputModel roles).
        return String(_driver.data(_driver.index(row, 0), Qt.UserRole + 3) || "")
    }

    function noteStep(text) {
        var names = _undoNames.slice()
        names.push(text)
        // As many as the model keeps (DriverInputModel.UNDO_STEPS).
        _undoNames = names.slice(-100)
        _redoNames = []
        lastChangeText = "Last change: " + text
        undoneText = ""
    }

    function forgetSteps() {
        _undoNames = []
        _redoNames = []
        lastChangeText = ""
        undoneText = ""
    }

    function undoEdit() {
        if (!_driver.canUndo)
            return
        _stepping = true
        _driver.undo()
        _stepping = false
        var names = _undoNames.slice()
        var text = names.pop()
        _undoNames = names
        if (text) {
            _redoNames = _redoNames.concat([text])
            undoneText = "Undone: " + text
        }
        lastChangeText = names.length ? "Last change: " + names[names.length - 1] : ""
    }

    function redoEdit() {
        if (!_driver.canRedo)
            return
        _stepping = true
        _driver.redo()
        _stepping = false
        var names = _redoNames.slice()
        var text = names.pop()
        _redoNames = names
        if (text) {
            _undoNames = _undoNames.concat([text])
            lastChangeText = "Last change: " + text
        }
        undoneText = ""
    }

    // 01 S142: the Module File window's message line. An import's Undo
    // link stays until the next message, its × or closing that window
    // (03 S59: then the import is kept).
    property bool _importUndoOffered: false

    function showFileMessage(text, failed, undoable) {
        _dropImportUndo()
        moduleFileMessage = text
        if (undoable) {
            _importUndoOffered = true
            _fileMessage.show(text, failed, "Undo", _win.undoImport)
        } else {
            _fileMessage.show(text, failed)
        }
    }

    function _dropImportUndo() {
        if (!_importUndoOffered)
            return
        _importUndoOffered = false
        if (moduleModel)
            moduleModel.dropImportUndo(deviceGuid, deviceName)
    }

    function undoImport() {
        if (!moduleModel)
            return
        // A file saved again since the import (08 Q5, question 37 a): ask first.
        var question = moduleModel.importUndoQuestion(deviceGuid, deviceName)
        if (question.length) {
            _importUndoGate.confirmThen("Undo the Import?", question, "Undo",
                                        function() { _undoImportNow(true) }, null, true)
            return
        }
        _undoImportNow(false)
    }

    function _undoImportNow(anyway) {
        _importUndoOffered = false
        if (!moduleModel)
            return
        var message = anyway ? moduleModel.undoLastImportAnyway(deviceGuid, deviceName)
                             : moduleModel.undoLastImport(deviceGuid, deviceName)
        var ok = message.indexOf("Undone") === 0
        refreshModuleFileLabel()
        if (ok)
            reloadModuleControls()
        showFileMessage(message, !ok, false)
    }

    function showImportResult(message) {
        var failed = message.indexOf("Imported ") !== 0
        refreshModuleFileLabel()
        if (!failed)
            reloadModuleControls()
        var undoable = !failed && moduleModel && moduleModel.importCanUndo(deviceGuid, deviceName)
        if (!_moduleFileDialog.opened)
            _moduleFileDialog.open()
        showFileMessage(message, failed, !!undoable)
    }

    function applyPendingFile() {
        if (!pendingFileSlug.length || !moduleModel)
            return
        var message = moduleModel.importModuleFile(deviceGuid, deviceName, pendingFileSlug, direction)
        pendingFileSlug = ""
        showImportResult(message)
    }

    onClosing: function(close) {
        if (!claimDirty || allowClose)
            return
        close.accepted = false
        saveIntent = "close"
        _saveGate.detail = "Checks, names, and the device image on this screen are not saved. Close without saving and they will be lost."
        _saveGate.ask()
    }

    // 01 S143: opens in the last folder a picture was chosen from.
    FilePicker {
        id: _imageDialog
        kind: "picture"
        mode: "open"
        title: isInput ? "Choose Device Image" : "Choose Background Image"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.bmp)"]
        folder: _hw.imagesFolderUrl()
        onPicked: (selected) => {
            if (_win.isInput)
                _win.addImage(String(selected))
            else
                _win.importPhoto(String(selected))
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(12)
        spacing: Style.dp(10)

        RunningNote { appliesAtOnce: true }

        MessageLine {
            id: _damagedNotice
            objectName: "moduleDamagedNotice"
            Layout.fillWidth: true
        }

        MessageLine {
            id: _pictureNotice
            objectName: "modulePictureNotice"
            Layout.fillWidth: true
        }

        Label {
            text: deviceName.length ? deviceName : "Unnamed device"
            font.pixelSize: Style.dp(16)
            font.bold: true
        }

        // A device that isn't plugged in is edited from what the program knows of it (03 S150).
        // The line takes the place of "Press a control ...", which it can't do.
        NotConnectedNote {
            Layout.fillWidth: true
            shown: _driver.notConnected
        }

        Label {
            visible: !_driver.notConnected
            // An output can't be pressed: its controls are selected. A pressed
            // key is found (or added) and selected (_on_key).
            text: direction === "dest"
                ? "Select each output this module can use. Clear one to free it."
                : _driver.isOsc
                ? "Your OSC inputs and the settings for receiving and sending. Inputs are added on the OSC page."
                : deviceName.toLowerCase() === "keyboard"
                ? "Press a key to find it and add it to this module. Clear it to remove it."
                : "Press a control on the device to add it to this module. Clear it to remove it."
            color: Style.fgMuted
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        RowLayout {
            Layout.fillWidth: true
            // OSC's inputs keep a band above its settings tabs.
            Layout.fillHeight: !_driver.isOsc
            Layout.preferredHeight: _driver.isOsc ? Style.dp(200) : -1
            spacing: Style.dp(12)

            Rectangle {
                Layout.preferredWidth: Style.dp(320)
                Layout.fillHeight: true
                color: Style.bgCard
                border.color: Style.line
                radius: Style.dp(4)

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Style.dp(8)
                    Label {
                        visible: isInput
                        text: "Device Image"
                        font.bold: true
                    }
                    Image {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        source: photoUrl
                        fillMode: Image.PreserveAspectFit
                        visible: photoUrl && photoUrl.length
                    }
                    Label {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        visible: !(photoUrl && photoUrl.length)
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        wrapMode: Text.WordWrap
                        color: Style.fgMuted
                        text: isInput ? "No device image.\nAdd Device Image…"
                                      : "No device image.\nAdd Background Image…"
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
                        Button {
                            objectName: "moduleSetupImage"
                            actionId: "moduleSetup.image"
                            text: !isInput ? "Add Background Image…"
                                : hasImage ? "Change Device Image…" : "Add Device Image…"
                            onClicked: _win._act("moduleSetup.image")
                        }
                        Button {
                            objectName: "moduleSetupRemoveImage"
                            actionId: "moduleSetup.removeImage"
                            visible: isInput && hasImage
                            text: "Remove Device Image"
                            onClicked: _win._act("moduleSetup.removeImage")
                        }
                    }
                }
            }

            Frame {
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Only the selected controls are known (03 S151): the line says so above the list.
                Label {
                    id: _partialList
                    objectName: "moduleListPartial"
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.margins: Style.dp(8)
                    visible: !_driver.listComplete && _list.count > 0
                    height: visible ? implicitHeight : 0
                    wrapMode: Text.WordWrap
                    color: Style.fgMuted
                    text: "Connect this device to view its full controls."
                }

                ListView {
                    id: _list
                    anchors.top: _partialList.bottom
                    anchors.topMargin: _partialList.visible ? Style.dp(4) : 0
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    clip: true
                    model: _driver
                    currentIndex: -1
                    highlightMoveDuration: 80
                    Connections {
                        target: _driver
                        function onRowActivated(row) {
                            _list.currentIndex = row
                            _list.positionViewAtIndex(row, ListView.Contain)
                        }
                    }
                    delegate: Rectangle {
                        width: ListView.view.width
                        height: Style.dp(34)
                        color: model.lit ? Style.okFill : (index === _list.currentIndex ? Style.bgRaised : "transparent")

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Style.dp(4)
                            anchors.rightMargin: Style.dp(8)
                            spacing: Style.dp(8)

                        // OSC is always let through at Run, so it has no claims (03 S42a).
                        CheckBox {
                            objectName: "moduleClaimBox_" + index
                            visible: !_driver.isOsc
                            actionId: "moduleSetup.claim"
                            checked: model.claimed
                            onClicked: _win._act("moduleSetup.claim", { row: _win._controlKey(index), on: checked })
                        }
                        Label {
                            text: model.label
                            Layout.preferredWidth: Style.dp(120)
                            color: model.lit ? Style.okTextStrong : Style.foreground
                        }
                        TextField {
                            Layout.fillWidth: true
                            text: model.friendly
                            placeholderText: "Friendly name"
                            objectName: "moduleFriendlyName_" + index
                            onEditingFinished: {
                                claimDirty = true
                                _driver.setFriendly(index, text)
                            }
                        }
                        }
                    }
                    ScrollBar.vertical: ScrollBar {}
                }
                EmptyState {
                    objectName: "moduleNoControls"
                    anchors.centerIn: parent
                    visible: _list.count === 0
                    width: parent.width - Style.dp(24)
                    text: _driver.isOsc
                          ? "Add inputs on the OSC page."
                          : deviceName.toLowerCase() === "keyboard"
                          ? "Press a key to add it."
                          : "This device isn't reporting any controls. If it's a stick, check that Windows can see it in Set up USB game controllers."
                }
            }
        }

        // OSC's settings (its own file, D-09-OSC-FILE point 4) as tabs
        // (D-09-OSC-TABS): they take the rest of the window and each tab
        // scrolls on its own. Saved as they are changed, not by Save Module.
        Loader {
            id: _oscTabs
            objectName: "oscSetupLoader"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: Style.dp(220)
            active: _driver.isOsc
            visible: active
            source: "OscSetupTabs.qml"
            onLoaded: if (_win.oscTab.length) item.showTab(_win.oscTab)
        }

        RowLayout {
            Layout.fillWidth: true
            Button {
                actionId: "moduleSetup.moduleFile"
                text: "Module File"
                focusPolicy: Qt.NoFocus
                onClicked: _win._act("moduleSetup.moduleFile")
            }
            // This device's saved changes (Tools > History).
            Button {
                objectName: "moduleHistory"
                actionId: "moduleSetup.history"
                text: "History"
                focusPolicy: Qt.NoFocus
                enabled: deviceName.length > 0
                // By the device's id (twin sticks share a name); entries
                // from before device folders by its name (08 S43).
                onClicked: _win._act("moduleSetup.history")
            }
            // 01 S143: Undo / Redo with the last change beside them.
            UndoBar {
                id: _undoBar
                objectName: "moduleUndoBar"
                canUndo: _driver.canUndo
                canRedo: _driver.canRedo
                undoTip: "Undo (Ctrl+Z)"
                redoTip: "Redo (Ctrl+Y)"
                lastChange: _win.lastChangeText
                undone: _win.undoneText
                undoActionId: "moduleSetup.undo"
                redoActionId: "moduleSetup.redo"
                onUndo: _win._act("moduleSetup.undo")
                onRedo: _win._act("moduleSetup.redo")
            }
            Button {
                actionId: "moduleSetup.cancel"
                text: "Cancel"
                focusPolicy: Qt.NoFocus
                onClicked: _win._act("moduleSetup.cancel")
            }
            Button {
                actionId: "moduleSetup.save"
                // Output modules keep their claims in the profile too.
                text: direction === "dest" && backend && backend.profilePath() !== ""
                    ? "Save Module and Profile" : "Save Module"
                focusPolicy: Qt.NoFocus
                onClicked: _win._act("moduleSetup.save")
            }
            // Select All and Clear All sit at the bottom right (80).
            Item { Layout.fillWidth: true }
            // Only the checkboxes on screen change; Save Module writes them (80).
            Button {
                objectName: "moduleSelectAll"
                actionId: "moduleSetup.selectAll"
                text: "Select All"
                focusPolicy: Qt.NoFocus
                enabled: _list.count > 0
                onClicked: _win._act("moduleSetup.selectAll")
            }
            Button {
                objectName: "moduleClearAll"
                actionId: "moduleSetup.clearAll"
                text: "Clear All"
                focusPolicy: Qt.NoFocus
                enabled: _list.count > 0
                onClicked: _win._act("moduleSetup.clearAll")
            }
        }
    }

    Dialog {
        id: _moduleFileDialog
        title: "Module File"
        modal: true
        anchors.centerIn: parent
        width: Style.dp(460)
        padding: Style.dp(16)

        contentItem: ColumnLayout {
            spacing: Style.dp(10)
            Label {
                text: "Device folder"
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
            }
            Label {
                objectName: "moduleFileLabel"
                Layout.fillWidth: true
                text: moduleFileLabel.length ? moduleFileLabel : "(not saved yet)"
                wrapMode: Text.WordWrap
                font.pixelSize: Style.dp(14)
            }
            Label {
                Layout.fillWidth: true
                text: "Import copies the chosen file into this device's module file. The chosen file stays where it is, "
                    + "and the previous module file is kept in the device folder's imported folder."
                color: Style.fgMuted
                wrapMode: Text.WordWrap
                font.pixelSize: Style.dp(12)
            }
            Label {
                text: "Import from"
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
            }
            ComboBox {
                id: _moduleFilePick
                objectName: "moduleFilePick"
                Layout.fillWidth: true
                model: moduleFileChoices
                onActivated: function(index) {
                    if (_moduleFileQuiet || !moduleModel)
                        return
                    // Another device's folder name (store.resolve_import_source).
                    var slug = String(currentText || "")
                    if (claimDirty) {
                        pendingFileSlug = slug
                        saveIntent = "file"
                        _saveGate.detail = "You haven't saved the selections on this screen. If you import now, they'll be lost."
                        _saveGate.ask()
                        return
                    }
                    pendingFileSlug = slug
                    applyPendingFile()
                }
            }
            Button {
                actionId: "moduleSetup.browseFile"
                text: "Browse for File"
                Layout.fillWidth: true
                onClicked: _win._act("moduleSetup.browseFile")
            }
            Button {
                actionId: "moduleSetup.openFolder"
                text: "Open Modules Folder"
                Layout.fillWidth: true
                onClicked: _win._act("moduleSetup.openFolder")
            }
            // 01 S140: the red button, and the shared question.
            DangerButton {
                objectName: "moduleDeleteFile"
                actionId: "moduleSetup.deleteFile"
                text: "Delete File"
                Layout.fillWidth: true
                onClicked: _win._act("moduleSetup.deleteFile")
            }
            // 01 S142: what an import, its Undo or Delete File did.
            MessageLine {
                id: _fileMessage
                undoActionId: "moduleSetup.undoImport"
                objectName: "moduleFileMessage"
                Layout.fillWidth: true
                // Its × ends an import's Undo, as a new message does.
                onTextChanged: {
                    if (text.length === 0)
                        _win._dropImportUndo()
                }
            }
        }
        // The program's own Close button (an action), not Qt's stock one.
        footer: RowLayout {
            Item { Layout.fillWidth: true }
            Button {
                objectName: "moduleFileClose"
                actionId: "moduleSetup.moduleFile.close"
                text: "Close"
                Layout.margins: Style.dp(8)
                onClicked: _win._act("moduleSetup.moduleFile.close")
            }
        }
        // Closing it keeps the import: its Undo goes (03 S59).
        onClosed: _win._dropImportUndo()
    }

    // 01 S143: opens in the last folder a module file was chosen from
    // (else the device's imported folder, 03 S58).
    FilePicker {
        id: _moduleLoadDialog
        kind: "module-file"
        mode: "open"
        title: "Choose Module File"
        nameFilters: ["Module files (*.json)"]
        folder: moduleModel ? moduleModel.importedFolderUrl(deviceGuid, deviceName) : ""
        onPicked: (selected) => {
            if (!moduleModel)
                return
            // Unsaved selections: the same question as Import from (03 S61).
            pendingFileSlug = String(selected)
            if (claimDirty) {
                saveIntent = "file"
                _saveGate.detail = "You haven't saved the selections on this screen. If you import now, they'll be lost."
                _saveGate.ask()
                return
            }
            applyPendingFile()
        }
    }

    // Undo of an import whose files were saved again since: asks first (question 37 a).
    DismissibleDialog { id: _importUndoGate }

    DismissibleDialog {
        id: _saveGate
        onSaveChosen: {
            if (!_win.commitModule())
                return
            if (saveIntent === "file")
                applyPendingFile()
        }
        onDiscardChosen: {
            claimDirty = false
            _win.putPhotoBack()
            if (saveIntent === "close") {
                allowClose = true
                _win.close()
            } else if (saveIntent === "file") {
                applyPendingFile()
            }
        }
        onCancelled: refreshModuleFileLabel()
        onAcknowledged: {
            if (claimDirty)
                return
            if (saveIntent === "close" || saveIntent === "stay") {
                allowClose = true
                _win.close()
            }
        }
    }
}
