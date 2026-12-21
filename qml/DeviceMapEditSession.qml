// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's edit session: starting an edit, saving it, discarding or
// cancelling it, and the Save/Discard answers of a leave.
// Part of DialogDeviceMappingEditor.qml (_dmEdit); names it uses are the editor's.

import QtQuick
import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

QtObject {
    function enterEdit() {
        if (!canEnterEdit)
            return
        // Unsaved edits a crash left (put off with Not now) are offered
        // again: a new session would write over their copy, and Cancel
        // would delete it with their pictures. Restore starts Edit with them.
        if (offerRecovery())
            return
        _startEdit()
    }

    function _startEdit() {
        if (editing)
            return
        if (!sidesRestored)
            restoreSides()
        // (Pictures left by a session that never finished were put back by
        // loadLive.)
        try {
            loadLive()
        } catch (e) {
            console.warn("Device Mapping Editor loadLive failed", e)
        }
        var src = []
        try {
            src = JSON.parse(JSON.stringify(liveNodes || []))
        } catch (e2) {
            console.warn("Device Mapping Editor clone nodes failed", e2)
            src = []
        }
        workNodes = src
        hydrateOverlays(workNodes)
        // The print area, print setup and guides as this edit starts:
        // Cancel puts them back (07 Q1).
        _dmView.noteEditUiBase()
        editing = true
        // The map as the editor tidies it on loading is where this edit
        // starts (taken when the editor is done: noteSeeded).
        editBase = null
        _baseWanted = true
        fittedThisEdit = false
        fitHistAt = -1
        selectedId = ""
        Qt.callLater(function() {
            _dmPool.refreshReservoir()
            applyGridToEditor()
            hydrateOverlays((_ed() && _ed().nodes) ? _ed().nodes : workNodes)
        })
    }

    // keepMine: write over a change made elsewhere since this edit started
    // (the user chose Keep mine).
    function saveEdit(report, keepMine) {
        if (report === undefined)
            report = true
        // Changed elsewhere since this edit started: ask before writing over
        // it (07 Q6); nothing is written until the user chooses.
        if (!keepMine && targetName.length && filePartsNow() !== _fileParts) {
            saveOk = false
            _conflictReport = report
            _conflictAsking = true
            _saveGate.choose("Module File Changed",
                "Another window saved the module file while you were editing.\n\n"
                + "Keep Mine writes your edits over that change. Take Theirs drops your edits "
                + "and shows the file as it is now.",
                "Keep Mine", "Take Theirs")
            return false
        }
        var ed = _cardLoader.item ? _cardLoader.item.editorItem : null
        // A drag left open ends as its one Undo step before the map is
        // written, so it can't hold Undo in the next edit (07 S55a).
        if (ed && ed.stopGesture)
            ed.stopGesture()
        // A name or text still being typed (Ctrl+S) is saved with the rest.
        if (ed && ed.renameId)
            ed.commitRename()
        var nodes = []
        if (ed && ed.nodes)
            nodes = ed.nodes
        else if (workNodes)
            nodes = workNodes
        // Both planes are in the nodes (07 S111): no photo of its own.
        var doc = {
            kind: "control.hardware",
            device: targetName,
            space: "world",
            ui: _dmView.uiBag(),
            nodes: nodes
        }
        var payload = JSON.stringify(doc)
        if (!_hw.save(targetName, payload)) {
            saveOk = false
            if (report) {
                say((backend ? backend.lastWriteFailure() : "The file couldn't be written, so nothing was saved. Your changes are still open here."), true)
                if (backend)
                    backend.noteSave("The module file wasn't saved.")
            }
            return false
        }
        var check = parseDoc(_hw.load(targetName))
        if (!check || !check.nodes) {
            saveOk = false
            if (report) {
                say("Saved to the module file, but the program couldn't read it back to check it.", true)
                if (backend)
                    backend.noteSave("Saved the module file to " + _hw.path + ", but it couldn't be read back.")
            }
            return false
        }
        liveNodes = JSON.parse(JSON.stringify(nodes))
        _fileParts = filePartsNow()
        // Saved: later changes are compared with what was just saved.
        editBase = JSON.stringify(nodes)
        _baseWanted = false
        _dmView.noteEditUiBase()
        _dmRecovery.clearRecovery()
        hydrateOverlays(liveNodes)
        notePhoto(liveNodes)
        saveOk = true
        if (report) {
            say("Saved to the module file.")
            if (backend)
                backend.noteSave("Saved the module file to " + _hw.path)
        }
        return true
    }

    function noteSeeded() {
        var e = _ed()
        if (!editing || !_baseWanted || !e || !e.seeded)
            return
        _baseWanted = false
        editBase = JSON.stringify(e.nodes || [])
    }

    // Every way out of an edit without saving (Cancel, Discard, closing the
    // window or quitting with nothing unsaved): a drag left open stops
    // (07 S55a), the edit's own recovery copy goes, also when every change
    // was undone before the timer removed it (S32, S34), and so do the
    // pictures it added. Outside Edit, a copy left by a crash (put off with
    // Not now) keeps both; Edit offers that copy before it starts, so a
    // session's copy is one it wrote or restored.
    function endEditUnsaved() {
        if (!editing)
            return
        var e = _ed()
        if (e && e.stopGesture)
            e.stopGesture()
        if (_lastRecovery.length)
            _dmRecovery.clearRecovery()
        // Pictures this edit added go with its temporary folder; the
        // device's folder was never touched (07 S26, S107).
        _dmPictures.dropUnusedPictures()
    }

    // Take theirs: this edit goes (its added pictures with it) and the file
    // shows as it is now, with whatever background the other window saved.
    function takeTheirs() {
        discardEdit()
        loadLive(true)
    }

    function cancelEdit() {
        if (isDirty()) {
            askLeave("cancel")
            return
        }
        discardEdit()
    }

    function confirmLeaveSave() {
        _leaveAfterSave = true
        saveEdit()
        // The file changed elsewhere: Keep mine saves and then leaves.
        if (_conflictAsking)
            return
        _leaveAfterSave = false
        if (!saveOk)
            return
        finishLeave()
    }

    function confirmLeaveDiscard() {
        discardEdit()
        if (leaveKind === "switch")
            finishSwitch(pendingDevice)
        if (leaveKind === "blank")
            clearToBlank()
        if (leaveKind === "close" || leaveKind === "appquit") {
            _allowClose = true
            close()
        }
        if (leaveKind === "appquit")
            Qt.quit()
    }
}
