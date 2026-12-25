// SPDX-License-Identifier: GPL-3.0-only
//
// Resizing (gates pass 2026-12-25, LG3 29-33 a; contract 2.5, 2.6, 2.8; picture G2): the one
// selected item's eight handles, one box.resize per drag at release, the title's own minimum,
// Esc, a sized box drawn at its size with its points spread, and text wrapped to the drawn
// width, through the real FlowCanvas over a stand-in FlowEditor. No Rust. Each case says why it
// fails on the code before the gates pass. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_hit.js" as Hit
import "../../../qml/flow_values.js" as Values

TestCase {
    id: testCase
    name: "FlowResize"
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

    // b1 at its normal size; b2 sized by the person (240 wide, 120 high) with two points; s1
    // with its own Mode gate.
    function chart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1000, h: 600 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: true,
                         control: { device: "dev", device_name: "T.16000M", control: "button 1", label: "Button 1" },
                         place: { x: 24, y: 40 }, gates: { mode: { text: "active", state: "active" } },
                         gate_places: { mode: { x: 224, y: 40 } }, gates_fold: true }],
            central: [],
            boxes: [
                { id: "b1", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 1", mode: 0,
                  place: { x: 424, y: 40 }, placed: true, keeps_running_while_paused: false, points: [] },
                { id: "b2", kind: "tempo", name: "Tempo", line: "300 ms", mode: 0,
                  place: { x: 424, y: 240 }, placed: true, keeps_running_while_paused: false,
                  size: { w: 240, h: 120, saved: true },
                  points: [{ name: "short", label: "short", number_shown: false },
                           { name: "long", label: "long", number_shown: false }] }
            ],
            leaders: []
        })
    }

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

    function selectBox(id) {
        win.ed.selectionJson = JSON.stringify({ boxes: [id], leaders: [], spine: null })
        wait(10)
    }

    // The selected item shows eight handles on its edges and corners (G2). Fails on the old code:
    // there were no handles (FlowResizeHandles.qml did not exist).
    function test_the_selected_box_shows_eight_handles() {
        selectBox("b1")
        var hs = find("flowResizeHandles:b1")
        verify(hs !== null)
        verify(hs.visible)
        compare(hs.rect, { x: 424, y: 40, w: 160, h: 56 })
        var e = find("flowResizeHandle:e", hs)
        compare(e.x + e.width / 2, 584)
        compare(e.y + e.height / 2, 68)
        verify(find("flowResizeHandle:nw", hs) !== null)
    }

    // LG10 (60 a, 61 a): with several items selected each shows its handles, and a drag on one is
    // one box.resize of a selected item (the editor gives the selected items of its type the same
    // new size). Fails on the old code: two selected showed no handles at all.
    function test_each_selected_item_shows_handles_and_a_drag_resizes_the_selection() {
        win.ed.selectionJson = JSON.stringify({ boxes: ["b1", "b2"], leaders: [], spine: null })
        wait(10)
        verify(find("flowResizeHandles:b1").visible)
        verify(find("flowResizeHandles:b2").visible)
        compare(find("flowResizeHandles:b2").rect, { x: 424, y: 240, w: 240, h: 120 })
        // b2's east handle (its right edge, the middle of its height).
        dragPath(664, 300, 704, 300, true)
        compare(callsOf("box.resize").length, 1)
        compare(callsOf("box.resize")[0].args, { id: "b2", x: 424, y: 240, w: 280, invert: false })
    }

    // LG8 (58 a): Alt held as the mouse is let go does the opposite of Options › Auto-Adjust Items
    // While Resizing for that drag: the call says `invert`. Fails on the old code: box.resize had
    // no `invert` and the release read no key.
    function test_alt_at_release_inverts_auto_adjust_for_that_drag() {
        selectBox("b1")
        dragPath(584, 68, 644, 68, false)
        mouseRelease(mouse(), 644, 68, Qt.LeftButton, Qt.AltModifier)
        compare(callsOf("box.resize")[0].args.invert, true)
        win.calls = []
        dragPath(584, 68, 624, 68, true)
        compare(callsOf("box.resize")[0].args.invert, false)
    }

    // The pointer over a handle shows the side it changes (2.8): a corner the diagonal, an edge
    // across or down, the arrow elsewhere. Fails on the old code: the pointer was always the arrow.
    function test_the_pointer_over_a_handle_shows_its_side() {
        selectBox("b1")
        var pan = find("flowCanvasPan")
        mouseMove(mouse(), 584, 68)
        compare(pan.cursorShape, Qt.SizeHorCursor)
        mouseMove(mouse(), 424, 40)
        compare(pan.cursorShape, Qt.SizeFDiagCursor)
        mouseMove(mouse(), 584, 40)
        compare(pan.cursorShape, Qt.SizeBDiagCursor)
        mouseMove(mouse(), 504, 96)
        compare(pan.cursorShape, Qt.SizeVerCursor)
        mouseMove(mouse(), 504, 68)
        compare(pan.cursorShape, Qt.ArrowCursor)
    }

    // One drag of the east handle is one box.resize at release, the width only (31 a: one Undo
    // step); nothing runs while it is dragged, the outline shows the new size. Fails on the old
    // code: the press on the edge moved the box (box.move).
    function test_a_handle_drag_is_one_resize_at_release() {
        selectBox("b1")
        dragPath(584, 68, 644, 80, false)
        compare(win.calls.length, 0)
        verify(find("flowResizeOutline").visible)
        compare(find("flowResizeHandles:b1").dragRect.w, 220)
        mouseRelease(mouse(), 644, 80)
        compare(callsOf("box.move").length, 0)
        compare(callsOf("box.resize").length, 1)
        compare(callsOf("box.resize")[0].args, { id: "b1", x: 424, y: 40, w: 220, invert: false })
    }

    // The north-west corner changes both sides and moves the place; the drag stops at the title's
    // own size (its width on one line and one title row). Fails on the old code: no handle.
    function test_a_corner_moves_the_place_and_stops_at_the_title() {
        selectBox("b1")
        dragPath(424, 40, 580, 90, true)
        var a = callsOf("box.resize")[0].args
        var min = win.canvas.resizables[0].min
        compare(a.w, min.w)
        compare(a.h, 56 > min.h ? min.h : 56)
        compare(a.x, 424 + 160 - min.w)
        verify(min.w > 40 && min.w < 160, "the title's width: " + min.w)
    }

    // Esc during a handle drag drops it: no call. Fails on the old code: no handle (the press
    // moved the box and Esc dropped the move, but no outline was shown).
    function test_escape_cancels_a_resize() {
        selectBox("b1")
        dragPath(584, 68, 650, 70, false)
        verify(find("flowResizeOutline").visible)
        keyClick(Qt.Key_Escape)
        mouseRelease(mouse(), 650, 70)
        compare(callsOf("box.resize").length, 0)
        compare(win.canvas.drag.kind, "")
    }

    // A gate is resized too; its drawn place is sent (the editor makes it the saved place), its
    // left and top sides moving it as a box's do. Fails on the old code: no handle, and then the
    // place was sent less its control box's, which the editor read as a drawn place.
    function test_a_gate_is_resized_by_its_handles() {
        selectBox("s1/mode")
        compare(find("flowResizeHandles:s1/mode").rect, { x: 224, y: 40, w: 160, h: 56 })
        dragPath(304, 96, 304, 136, true)
        compare(callsOf("box.resize")[0].args, { id: "s1/mode", x: 224, y: 40, h: 96, invert: false })
        win.calls = []
        dragPath(224, 40, 204, 30, true)
        compare(callsOf("box.resize")[0].args, { id: "s1/mode", x: 204, y: 30, w: 180, h: 66, invert: false })
    }

    // A box the person sized is drawn at its size, its points spread evenly along its edge and
    // its way in at the middle of its height; one never sized keeps today's spots. Fails on the
    // old code: every box was drawn at the layout's box size.
    function test_a_sized_box_draws_at_its_size_with_points_spread() {
        var b2 = find("flowBox:b2")
        compare(b2.width, 240)
        compare(b2.height, 120)
        var n = win.canvas.nodes["b2"]
        compare(Hit.outPoints(n, layout).map(function(p) { return p.y }), [240 + 40, 240 + 80])
        compare(Hit.outPoints(n, layout)[0].x, 424 + 240)
        compare(Hit.inPoint(n, layout).y, 240 + 60)
        compare(Hit.inPoint(win.canvas.nodes["b1"], layout).y, 68)
    }

    // A line wraps to the drawn width: wider, fewer rows. Fails on the old code: rows were
    // counted at the layout's box width whatever the box's size.
    function test_text_wraps_to_the_drawn_width() {
        var long = "a setting line long enough to need two rows in a normal box"
        var node = { id: "b9", kind: "box", x: 0, y: 0,
                     box: { name: "Tempo", line: long, points: [], size: { w: 160, h: 56, saved: false } } }
        var measure = function(t) { return t.length * 6 }
        compare(Values.neededRows(node, layout, measure, ""), 2)
        node.box.size = { w: 480, h: 56, saved: true }
        compare(Values.neededRows(node, layout, measure, ""), 1)
    }
}
