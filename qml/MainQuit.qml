// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's quit: a tool window with unsaved work stops it first,
// the Device Mapping Editor asks before it, and the last step quits
// (Main.qml keeps quitGremlin, guardUnsavedChanges and the window's
// onClosing, which start it).
// Part of Main.qml (_mainQuit); names it uses are the window's, found through the window's context.

import QtQuick
import "helpers.js" as Helpers

QtObject {
    function offerDeviceMappingEditorLeaveThenQuit() {
        var w = deviceMappingEditorWindow()
        if (!w)
            return false
        if (typeof w.requestLeaveForAppQuit === "function") {
            w.requestLeaveForAppQuit()
            return true
        }
        return false
    }

    function deactivateThenQuit() {
        if (deviceMappingEditorNeedsLeave()) {
            offerDeviceMappingEditorLeaveThenQuit()
            return
        }
        // Quitting stops a running profile once, in shutdown_cleanup.
        _root._quitting = true
        Qt.quit()
    }

    // A tool window with unsaved work (Configure module, Calibration), or
    // null. Quitting would close it without its own Save question.
    function toolWindowWithUnsavedWork() {
        var wins = [configureWin, Helpers.windowOf("DialogCalibration.qml")]
        for (var i = 0; i < wins.length; i++) {
            var w = wins[i]
            if (w && w.visible && typeof w.hasUnsavedWork === "function" && w.hasUnsavedWork())
                return w
        }
        return null
    }

    // Brings that window forward and lets it ask about its unsaved work;
    // the quit stops there. True when there was one.
    function stopQuitForToolWindow() {
        var w = toolWindowWithUnsavedWork()
        if (!w)
            return false
        cancelQuitRequest()
        w.show()
        w.raise()
        w.requestActivate()
        w.close()
        return true
    }
}
