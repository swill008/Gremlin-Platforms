// SPDX-License-Identifier: GPL-3.0-only
//
// The box Before you insert "<name>" (qml/FlowInsertBefore.qml over LibraryBefore.qml's insert
// form; 16 S194-S197, picture 09) and the Action Library row's drag source
// (qml/LibraryRowDrag.qml, 16 S202), over a stand-in window whose `act` records each declared id
// the box runs (13 S177, D-Q8 a). No Rust: the box only lays out before_json and runs ids. Every
// case fails on the core stack f8c8078d3: there was no FlowInsertBefore.qml, no insert form in
// LibraryBefore (no testsModes, no Create rows, "configuration" always) and no LibraryRowDrag.
// Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowInsertBefore"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 900
            height: 760
            visible: true

            property alias box: _box
            property var calls: []

            function act(id, args) {
                calls.push({ id: id, args: args })
                return ""
            }

            FlowInsertBefore {
                id: _box
                parent: _win.contentItem
            }
        }
    }

    Component {
        id: rowDrag
        LibraryRowDrag {}
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
    }

    function find(name, from) {
        var start = from || win.box.contentItem
        if (start.objectName === name)
            return start
        for (var i = 0; i < start.children.length; i++) {
            var found = find(name, start.children[i])
            if (found)
                return found
        }
        return null
    }

    function callsOf(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    // before_json's shape (FlowPlan::before_json plus the editor's `refused` and `create`).
    function plan(extra) {
        var p = {
            title: "Before you insert \"Toggle by mode\"", whose: "profile",
            outputs: [], missingLogical: [], makesModes: [],
            addsOsc: { inputs: [], targets: [] }, otherDevices: [],
            facts: { links: [], does: [] }, refused: "",
            testsModes: [], lostOscTargets: [],
            create: { modes: [], logical: [], oscInputs: [], oscTargets: [] },
            closing: "Inserting only adds: copies of the flow's 3 boxes, connected to Button 4 where you dropped it. "
                     + "Nothing in your profile is replaced. One Undo takes the whole insert back."
        }
        for (var k in (extra || {}))
            p[k] = extra[k]
        return JSON.stringify(p)
    }

    function showWith(extra) {
        win.box.show(plan(extra))
        tryVerify(function() { return win.box.opened })
        // The rows are laid out before a click reads where they are.
        waitForRendering(win.contentItem)
    }

    // 16 S196: a mode the flow tests that the profile lacks, with its Create box selected at
    // first and the line saying where it is made; clearing it runs flowEditor.insert.create.
    function test_the_insert_box_lists_tested_modes_with_create() {
        showWith({ testsModes: [{ mode: "Landing", create: true, under: "Default" }],
                   create: { modes: ["Landing"], logical: [], oscInputs: [], oscTargets: [] } })
        compare(find("libraryBeforeTestsMode").text,
                "•  It tests the mode Landing, which this profile doesn't have.")
        var box = find("libraryBeforeCreateMode:Landing")
        verify(box.checked)
        compare(box.text, "Create the mode that is missing here")
        compare(find("libraryBeforeModeUnder").text, "It will be made under Default.")
        mouseClick(box)
        compare(callsOf("insert.create").length, 1)
        compare(callsOf("insert.create")[0].args, { what: "Landing", on: false })
        // With no mode called Default it is made at the top (D9).
        showWith({ testsModes: [{ mode: "Landing", create: true, under: "" }] })
        compare(find("libraryBeforeModeUnder").text, "It will be made at the top.")
    }

    // 16 S195: an output other actions of the profile already use says "profile", not
    // "configuration", and never "isn't on this PC" (it is here); Send them to has no
    // "(not on this PC)" and no output twice.
    function test_the_insert_box_says_profile_for_an_output_in_use() {
        showWith({ outputs: [{ name: "vJoy 1", actions: 1, here: true, to: "vJoy 1",
                               choices: ["vJoy 2", "vJoy 1"], shared: 0, inUse: 2 }] })
        var shared = find("libraryBeforeShared")
        verify(shared.visible)
        compare(shared.text, "•  Other actions of this profile use vJoy 1 too, so two inputs may press the same button.")
        verify(!find("libraryBeforeOutputText").visible)
        var choose = find("libraryBeforeOutput:vJoy 1")
        compare(choose.model, ["vJoy 2", "vJoy 1"])
        compare(choose.currentIndex, 1)
    }

    // The review's fault 1 (Copy and the insert alike): the missing output is offered once, last,
    // as "(not on this PC)", even when the plan's choices hold it already; picking runs
    // flowEditor.insert.sendTo.
    function test_a_missing_vjoy_is_offered_once_as_not_on_this_pc() {
        showWith({ outputs: [{ name: "vJoy 4", actions: 2, here: false, to: "vJoy 1",
                               choices: ["vJoy 1", "vJoy 2", "vJoy 4"], shared: 0, inUse: 0 }] })
        compare(find("libraryBeforeOutputText").text, "•  vJoy 4 isn't on this PC, and 2 actions send to it.")
        var choose = find("libraryBeforeOutput:vJoy 4")
        compare(choose.model, ["vJoy 1", "vJoy 2", "vJoy 4 (not on this PC)"])
        choose.activated(1)
        compare(callsOf("insert.sendTo"), [{ id: "insert.sendTo", args: { output: "vJoy 4", to: "vJoy 2" } }])
    }

    // 16 S197, 09 S200 (D20-D22 with a Create box; W4): each missing Logical Device input, OSC
    // input and OSC target on its own line with its own Create box; a target the flow can't bring
    // has no box.
    function test_each_missing_input_and_target_has_its_own_create() {
        showWith({ missingLogical: ["Button 3"], addsOsc: { inputs: ["/fader/1"], targets: ["Mixer"] },
                   lostOscTargets: ["Desk"],
                   create: { modes: [], logical: ["Button 3"], oscInputs: [], oscTargets: ["Mixer"] } })
        var lines = []
        for (var i = 0; i < 3; i++)
            lines.push(find("libraryBeforeCreate:" + ["Button 3", "/fader/1", "Mixer"][i]).checked)
        compare(lines, [true, false, true])
        var shown = []
        var column = find("libraryBeforeBox")
        function collect(item) {
            if (item.objectName === "libraryBeforeMissing")
                shown.push(item.text)
            for (var j = 0; j < item.children.length; j++)
                collect(item.children[j])
        }
        collect(column)
        compare(shown, ["•  The Logical Device has no Button 3.", "•  OSC has no input /fader/1.",
                        "•  OSC has no target Mixer."])
        compare(find("libraryBeforeLostTarget").text,
                "•  OSC has no target Desk, and the flow doesn't hold its address, so it can't be created. "
                + "Choose another target for its boxes after inserting.")
        // The single Logical Device checkbox of Copy is not the insert's.
        verify(!find("libraryBeforeCreate").visible)
        mouseClick(find("libraryBeforeCreate:/fader/1"))
        var made = callsOf("insert.create")
        compare(made.length, 1)
        compare(made[0].args.what, "/fader/1")
        compare(made[0].args.on, true)
    }

    // S197: the closing line, a refused Insert's sentence, Insert and Cancel run their ids.
    function test_insert_and_cancel_run_their_ids() {
        showWith({ refused: "Not connected: Response Curve takes an axis, and Button 4 is a button." })
        compare(find("flowInsertBeforeClosing").text,
                "Inserting only adds: copies of the flow's 3 boxes, connected to Button 4 where you dropped it. "
                + "Nothing in your profile is replaced. One Undo takes the whole insert back.")
        verify(find("flowInsertBeforeRefused").visible)
        mouseClick(find("flowInsertBeforeInsert"))
        compare(callsOf("insert.ok").length, 1)
        mouseClick(find("flowInsertBeforeCancel"))
        compare(callsOf("insert.cancel").length, 1)
    }

    // Esc closes the box as Cancel does; a close Rust asked for runs no Cancel of its own.
    function test_esc_is_cancel_and_a_close_by_rust_is_not() {
        showWith({})
        win.box.hide()
        tryVerify(function() { return !win.box.visible })
        compare(callsOf("insert.cancel").length, 0)
        showWith({})
        keyClick(Qt.Key_Escape)
        tryVerify(function() { return !win.box.visible })
        compare(callsOf("insert.cancel").length, 1)
    }

    // 16 S202, D-Q3 a: a library row's drag is one system drag carrying the row's key, name, kind
    // and fits under the program's own data type; a stage 1 Plain row carries plain:<tag>; a
    // greyed row (the profile running, S199) starts no drag.
    function test_a_library_row_drag_is_a_system_drag_with_the_payload() {
        var mime = "application/x-gremlin-library-item"
        var flow = createTemporaryObject(rowDrag, win.contentItem,
                                         { row: { key: "builtIn:3", name: "Short / long press", kind: "flow",
                                                  fits: ["button"] } })
        compare(flow.Drag.dragType, Drag.Automatic)
        compare(flow.Drag.keys, [mime])
        compare(JSON.parse(flow.Drag.mimeData[mime]),
                { key: "builtIn:3", name: "Short / long press", kind: "flow", fits: ["button"] })
        var plain = createTemporaryObject(rowDrag, win.contentItem, { row: { name: "Tempo", tag: "tempo" } })
        compare(JSON.parse(plain.Drag.mimeData[mime]), { key: "plain:tempo", name: "Tempo", kind: "plain", fits: [] })
        plain.enabled = false
        plain.active = true
        verify(!plain.Drag.active)
    }
}
