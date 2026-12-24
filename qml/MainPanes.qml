// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's pages: the loaded pages, and the one that asks before a leave (the
// Output View, with its Appearance changes). Binding edits are made in the Binding Flow
// Editor, so no page holds an open editor to close first.
// Part of Main.qml (_mainPanes); names it uses are the window's, found through the window's context.

import QtQuick

QtObject {
    function outputPane() {
        return _pageHost.outputLoader.item
    }

    function logicalPane() {
        return _pageHost.logicalLoader.item
    }

    // The OSC page (09 S129).
    function oscPane() {
        return _pageHost.oscPageLoader.item
    }

    // The Keyboard page (CF-Q7).
    function keyboardPane() {
        return _pageHost.keyboardPageLoader.item
    }

    // The pages that ask before a leave (Save / Discard / Cancel); its
    // leaveResolved() comes back to Main.qml's continueDisplayLeave.
    function leavePages() {
        return [outputPane()]
    }
}
