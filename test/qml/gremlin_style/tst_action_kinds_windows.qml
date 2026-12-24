// SPDX-License-Identifier: GPL-3.0-only
//
// 16 S52, 13 S167: an editor's declared actions are declared under its own window. The
// Response Curve form open in two windows (the Binding Flow Editor and the Sensitivity
// window) declares its actions in each window, a click in a window runs that window's own
// copy, and taking one copy away leaves the other's actions. A form inside a plain
// floating panel of a window's content (the box dialog) finds its window through its
// parents (Commands.tokenOfItem).
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Menus
import "../../../qml/action_kinds.js" as ActionKinds

TestCase {
    id: testCase
    name: "ActionKindsWindows"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 200
            height: 100
            visible: true
            title: "Kinds window"
        }
    }

    Component {
        id: panel
        Rectangle {
            width: 100
            height: 50
        }
    }

    Component {
        id: popupBox
        Popup {
            width: 80
            height: 40
        }
    }

    Component {
        id: form
        Item {
            property int hits: 0
        }
    }

    // A failed check skips the closeWindow calls: close what is left so it cannot leak.
    function cleanup() {
        var left = Commands.windowKeys()
        for (var i = 0; i < left.length; i++)
            Commands.closeWindow(left[i].token)
    }

    readonly property string curveId: "editor.responseCurve.press.reset"

    function specs() {
        return [ { id: testCase.curveId, text: "Reset",
                   run: function(n) { n.hits++; return n.objectName } } ]
    }

    function copyIn(parentItem, name, key) {
        var it = form.createObject(parentItem, { objectName: name })
        ActionKinds.attach(it, "responseCurve", specs(), key)
        return it
    }

    function test_each_window_declares_the_form_under_its_own_window() {
        var a = createTemporaryObject(harness, testCase)
        var b = createTemporaryObject(harness, testCase)
        var ta = Commands.openWindow(a, "main")
        var tb = Commands.openWindow(b, "flowEditor")
        var ia = copyIn(a.contentItem, "inMain")
        var ib = copyIn(b.contentItem, "inEditor")
        verify(Commands.actionState(ta, testCase.curveId) !== null)
        verify(Commands.actionState(tb, testCase.curveId) !== null)
        compare(Commands.runOwn(ta, testCase.curveId, { _node: ia }), "inMain")
        compare(Commands.runOwn(tb, testCase.curveId, { _node: ib }), "inEditor")
        compare(ia.hits, 1)
        compare(ib.hits, 1)
        // A click goes through the item: its own window's copy runs it.
        compare(ActionKinds.run(ib, testCase.curveId), "inEditor")
        compare(ib.hits, 2)
        compare(ia.hits, 1)
        ActionKinds.detach(ia, "responseCurve")
        ActionKinds.detach(ib, "responseCurve")
        Commands.closeWindow(ta)
        Commands.closeWindow(tb)
    }

    function test_taking_one_windows_copy_away_leaves_the_others_actions() {
        var a = createTemporaryObject(harness, testCase)
        var b = createTemporaryObject(harness, testCase)
        var ta = Commands.openWindow(a, "main")
        var tb = Commands.openWindow(b, "flowEditor")
        var ia = copyIn(a.contentItem, "inMain")
        var ib = copyIn(b.contentItem, "inEditor")
        ActionKinds.detach(ia, "responseCurve")
        compare(Commands.actionState(ta, testCase.curveId), null)
        verify(Commands.actionState(tb, testCase.curveId) !== null)
        compare(ActionKinds.run(ib, testCase.curveId), "inEditor")
        ActionKinds.detach(ib, "responseCurve")
        compare(Commands.actionState(tb, testCase.curveId), null)
        Commands.closeWindow(ta)
        Commands.closeWindow(tb)
    }

    function test_a_form_in_a_floating_panel_declares_under_the_window_holding_it() {
        var a = createTemporaryObject(harness, testCase)
        var b = createTemporaryObject(harness, testCase)
        var ta = Commands.openWindow(a, "main")
        var tb = Commands.openWindow(b, "flowEditor")
        var floating = panel.createObject(b.contentItem)
        var inner = panel.createObject(floating)
        compare(Commands.tokenOfItem(inner), tb)
        compare(Commands.tokenOfItem(a.contentItem), ta)
        compare(Commands.tokenOfItem(null), "")
        var it = copyIn(inner, "inPanel")
        verify(Commands.actionState(tb, testCase.curveId) !== null)
        compare(Commands.actionState(ta, testCase.curveId), null)
        compare(ActionKinds.run(it, testCase.curveId), "inPanel")
        ActionKinds.detach(it)
        Commands.closeWindow(ta)
        Commands.closeWindow(tb)
    }

    function test_a_form_in_a_popup_declares_under_the_window_holding_it() {
        var b = createTemporaryObject(harness, testCase)
        var tb = Commands.openWindow(b, "flowEditor")
        var pop = createTemporaryObject(popupBox, b, { parent: b.contentItem })
        pop.open()
        var inner = form.createObject(pop.contentItem)
        // The popup's items sit under the overlay, beside the window's content area.
        compare(Commands.tokenOfItem(inner), tb)
        Commands.closeWindow(tb)
    }
}
