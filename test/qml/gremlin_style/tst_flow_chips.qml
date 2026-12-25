// SPDX-License-Identifier: GPL-3.0-only
//
// Chips below 60% (gates pass 2026-12-25, LG5 47 a; contract 2.5, 2.8; 16 S102): a box's chip
// shows chart_json's `chip` whole, one line, never cut, just wide enough from the box's left
// edge, laid out once (L20), through the real FlowCanvas over a stand-in FlowEditor. No Rust.
// Each case says why it fails on the code before the gates pass. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_leaders.js" as Leaders

TestCase {
    id: testCase
    name: "FlowChips"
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

            function act(id, args) {
                calls.push({ id: id, args: args })
                return ""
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
                property string refuse: ""
                property var checks: []
                function checkConnection(from, point, to) {
                    checks.push([from, point, to])
                    return refuse
                }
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

    // A control whose full name is long ("X Rotation" on a T.16000M) and two boxes whose chips
    // are their kind and key detail (chart_json's `chip`, 47 a); b2's chip is longer than its box.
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
                  chip: "Map · vJoy 1 B12",
                  place: { x: 324, y: 40 }, placed: true, keeps_running_while_paused: false, points: [] },
                { id: "b2", kind: "macro", name: "Macro", line: "", mode: 0,
                  chip: "Macro · Press Left Shift, then Release Left Shift and wait",
                  place: { x: 324, y: 240 }, placed: true, keeps_running_while_paused: false, points: [] }
            ],
            leaders: []
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = chart()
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

    function mouse() { return find("flowCanvasMouse") }

    function callsOf(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    function lineOf(id) {
        return win.canvas.leaderLines.filter(function(m) { return m.id === id })[0]
    }

    function select(leaders, spine) {
        win.ed.selectionJson = JSON.stringify({ boxes: [], leaders: leaders, spine: spine || null })
        wait(10)
    }

    // A drag from (x0, y0) to (x1, y1) in a few steps; let go when `release`.
    function dragPath(x0, y0, x1, y1, release) {
        var m = mouse()
        mousePress(m, x0, y0)
        for (var i = 1; i <= 4; i++)
            mouseMove(m, x0 + (x1 - x0) * i / 4, y0 + (y1 - y0) * i / 4, 0, Qt.LeftButton)
        if (release)
            mouseRelease(m, x1, y1)
    }

    // Below 60% a box's chip shows chart_json's `chip` whole on one line (a control its full
    // name), never cut, and is just wide enough for it from the box's left edge: wider than the
    // box for a long chip, narrower for a short one. Closes G-16-L20-CUT-CHIPS. Fails on the old
    // code: the chip showed the title ("Map to vJoy"), cut or wrapped inside the box's footprint.
    function test_a_chip_shows_its_whole_text_on_one_line() {
        var cases = [["s1", "X Rotation"], ["b1", "Map · vJoy 1 B12"],
                     ["b2", "Macro · Press Left Shift, then Release Left Shift and wait"]]
        for (var i = 0; i < cases.length; i++) {
            var box = find("flowBox:" + cases[i][0])
            var words = find("flowBoxChipTitle", box)
            verify(words.visible, cases[i][0])
            compare(words.text, cases[i][1])
            compare(words.truncated, false, cases[i][0] + " cut")
            compare(words.lineCount, 1, cases[i][0] + " on one line")
            var body = find("flowBoxBody", box)
            compare(body.x, 0, cases[i][0] + " keeps its left edge")
            // The canvas's chip width (LG6: the one its lines end at): its words and the padding,
            // within a pixel on screen of the words as laid out.
            compare(body.width, win.canvas.chipWidthOf(win.canvas.nodes[cases[i][0]]))
            verify(Math.abs(body.width - (words.implicitWidth / 0.4 + 2 * body.chipPad)) <= 1 / 0.4 + 1e-6, cases[i][0])
            // The words end inside the chip.
            verify(words.x + words.implicitWidth / 0.4 <= body.width + 1e-6, cases[i][0])
        }
        verify(find("flowBoxBody", find("flowBox:b2")).width > 160, "a long chip is wider than its box")
        verify(find("flowBoxBody", find("flowBox:b1")).width < 160 / 0.4, "a short one is not stretched")
    }

    // LG6: zoomed out, the lines end at the chips' drawn edges, not the full boxes' points: a
    // leader leaves a chip at its right edge and comes in at its left one, and a path's folded
    // "Mode · Claim" chip takes its gate leader in at its left edge and lets the control's
    // connection out at its right one (the Claim gate's out point is on the chip's edge); the
    // snap targets are the chips' edges too. Fails on the old code: every end was at the full
    // box's point (x + 160), so a gap showed between a short chip and its line.
    function test_the_lines_end_at_the_chips_edges() {
        var c = JSON.parse(chart())
        c.bindings.push({ mode: 0, tag: "", start: "s2", n: 1, placed: true, chip: "Button 1",
                          control: { device: "dev", device_name: "T.16000M", control: "button 1", label: "Button 1" },
                          place: { x: 24, y: 340 },
                          gates: { mode: { text: "active", state: "active" }, claim: { text: "claimed", state: "active" } },
                          gate_places: { mode: { x: 224, y: 340 }, claim: { x: 424, y: 340 } }, gates_fold: true })
        c.boxes.push({ id: "b3", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 1", mode: 0,
                       chip: "Map · B1", place: { x: 624, y: 340 }, placed: true,
                       keeps_running_while_paused: false, points: [] })
        c.leaders = [
            { id: "c1", from: { box: "s1", point: "" }, to: { box: "b1" }, loose: false, order: 0, loop_back: false },
            { id: "g1", from: { box: "s2", point: "" }, to: { box: "s2/mode" }, gate: true, loose: false, order: 0, loop_back: false },
            { id: "g2", from: { box: "s2/mode", point: "out" }, to: { box: "s2/claim" }, gate: true, loose: false, order: 0, loop_back: false },
            { id: "c3", from: { box: "s2", point: "" }, to: { box: "b3" }, loose: false, order: 0, loop_back: false }
        ]
        win.ed.chartJson = JSON.stringify(c)
        wait(20)
        var s1 = find("flowBoxBody", find("flowBox:s1"))
        var b1 = find("flowBox:b1")
        compare(lineOf("c1").a.x, 24 + s1.width)
        verify(s1.width < 160, "a short chip: " + s1.width)
        compare(lineOf("c1").b.x, b1.x)
        var s2 = find("flowBoxBody", find("flowBox:s2"))
        var folded = find("flowGate:s2/folded")
        verify(folded !== null)
        compare(lineOf("g1").a.x, 24 + s2.width)
        compare(lineOf("g1").b.x, folded.x)
        // The gate leader between the folded gates runs under the chip.
        verify(lineOf("g2").a.x <= folded.x + folded.width + 1e-6)
        verify(lineOf("g2").b.x >= folded.x - 1e-6)
        // The control's connection leaves the folded chip's right edge.
        compare(lineOf("c3").a.x, folded.x + folded.width)
        verify(folded.width < 424 + 160 - 224, "the folded chip is narrower than its gates' columns")
        // A leader's spine snaps to a chip's right edge (Snap to Entities, the drawn width).
        var targets = win.canvas.lineLayout ? Leaders.snapTargets(win.canvas.made.nodes, win.canvas.leaderLines,
                                                                  win.canvas.lineLayout, "") : []
        verify(targets.some(function(t) { return t.w > 0 && t.x === 24 && t.w === s1.width }), "s1's chip edges")
    }

    // A zoom step below 60% changes the chip's width and scale only: its words keep their one
    // layout (L20, ZOOM fixed). Fails on the old code: a cut chip's words were laid out again at
    // each step (their width followed the box's room on screen).
    function test_a_zoom_step_lays_the_chip_words_out_once() {
        var words = find("flowBoxChipTitle", find("flowBox:b2"))
        var w = words.width
        var iw = words.implicitWidth
        var body = find("flowBoxBody", find("flowBox:b2")).width
        win.ed.zoomPercent = 25
        tryVerify(function() { return win.canvas.zoom < 0.3 })
        compare(words.width, w)
        compare(words.implicitWidth, iw)
        verify(find("flowBoxBody", find("flowBox:b2")).width > body, "the chip grows as the zoom shrinks")
        compare(words.truncated, false)
    }
}
