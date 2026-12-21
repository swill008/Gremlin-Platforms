// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's pages and their action panes: the loaded pages, the
// ones that ask before a leave, and the open panes that Run, a profile
// change and the tools that change bindings close (Main.qml keeps
// deviceBindingsPane() and _paneOf(), which other files call).
// Part of Main.qml (_mainPanes); names it uses are the window's, found through the window's context.

import QtQuick

QtObject {
    function outputPane() {
        return _pageHost.outputLoader.item
    }

    function logicalPane() {
        return _pageHost.logicalLoader.item
    }

    // The OSC page (09 S129): the Logical Device page's pane rules.
    function oscPane() {
        return _pageHost.oscPageLoader.item
    }

    // The Keyboard page (CF-Q7).
    function keyboardPane() {
        return _pageHost.keyboardPageLoader.item
    }

    // Each open page with unsaved edits asks in turn (Save / Discard /
    // Cancel); its leaveResolved() comes back to Main.qml's
    // continueDisplayLeave for the next one.
    function leavePages() {
        var pages = [outputPane(), deviceBindingsPane(), keyboardPane(), logicalPane(), oscPane()]
        var out = []
        for (var i = 0; i < pages.length; ++i)
            out.push(_paneOf(pages[i]))
        return out
    }

    // The open action panes (Device Bindings, Keyboard, Logical Device and
    // OSC pages). Tools that change bindings behind a pane (Auto Mapping Tool
    // Create, History Restore, Device Pack import) close them first, or a
    // later OK would write the pane's old copy back (05 Q8,
    // D-05-DRAFT-OUTDATED).
    function actionPanes() {
        var panes = []
        var all = [deviceBindingsPane(), keyboardPane(), logicalPane(), oscPane()]
        for (var i = 0; i < all.length; ++i)
            if (all[i])
                panes.push(_paneOf(all[i]))
        return panes
    }

    function paneChanged(pane) {
        return typeof pane.paneHasChanges === "function" && !!pane.paneHasChanges()
    }

    // Closes a pane without saving (its draft is dropped).
    function closeActionPane(pane) {
        if (typeof pane.closeActionPane === "function")
            pane.closeActionPane()
        else if (typeof pane.closePaneNow === "function")
            pane.closePaneNow()
    }
}
