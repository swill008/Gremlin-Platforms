// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's Run button: it just runs (06 Q6 gone, user answer 7 a, 16 S92).
// Part of Main.qml (_mainRun); names it uses are the window's, found through the window's context.

import QtQuick

QtObject {
    // Run (toolbar and tray). An open box settings dialog keeps its changes while the profile
    // runs, with OK greyed until it stops (16 S92); Run never asks about it.
    function toggleRun() {
        if (backend)
            backend.toggleActiveState()
    }
}
