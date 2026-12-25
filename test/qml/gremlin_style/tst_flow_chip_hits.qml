// SPDX-License-Identifier: GPL-3.0-only
//
// What a press hits below 60% (next batch, N-HIT; decisions 67 a, 68 a, 71 a; 16 S102, S80): one
// drawn rectangle per item is what is hit (a chip's own width, not its box's), no connection point
// is drawn or taken, and no leader end takes a press on a chip; at 60% and above the points are as
// before. A call that fails is said once through the canvas's `say`. Through the real FlowCanvas
// over a stand-in FlowEditor, no Rust. Each case says why it fails on the base (4c8a8d0db).
// Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowChipHits"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1100
            height: 650
            visible: true

            property alias ed: _ed
            property alias canvas: _canvas
            property var calls: []
            property var answer: ""
            property var said: []

            function act(id, args) {
                calls.push({ id: id, args: args })
                return answer
            }

            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"leaders\":[],\"spine\":null}"
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: ""
                property string statusJson: ""
                property int zoomPercent: 100
                property bool running: false
                property bool paused: false
                function checkConnection(from, point, to) { return "" }
                function checkInsert(name, onto) { return "" }
                function checkFromSetup(device, control, target) { return "" }
                function insertMenu(box, point) { return "{\"quick\":[],\"groups\":[]}" }
                function connectionMoveReason(id, earlier) { return "" }
                function bindingMoveReason(start, earlier) { return "" }
                function pressFound(device, control) {}
            }

            FlowCanvas {
                id: _canvas
                anchors.fill: parent
                editor: _ed
                act: function(id, args) { return _win.act(id, args) }
            }
        }
    }

    property var win: null

    // b1 has one way out and a short chip; b2's chip is longer than its box; c2 leaves b1's point.
    function chart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1000, h: 400 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: true, chip: "X Rotation",
                         control: { device: "dev", device_name: "T.16000M", control: "x rotation", label: "X Rotation" },
                         place: { x: 24, y: 40 }, gates: {}, gate_places: {} }],
            central: [],
            boxes: [
                { id: "b1", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 12", mode: 0,
                  chip: "Map · vJoy 1 B12", place: { x: 324, y: 40 }, placed: true,
                  keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] },
                { id: "b2", kind: "macro", name: "Macro", line: "", mode: 0,
                  chip: "Macro · Press Left Shift, then Release Left Shift and wait",
                  place: { x: 324, y: 240 }, placed: true, keeps_running_while_paused: false, points: [] }
            ],
            leaders: [
                { id: "c2", from: { box: "b1", point: "out" }, to: { box: "b2" }, loose: false, order: 0,
                  loop_back: false, first: "right-angle", spines: [],
                  style: { weight: 15, color: "", outline: "solid", head_start: "none", head_end: "none" } }
            ]
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = chart()
        win.canvas.say = function(text) { win.said.push(text) }
        win.ed.zoomPercent = 40
        win.requestActivate()
        tryVerify(function() { return win.active })
        tryVerify(function() { return win.canvas.chips })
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

    function chipW(id) { return win.canvas.chipWidthOf(win.canvas.nodes[id]) }

    // Fails on the base: a hit is tested on the box's full width (160), so the part of b2's chip
    // past it is empty chart; and the part of the box past a short chip is a hit on nothing drawn.
    function test_a_chip_is_hit_over_its_own_drawn_width() {
        var w = chipW("b2")
        verify(w > 200, "b2's chip is wider than its box: " + w)
        compare(win.canvas.hitAt(324 + w - 6, 268).kind, "box")
        compare(win.canvas.hitAt(324 + w - 6, 268).node.id, "b2")
        compare(win.canvas.hitAt(324 + w + 6, 268).kind, "chart")
        var w1 = chipW("b1")
        verify(w1 < 160, "b1's chip is shorter than its box: " + w1)
        compare(win.canvas.hitAt(324 + w1 + 6, 68).kind, "chart")
    }

    // Fails on the base: the way out, the way in and a start's out point answer "point" or
    // "inpoint" at the chip's edges.
    function test_no_connection_point_is_taken_on_a_chip() {
        var w1 = chipW("b1")
        compare(win.canvas.hitAt(324 + w1, 68).kind, "box")
        compare(win.canvas.hitAt(324, 68).kind, "box")
        compare(win.canvas.hitAt(324 + w1 - 2, 68).node.id, "b1")
    }

    // Unchanged from the base: at 60% and above the points are taken.
    function test_the_points_are_taken_at_sixty_percent_and_above() {
        win.ed.zoomPercent = 60
        tryVerify(function() { return !win.canvas.chips })
        wait(50)
        compare(win.canvas.hitAt(324 + 160, 68).kind, "point")
        compare(win.canvas.hitAt(324, 68).kind, "inpoint")
    }

    // Fails on the base: a selected leader's end sits on b1's point (the chip's edge) and takes
    // the press as "leaderEnd".
    function test_a_leader_end_does_not_take_a_press_on_a_chip() {
        win.ed.selectionJson = JSON.stringify({ boxes: [], leaders: ["c2"], spine: null })
        wait(30)
        var w1 = chipW("b1")
        compare(win.canvas.hitAt(324 + w1 - 3, 68).kind, "box")
        compare(win.canvas.hitAt(324 + w1, 68).kind, "box")
    }

    // Fails on the base: a press on the part of b2's chip past its box's width is a press on empty
    // chart, which clears the selection instead of selecting the box.
    function test_a_press_on_a_chip_selects_it() {
        var w = chipW("b2")
        win.canvas.pressAt(324 + w - 6, 268, false)
        win.canvas.release(false)
        compare(callsOf("select.box").length, 1)
        compare(callsOf("select.box")[0].args.box, "b2")
        compare(callsOf("select.none").length, 0)
    }

    // Fails on the base: the points are drawn at every zoom.
    function test_the_points_are_drawn_only_at_sixty_percent_and_above() {
        var dot = find("flowPoint:out")
        verify(dot !== null)
        compare(dot.visible, false)
        win.ed.zoomPercent = 100
        tryVerify(function() { return !win.canvas.chips })
        wait(50)
        dot = find("flowPoint:out")
        compare(dot.visible, true)
    }

    // Fails on the base: `run` answers nothing and `say` is never called.
    function test_a_failed_call_is_said_and_answered() {
        win.answer = { error: "It broke." }
        compare(win.canvas.run("box.rename", {}).error, "It broke.")
        compare(win.said, ["It broke."])
        win.answer = { actionRefused: true, reason: "Not now." }
        compare(win.canvas.run("box.rename", {}).reason, "Not now.")
        compare(win.said, ["It broke.", "Not now."])
    }

    // A disabled action (answer undefined), an empty answer and an ok answer say nothing.
    function test_a_call_that_works_or_is_off_says_nothing() {
        win.answer = undefined
        win.canvas.run("box.rename", {})
        win.answer = ""
        win.canvas.run("box.rename", {})
        win.answer = { ok: true }
        win.canvas.run("box.rename", {})
        compare(win.said.length, 0)
    }

    // Fails on the base: the drop answers true although the insert was refused.
    function test_a_refused_drop_answers_false_and_says_why() {
        var at = win.canvas.worldToView(800, 150)
        win.answer = { actionRefused: true, reason: "No room." }
        compare(win.canvas.dropAt("Map to vJoy", at.x, at.y), false)
        compare(win.said, ["No room."])
        win.answer = ""
        compare(win.canvas.dropAt("Map to vJoy", at.x, at.y), true)
        compare(win.said.length, 1)
    }
}
