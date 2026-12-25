// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowCanvas.qml: a failed gesture says why in the status bar (next batch, answer 71 a;
// Spec: 16 S80). The canvas's one call runner (`_runCall`, through `run`) returns what `act`
// answered; an `{error}` or an `{actionRefused, reason}` is told through the canvas's new `say`
// function property (the window sets it to `editor.sayRefusal`), and `dropAt` answers false for it.
// A disabled action (`act` answers undefined) says nothing. Stand-in window as tst_flow_canvas.qml.
// Every case fails on the base: `say` is not a property of the canvas, `run` answers nothing.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowCanvasDropMessage"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1300
            height: 700
            visible: true

            property alias ed: _ed
            property alias canvas: _canvas
            property var calls: []
            property var answer: ""
            property var said: []

            function act(id, args) {
                calls.push({ id: id, args: args })
                if (answer !== "")
                    return answer
                if (id === "select.box")
                    _ed.selectionJson = JSON.stringify({ boxes: [args.box], leaders: [] })
                else if (id === "zoom")
                    _ed.zoomPercent = args.percent
                return ""
            }

            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"leaders\":[]}"
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: ""
                property string statusJson: ""
                property int zoomPercent: 100
                property bool running: false
                property bool paused: false
                // What checkConnection and checkInsert answer.
                property string refuse: ""
                property string insertRefuse: ""
                property var checks: []
                signal found()
                function checkConnection(from, point, to) {
                    checks.push([from, point, to])
                    return refuse
                }
                function checkInsert(name, onto) { return insertRefuse }
                // What checkFromSetup answers (a Setup control onto a box's way in).
                property string setupRefuse: ""
                function checkFromSetup(device, control, target) { return setupRefuse }
                // What insertMenu answers (OfferedKinds JSON).
                property string kinds: "{\"quick\":[],\"groups\":[]}"
                function insertMenu(box, point) { return kinds }
                // Why a connection or a control box (binding) can't move earlier or later ("" when
                // it can, 16 S21): "<id> earlier" / "<id> later" -> the reason.
                property var moveWhys: ({})
                function connectionMoveReason(id, earlier) { return moveWhys[id + (earlier ? " earlier" : " later")] || "" }
                function bindingMoveReason(start, earlier) { return moveWhys[start + (earlier ? " earlier" : " later")] || "" }
                function pressFound(device, control) {}
            }

            FlowCanvas {
                id: _canvas
                anchors.fill: parent
                editor: _ed
                act: function(id, args) { return _win.act(id, args) }
                say: function(sentence) { _win.said.push(sentence) }
            }

            // A Setup control row's drag, as FlowSetupPanel.qml makes it: in the window
            // (Drag.Internal), its source carrying the control.
            property alias setupSource: _setupSource
            Item {
                id: _setupSource
                width: 10
                height: 10
                property var setupControl: ({ device: "dev", control: "button 8" })
                property string flowControl: "dev/button 8"
                Drag.dragType: Drag.Internal
                Drag.keys: ["application/x-gremlin-setup-control"]
                Drag.supportedActions: Qt.CopyAction
            }
            // A drag of the library rows' data type, in the window.
            property alias rowSource: _rowSource
            Item {
                id: _rowSource
                width: 10
                height: 10
                Drag.dragType: Drag.Internal
                Drag.keys: ["application/x-gremlin-library-item"]
                Drag.supportedActions: Qt.CopyAction
            }
        }
    }

    property var win: null

    // lights_json of one control's record (each control has its own lights,
    // D-16-LIGHTS-PER-CONTROL): its key and a new `n` each time, so it counts as a new event.
    property int _lightsN: 0
    function oneControl(record) {
        _lightsN++
        var entry = Object.assign({ key: "dev/button 3", n: _lightsN }, record)
        return JSON.stringify({ status: record.status || "", controls: [entry] })
    }

    // A binding s1 (T.16000M · Button 3) -> Tempo b1; Tempo's short point ->
    // Smart Toggle b2 (1) and Map to vJoy b3 (2); b2 -> b3; Wait b4 loops back to
    // b2. A second mode, Combat, with an inherited chip. No bands (D-16-NO-BANDS):
    // `modes`, one top-level `bindings` and `central` (the box's nobands-json.md).
    // `tag` "": the tags are their own case.
    function smallChart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1200, h: 520 },
            modes: [
                { mode: "Default", parent: "" },
                { mode: "Combat", parent: "Default",
                  inherited: { text: "Button 3 · inherited from Default", sub: "they run Default's paths",
                               id: "inherited/Combat", place: { x: 24, y: 440 }, tag: "" } }
            ],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: false,
                         control: { device: "dev", device_name: "T.16000M", control: "button 3",
                                    label: "Button 3" },
                         place: { x: 24, y: 40 },
                         gates: { mode: { text: "Mode: Default · active", state: "active" },
                                  claim: { text: "claimed: T.16000M", state: "active" }, pause: false },
                         gate_places: { mode: { x: 224, y: 40 }, claim: { x: 424, y: 40 } },
                         // Both gates at home and both gate leaders whole: they fold below 60% (39 a).
                         gates_fold: true }],
            central: [],
            boxes: [
                { id: "b1", kind: "tempo", name: "Tempo", line: "short 300 ms", mode: 0, binding: "s1",
                  place: { x: 624, y: 40 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "short", label: "short", number_shown: true },
                           { name: "long", label: "long", number_shown: false }] },
                { id: "b2", kind: "smart-toggle", name: "Smart Toggle", line: "one memory", mode: 0,
                  place: { x: 824, y: 40 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "out", label: "out", number_shown: false }] },
                { id: "b3", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 5", mode: 0,
                  place: { x: 824, y: 140 }, placed: false, keeps_running_while_paused: false,
                  points: [] },
                { id: "b4", kind: "wait", name: "Wait", line: "200 ms", mode: 0,
                  place: { x: 1024, y: 140 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] }
            ],
            leaders: [
                { id: "c1", from: { box: "s1", point: "" }, to: { box: "b1" }, loose: false, order: 0, loop_back: false },
                { id: "c2", from: { box: "b1", point: "short" }, to: { box: "b2" }, loose: false, order: 0, number: 1, loop_back: false },
                { id: "c3", from: { box: "b1", point: "short" }, to: { box: "b3" }, loose: false, order: 1, number: 2, loop_back: false },
                { id: "c4", from: { box: "b2", point: "out" }, to: { box: "b3" }, loose: false, order: 0, number: 1, loop_back: false },
                { id: "c5", from: { box: "b4", point: "out" }, to: { box: "b2" }, loose: false, order: 0, loop_back: true }
            ]
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = smallChart()
        win.requestActivate()
        tryVerify(function() { return win.active })
        wait(50)
    }

    function find(name, from) {
        var start = from || win.contentItem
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

    // ---- a drop that fails says why ---------------------------------------------

    function test_a_refused_drop_says_the_reason() {
        win.answer = { actionRefused: true, reason: "That item can't go there." }
        verify(!win.canvas.dropAt("Map to vJoy", 500, 300))
        compare(callsOf("flow.insert").length, 1)
        compare(win.said, ["That item can't go there."])
    }

    function test_a_drop_that_errors_says_the_error() {
        win.answer = { error: "No item is called Nothing." }
        verify(!win.canvas.dropAt("Map to vJoy", 500, 300))
        compare(win.said, ["No item is called Nothing."])
    }

    function test_a_drop_that_works_says_nothing() {
        win.answer = { ran: true }
        verify(win.canvas.dropAt("Map to vJoy", 500, 300))
        compare(win.said, [])
    }

    function test_a_disabled_action_says_nothing() {
        win.answer = undefined
        win.canvas.dropAt("Map to vJoy", 500, 300)
        compare(callsOf("flow.insert").length, 1)
        compare(win.said, [])
    }

    function test_a_drop_nobody_took_runs_nothing_and_says_nothing() {
        verify(!win.canvas.dropAt("Map to vJoy", 704, 68))   // an action box
        compare(win.calls.length, 0)
        compare(win.said, [])
    }

    function test_run_answers_what_the_action_answered() {
        win.answer = { actionRefused: true, reason: "Nope." }
        var got = win.canvas.run("box.delete", { ids: "b1" })
        compare(got.reason, "Nope.")
        compare(win.said, ["Nope."])
    }
}
