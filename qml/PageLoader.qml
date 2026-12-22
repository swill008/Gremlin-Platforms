// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Window

// A page Loader that tells the Window trace (01 S176, D-01-WINDOW-TRACE)
// when its page loads, unloads or fails to load, and asks for the unused
// QML memory to be released after an unload (01 S199). Handlers set where
// it is used run as well as these.
Loader {
    // The page's glossary name, e.g. "Home", "Device Bindings".
    property string traceName: ""

    function _tell(what) {
        if (traceName === "" || typeof windowTrace === "undefined" || !windowTrace)
            return
        windowTrace.page(traceName, what)
        // The Memory row's page lines (01 S215).
        if (what === "loaded")
            windowTrace.memoryEvent("page-loaded", traceName)
        else if (what === "unloaded")
            windowTrace.memoryEvent("page-unloaded", traceName)
    }

    onActiveChanged: {
        if (!active) {
            _tell("unloaded")
            if (typeof memoryRelease !== "undefined" && memoryRelease)
                memoryRelease.request()
        }
    }
    // The first frame painted after the page loaded (Response Times, 01 S205): the
    // load itself is timed where the switch is made (UIState page.switch). A window
    // that is hidden paints nothing, so no step is started for it.
    function _firstFrame() {
        var win = Window.window
        if (traceName === "" || typeof windowTrace === "undefined" || !windowTrace
                || !win || !win.visible || win.visibility === Window.Minimized)
            return
        windowTrace.responseMark("page.first_frame", traceName)
        var name = traceName
        var painted = function() {
            win.frameSwapped.disconnect(painted)
            windowTrace.responseSince("page.first_frame", name)
        }
        win.frameSwapped.connect(painted)
    }

    onLoaded: {
        _tell("loaded")
        _firstFrame()
    }
    onStatusChanged: {
        if (status === Loader.Error)
            _tell("failed to load")
    }
}
