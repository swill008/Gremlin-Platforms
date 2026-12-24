// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's profile steps: New, Save, Save As (asking about unfinished actions first),
// Recent, the unsaved-changes question before a step, the save result and the quit.
// Part of Main.qml (_mainSave); names it uses are the window's, found through the window's context.

import QtQuick

QtObject {
    // Same as opening a profile: asks only when there is something to lose,
    // and offers Save.
    // The open panes and drafts ask first, then the profile (01 S71), as
    // Load and Recent do.
    function requestNewProfile() {
        askBoxSettings(function() {
            leaveDisplayThen(function() {
                guardUnsavedChanges(function() { backend.newProfile() }, false)
            })
        })
    }

    function saveCurrentProfile() {
        if (!backend) {
            return
        }
        var fpath = backend.profilePath()
        if (fpath === "") {
            openSaveAs()
        } else {
            saveProfileChecked(fpath, function(ok) { showSaveResult(ok, fpath) })
        }
    }

    // File > Save As: never carries a follow-up left from an earlier quit.
    function openSaveAs() {
        _dialogs.saveProfileFileDialog.afterSave = null
        _dialogs.saveProfileFileDialog.afterSaveQuitting = false
        _dialogs.saveProfileFileDialog.open()
    }

    // Saves the profile to path, asking first when the save would leave
    // out unfinished actions (an action with an error is not written).
    // then(ok) runs after the save; onCancel when the user goes back to
    // finish them instead.
    function saveProfileChecked(path, then, onCancel) {
        // A profile opened with replaced characters asks first (04 S110); the one yes
        // writes it and the question is not asked again.
        var replaced = backend.charactersReplaced()
        var doSave = function() {
            then(replaced ? backend.saveProfileConfirmed(path) : backend.saveProfile(path))
        }
        var askUnfinished = function() {
            var unfinished = backend.unfinishedActions()
            if (!unfinished.length) {
                doSave()
                return
            }
            _dialogs.unfinishedGate.confirmThen("Unfinished Actions", _mainProfile.unfinishedMessage(unfinished),
                                        "Save without them", doSave, onCancel || null, true)
        }
        if (!replaced) {
            askUnfinished()
            return
        }
        _dialogs.replacedGate.confirmThen("Characters Replaced",
                                          "This file had characters that couldn't be read; saving replaces them with a placeholder. Save anyway?",
                                          "Save Anyway", askUnfinished, onCancel || null, true)
    }

    // A quit (or restart, or update install) that waited on a save is
    // called off.
    function cancelQuitRequest() {
        if (backend)
            backend.setRestartOnExit(false)
        if (updater)
            updater.setInstallOnExit(false)
    }

    // A Recent file that won't open (moved, deleted, damaged) offers
    // Forget It, as at start (04 Q15): backend.loadRecentProfile reports
    // it with recentProfileFailed instead of an error box.
    // A file from the old layout is updated first, then opened again (16 S303).
    function loadRecent(file) {
        if (backend)
            askBoxSettings(function() {
                leaveDisplayThen(function() {
                    guardUnsavedChanges(function() {
                        // ONE-TIME (OT-8): an old-layout file is updated first (16 S304);
                        // Not Now says the sentence once, with Update Files...
                        if (backend.isOldLayoutProfile(file))
                            convertOne(file, function(done) {
                                if (done) backend.loadRecentProfile(file)
                                else sayOldLayout(file)
                            })
                        else
                            backend.loadRecentProfile(file)
                    })
                })
            })
    }

    // restart: start Gremlin again once it has shut down. update: run the
    // downloaded installer once it has shut down. Any other quit clears both.
    function quitGremlin(restart, update) {
        if (_mainQuit.stopQuitForToolWindow())
            return
        // Box settings ask first, before the restart or install is armed: Cancel arms nothing.
        askBoxSettings(function() {
            if (backend)
                backend.setRestartOnExit(!!restart)
            if (updater)
                updater.setInstallOnExit(!!update)
            // Panels and the Logical pane first, then the profile, then quit.
            _quitPending = true
            leaveDisplayThen(function() {
                _quitPending = false
                guardUnsavedChanges(_mainQuit.deactivateThenQuit, true)
            })
        })
    }

    // Runs action once unsaved profile changes are saved or discarded (same as R16's
    // guardUnsavedChanges). Cancel drops the action. quitting: a cancel also clears
    // the restart request.
    function guardUnsavedChanges(action, quitting) {
        if (backend && backend.profileContainsUnsavedChanges) {
            _dialogs.saveBeforeContinueDialog.pendingAction = action
            _dialogs.saveBeforeContinueDialog.quitting = !!quitting
            _dialogs.saveBeforeContinueDialog.detail = quitting
                ? "You have unsaved changes in the current profile. If you quit now, they'll be lost."
                : "You have unsaved changes in the current profile. If you continue now, they'll be lost."
            _dialogs.saveBeforeContinueDialog.ask()
        } else {
            action()
        }
    }

    function showSaveResult(ok, path) {
        var where = path ? String(path) : ""
        if (ok) {
            // A save that works shows only in the status bar (04 S16, 70).
            if (backend)
                backend.noteSave(where.length ? ("Saved the profile to " + where) : "Saved the profile.")
        } else {
            // The profile was written but a file its Save also writes was
            // not (04 S13): that message names the file.
            var problem = backend ? backend.saveProblem() : ""
            _dialogs.saveResultDialog.announce(false, problem !== ""
                ? problem : "This isn't saved yet. It's only on this screen until you save.")
            if (backend)
                backend.noteSave(problem !== "" ? problem : "The profile wasn't saved.")
        }
    }
}
