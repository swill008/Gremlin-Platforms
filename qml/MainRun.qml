// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's Run button and open action panes: close them, ask first when they have
// changes, save the changed ones.
// Part of Main.qml (_mainRun); names it uses are the window's, found through the window's context.

import QtQuick

QtObject {
    // Closes the action panes, then calls then(). A pane with changes that
    // are not saved asks first: Discard closes them and goes on, Cancel
    // keeps them open and then() is not called.
    function closeActionPanes(then) {
        var panes = _mainPanes.actionPanes()
        var changed = false
        for (var i = 0; i < panes.length; ++i)
            changed = changed || _mainPanes.paneChanged(panes[i])
        var go = function() {
            var open = _mainPanes.actionPanes()
            for (var j = 0; j < open.length; ++j)
                _mainPanes.closeActionPane(open[j])
            if (typeof then === "function")
                then()
        }
        if (!changed) {
            go()
            return
        }
        _dialogs.actionPaneGate.confirmThen("Unsaved Changes",
                                    "You have unsaved changes in the action editor.",
                                    "Discard", go, null, true)
    }

    // Run (toolbar and tray). An action pane with changes asks first
    // ("Save or discard the open action first?", 06 Q6): the profile runs
    // as saved, and the panes are locked while it runs. Stop never asks.
    function toggleRun() {
        if (!backend)
            return
        if (_editLock.locked) {
            // Running: Stop never asks.
            backend.toggleActiveState()
            return
        }
        var panes = _mainPanes.actionPanes()
        var changed = false
        for (var i = 0; i < panes.length; ++i)
            changed = changed || _mainPanes.paneChanged(panes[i])
        if (!changed) {
            _closeActionPanesThenRun()
            return
        }
        // From the tray the window may be hidden: the question must show.
        if (!_root.visible)
            _root.show()
        _root.raise()
        _root.requestActivate()
        _dialogs.runGate.ask("Save or discard the open action first?")
    }

    function _closeActionPanesThenRun() {
        var open = _mainPanes.actionPanes()
        for (var j = 0; j < open.length; ++j)
            _mainPanes.closeActionPane(open[j])
        if (backend && !backend.gremlinActive)
            backend.toggleActiveState()
    }

    // Save in each pane with changes; false (the pane stays open and Run
    // waits) when one could not be saved, for example an unfinished action.
    function _saveChangedPanes() {
        var panes = _mainPanes.actionPanes()
        for (var i = 0; i < panes.length; ++i) {
            var pane = panes[i]
            if (!_mainPanes.paneChanged(pane))
                continue
            if (typeof pane.savePane !== "function" || !pane.savePane())
                return false
        }
        return true
    }
}
