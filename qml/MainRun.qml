// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's Run button: asks first when the Binding Flow Editor has box settings
// with changes not applied (06 Q6, 16 S92).
// Part of Main.qml (_mainRun); names it uses are the window's, found through the window's context.

import QtQuick

import "helpers.js" as Helpers

QtObject {
    // Run (toolbar and tray). An open box settings dialog with changes not
    // applied asks first ("Save or discard the open settings first?", 06 Q6,
    // user answer 7 b): Save is the dialog's OK, Discard its Cancel, and the
    // profile runs as saved. The dialog keeps its changes while it runs
    // (16 S92). Stop never asks.
    function toggleRun() {
        if (!backend)
            return
        if (_editLock.locked) {
            // Running: Stop never asks.
            backend.toggleActiveState()
            return
        }
        var run = function() {
            if (backend && !backend.gremlinActive)
                backend.toggleActiveState()
        }
        // The window's own guard asks (05 S26); with nothing to ask it runs at once.
        var editor = Helpers.windowOf("WindowBindingFlowEditor.qml")
        if (editor && typeof editor.guardSettings === "function")
            editor.guardSettings(run)
        else
            run()
    }
}
