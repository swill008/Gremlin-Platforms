// SPDX-License-Identifier: GPL-3.0-only
//
// qml/helpers.js createComponent: a tool window opened from another tool
// window is made by the main window's copy of the script (Main.qml
// makeToolWindow), so it outlives the window that opened it. Made by the
// opener's own copy, its closing handler was code of that copy: closing the
// Help window after the Device Library or Device Mapping Editor that opened
// it crashed the program (access violation, 2026-12-12).
import QtQuick
import QtTest
import "../../../qml/helpers.js" as Helpers

TestCase {
    id: testCase
    name: "ToolWindowOwner"
    when: windowShown

    // The main window as Main.qml registers itself (makeToolWindow).
    QtObject {
        id: mainStandIn
        function makeToolWindow(spec, properties) {
            return Helpers.createHere(spec, properties)
        }
    }

    function init() {
        Helpers.setMainWindow(mainStandIn)
    }

    function cleanup() {
        Helpers.setMainWindow(null)
    }

    function test_a_tool_window_outlives_the_window_that_opened_it() {
        var component = Qt.createComponent("tool_window_owner/Opener.qml")
        compare(component.status, Component.Ready, component.errorString())
        var probe = Qt.resolvedUrl("tool_window_owner/ProbeTool.qml")
        for (var round = 0; round < 3; ++round) {
            var opener = component.createObject(null)
            verify(opener !== null)
            opener.show()
            var tool = opener.openTool(probe)
            verify(tool !== null)
            compare(Helpers.windowOf(probe), tool)
            // The opener goes first (its copy of helpers.js with it) ...
            opener.destroy()
            wait(50)
            // ... then the tool window closes: its closing handler runs and
            // the window is destroyed a moment later.
            tool.close()
            wait(50)
            compare(Helpers.windowOf(probe), null)
        }
    }
}
