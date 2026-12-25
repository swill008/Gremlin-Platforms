// SPDX-License-Identifier: GPL-3.0-only
//
// A press on a box's value line (qml/FlowCanvas.qml's press and release; 16 S83, the user's
// answer to question 45 a, 2026-12-24: "A press that turns into a drag only moves the box. A box
// value's editor opens only on a click, meaning a press and release without moving past the drag
// threshold."), driven with the mouse over a stand-in for the window's FlowEditor and an `act`
// that records each declared id the canvas runs. Fails on the old code: the press itself ran
// `box.value.edit`, so a drag that started on a value moved the box and opened its editor too.
// Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_drag.js" as FlowDrag

TestCase {
    id: testCase
    name: "FlowValueDrag"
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

            function act(id, args) {
                calls.push({ id: id, args: args })
                if (id === "select.box")
                    _ed.selectionJson = JSON.stringify({ boxes: [args.box], connections: [] })
                return ""
            }

            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"connections\":[]}"
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: ""
                property string statusJson: ""
                property int zoomPercent: 100
                property bool running: false
                property bool paused: false
                property bool insertOpen: false
                signal found()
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

    // One Map to vJoy box at (400, 200) with its value line "vJoy 1 · Button 5": the device
    // value starts at the text's left (16.8 in) on the first line (29 down, 14 high).
    function chart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 800, h: 400 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [],
            central: [],
            boxes: [
                { id: "b3", kind: "map-to-vjoy", name: "Map to vJoy", mode: 0, h: 56,
                  place: { x: 400, y: 200 }, placed: true, keeps_running_while_paused: false,
                  lines: [[{ text: "vJoy 1", key: "device" }, { text: " · " }, { text: "Button 5", key: "output" }]],
                  values: [{ key: "device", label: "Device", editor: "list" },
                           { key: "output", label: "Output", editor: "list" }],
                  points: [] }
            ],
            connections: []
        })
    }

    // A point on the device value and one on the title, view pixels at zoom 100 (the canvas's
    // rulers sit left and above the view: the canvas maps them itself).
    readonly property var onValue: ({ x: 400 + 22, y: 200 + 35 })
    readonly property var onTitle: ({ x: 400 + 80, y: 200 + 12 })

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = chart()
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

    function mouse() { return find("flowCanvasMouse") }

    function callsOf(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    // The press point is where the canvas reads a value (the test's own check of its fixture).
    function test_the_press_point_is_on_the_device_value() {
        var hit = win.canvas.hitAt(onValue.x, onValue.y)
        var v = win.canvas.valueHit(hit, onValue.x, onValue.y)
        verify(v !== null, "on a value")
        compare(v.key, "device")
        compare(win.canvas.valueHit(win.canvas.hitAt(onTitle.x, onTitle.y), onTitle.x, onTitle.y), null)
    }

    // 16 S83 (45 a): a press on a value that turns into a drag only moves the box.
    function test_a_drag_from_a_value_moves_the_box_and_opens_no_editor() {
        var m = mouse()
        mousePress(m, onValue.x, onValue.y)
        compare(callsOf("box.value.edit").length, 0, "nothing opens on the press")
        for (var i = 1; i <= 5; i++)
            mouseMove(m, onValue.x + 6 * i, onValue.y + 4 * i, 0, Qt.LeftButton)
        mouseRelease(m, onValue.x + 30, onValue.y + 20)
        var moves = callsOf("box.move")
        compare(moves.length, 1)
        compare(moves[0].args, { box: "b3", x: 430, y: 220 })
        compare(callsOf("box.value.edit").length, 0, "a drag opens no editor")
    }

    // A press and release on a value that never moves past the drag threshold is a click: the
    // value opens in place, after the select, and nothing moves.
    function test_a_click_on_a_value_opens_it_after_the_select() {
        var m = mouse()
        mousePress(m, onValue.x, onValue.y)
        // Under the canvas's own drag threshold (flow_drag.js START_PX), not a drag.
        mouseMove(m, onValue.x + FlowDrag.START_PX - 1, onValue.y, 0, Qt.LeftButton)
        mouseRelease(m, onValue.x + FlowDrag.START_PX - 1, onValue.y)
        compare(callsOf("box.move").length, 0)
        var edits = callsOf("box.value.edit")
        compare(edits.length, 1)
        compare(edits[0].args, { box: "b3", value: "device" })
        var order = win.calls.map(function(c) { return c.id })
        verify(order.indexOf("select.box") < order.indexOf("box.value.edit"), JSON.stringify(order))
    }

    // Ctrl+click adds the box to the selection and opens nothing, as before; while the profile
    // runs a click opens nothing either (16 S83: only while stopped).
    function test_ctrl_click_and_a_running_profile_open_no_value() {
        var m = mouse()
        mouseClick(m, onValue.x, onValue.y, Qt.LeftButton, Qt.ControlModifier)
        compare(callsOf("box.value.edit").length, 0)
        win.calls = []
        win.ed.running = true
        mouseClick(m, onValue.x, onValue.y)
        compare(callsOf("box.value.edit").length, 0)
    }
}
