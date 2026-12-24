// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowLibraryPanel.qml, the Binding Flow Editor's Action Library panel (16 S156, S157; contract
// 3.14), over a stand-in window with the `editor.libraryJson` the Rust backend gives. Plain actions
// shows a heading line (Map to, Axis and Hat, Logic and Timing, Other) before the first row under
// it, and the Find box says "Find an action or a flow...". Before this the rows were one flat list
// and the box said "Find an action...".
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowLibraryPanel"
    when: windowShown
    width: 100
    height: 100

    function _row(name, heading) {
        return { name: name, tag: name, heading: heading, what_it_does: "Does " + name + ". More.", enabled: true }
    }

    readonly property string library: JSON.stringify({
        find: "",
        fits: { text: "Fits: any control", on: false },
        groups: [{
            title: "Plain actions (5)",
            open: true,
            rows: [_row("Map to vJoy", "Map to"), _row("Map to Keyboard", "Map to"),
                   _row("Response Curve", "Axis and Hat"),
                   _row("Condition", "Logic and Timing"), _row("Macro", "Other")]
        }]
    })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 400
            height: 700
            visible: true
            property var calls: []
            property alias panel: _panel
            property var editor: QtObject {
                property string libraryJson: testCase.library
                property bool running: false
            }
            function act(id, args) { calls.push({ id: id, args: args }); return "" }
            FlowLibraryPanel {
                id: _panel
                anchors.fill: parent
            }
        }
    }

    property var win: null

    function init() {
        win = createTemporaryObject(harness, testCase)
        verify(win)
        waitForRendering(win.contentItem)
    }

    function texts() {
        var out = []
        var list = findChild(win.contentItem, "flowLibraryList")
        for (var i = 0; i < list.count; i++)
            out.push(list.model[i].kind + ":" + list.model[i].text)
        return out
    }

    function test_plain_actions_have_kind_headings_in_order() {
        compare(texts(), [
            "group:Plain actions (5)",
            "heading:Map to", "row:Map to vJoy", "row:Map to Keyboard",
            "heading:Axis and Hat", "row:Response Curve",
            "heading:Logic and Timing", "row:Condition",
            "heading:Other", "row:Macro"])
    }

    function test_a_heading_is_not_a_row_and_picks_nothing() {
        var list = findChild(win.contentItem, "flowLibraryList")
        list.positionViewAtBeginning()
        // The heading line is a label only: no select call comes from clicking it.
        mouseClick(list, 40, 26 + 13)
        compare(win.calls.filter(function(c) { return c.id === "library.select" }).length, 0)
    }

    function test_find_placeholder_names_actions_and_flows() {
        compare(findChild(win.contentItem, "flowLibraryFind").placeholderText, "Find an action or a flow...")
    }
}
