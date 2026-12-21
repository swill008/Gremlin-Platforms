// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Device
import Gremlin.Profile
import Gremlin.Style
import Gremlin.UI

import Gremlin.Menus

// The main window's questions and file pickers: the save-changes question, the
// Run and action-pane gates, and the profile Save As and Open pickers.
Item {
    // The main window: saving, quitting and leaving the open page.
    required property var mainWindow

    readonly property alias saveBeforeContinueDialog: _saveBeforeContinueDialog
    readonly property alias runGate: _runGate
    readonly property alias actionPaneGate: _actionPaneGate
    readonly property alias unfinishedGate: _unfinishedGate
    readonly property alias lastProfileGate: _lastProfileGate
    readonly property alias noModuleGate: _noModuleGate
    readonly property alias saveResultDialog: _saveResultDialog
    readonly property alias saveProfileFileDialog: _saveProfileFileDialog
    readonly property alias loadProfileFileDialog: _loadProfileFileDialog

    DismissibleDialog {
        id: _saveBeforeContinueDialog

        property var pendingAction: null
        property bool quitting: false

        function takeAction() {
            var action = pendingAction
            pendingAction = null
            return action
        }

        onSaveChosen: {
            var action = takeAction()
            if (!backend || !action)
                return
            var fpath = backend.profilePath()
            var wasQuitting = quitting
            if (fpath === "") {
                _saveProfileFileDialog.afterSave = action
                _saveProfileFileDialog.afterSaveQuitting = wasQuitting
                _saveProfileFileDialog.open()
            } else {
                mainWindow.saveProfileChecked(fpath, function(ok) {
                    if (ok) {
                        action()
                    } else {
                        mainWindow.showSaveResult(false, fpath)
                        if (wasQuitting)
                            mainWindow.cancelQuitRequest()
                    }
                }, function() {
                    if (wasQuitting)
                        mainWindow.cancelQuitRequest()
                })
            }
        }
        onDiscardChosen: {
            var action = takeAction()
            // The Logical Device's and OSC's edits are discarded with the
            // profile's (D-04-LD-FILE, D-09-OSC-FILE).
            if (backend) {
                backend.discardLogicalDevice()
                backend.discardOscDevice()
                // The Device Bindings page's groups, order and names (CS1).
                backend.discardDeviceBindingsLayouts()
            }
            if (action)
                action()
        }
        onCancelled: {
            takeAction()
            if (quitting)
                mainWindow.cancelQuitRequest()
        }
    }

    // toggleRun(): Save / Discard / Cancel for an action pane with changes.
    DismissibleDialog {
        id: _runGate
        onSaveChosen: {
            if (mainWindow._saveChangedPanes())
                mainWindow._closeActionPanesThenRun()
        }
        onDiscardChosen: mainWindow._closeActionPanesThenRun()
    }

    // closeActionPanes(): Discard / Cancel for an action pane with changes.
    DismissibleDialog {
        id: _actionPaneGate
    }

    // Asks before a save leaves out unfinished actions (saveProfileChecked).
    DismissibleDialog {
        id: _unfinishedGate
    }

    // The profile used last didn't open at start: forget it, or keep it
    // (to fix the file, or plug in the drive it is on).
    DismissibleDialog {
        id: _lastProfileGate
    }

    // A Search result for a device with no input module (_tellNoInputModule).
    DismissibleDialog {
        id: _noModuleGate
    }

    DismissibleDialog {
        id: _saveResultDialog

        confirmText: "OK"
    }

    // 01 S143: opens in the last folder used for profiles.
    FilePicker {
        id: _saveProfileFileDialog
        kind: "profile"
        mode: "save"
        title: "Save Profile As"

        // Set by guardUnsavedChanges: runs after a successful save.
        property var afterSave: null
        // That follow-up is a quit: cancelling calls it off.
        property bool afterSaveQuitting: false

        acceptLabel: "Save"
        defaultSuffix: "xml"
        nameFilters: ["Profile files (*.xml)"]
        folder: backend ? backend.profilesFolderUrl() : ""

        onPicked: (file) => {
            if (!backend) {
                return
            }
            var next = afterSave
            var wasQuitting = afterSaveQuitting
            afterSave = null
            afterSaveQuitting = false
            mainWindow.saveProfileChecked(file, function(ok) {
                if (next) {
                    if (ok) {
                        next()
                    } else {
                        mainWindow.showSaveResult(false, "")
                        if (wasQuitting)
                            mainWindow.cancelQuitRequest()
                    }
                } else {
                    mainWindow.showSaveResult(ok, backend.profilePath())
                }
            }, function() {
                if (wasQuitting)
                    mainWindow.cancelQuitRequest()
            })
        }
        // Closing the file window without saving calls off what waited on
        // the save, quit included; the next Save As starts clean.
        onCancelled: () => {
            var wasQuitting = afterSaveQuitting
            afterSave = null
            afterSaveQuitting = false
            if (wasQuitting)
                mainWindow.cancelQuitRequest()
        }
    }

    FilePicker {
        id: _loadProfileFileDialog
        kind: "profile"
        mode: "open"
        title: "Open Profile"

        acceptLabel: "Open"
        defaultSuffix: "xml"
        nameFilters: ["Profile files (*.xml)"]
        folder: backend ? backend.profilesFolderUrl() : ""

        onPicked: (file) => {
            if (backend)
                mainWindow.leaveDisplayThen(function() {
                    mainWindow.guardUnsavedChanges(function() { backend.loadProfile(file) })
                })
        }
    }
}
