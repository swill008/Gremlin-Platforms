// SPDX-License-Identifier: GPL-3.0-only
//
// View › Show Only a Mode on the Binding Flow Editor's canvas (D-16-MODE-DIM; the user,
// 2026-12-24: "lets add them all", "approved as recommended", questions 24 a and 26 a): every
// item chart_json marks `dim` (Rust decides it, chart::build_with) is drawn whole at
// flow_world.js DIM_OPACITY, and flow_cull.js hitAt() gives it no hit, so it can't be clicked,
// Ctrl+clicked, dragged, connected to or dropped on; the point over it is empty chart. The items
// with no `dim` are as they were. A stand-in FlowEditor gives the chart; `act` records the ids
// the canvas runs (R2). Fails on the code before D-16-MODE-DIM: nothing read `dim`, so every
// item was drawn at full strength and took hits, and DIM_OPACITY did not exist.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_world.js" as World

TestCase {
    id: testCase
    name: "FlowModeDim"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1300
            height: 760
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
                property string selectionJson: "{\"boxes\":[],\"leaders\":[]}"
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: ""
                property string statusJson: ""
                property int zoomPercent: 100
                property bool running: false
                property bool paused: false
                signal found()
                function checkConnection(from, point, to) { return "" }
                function checkInsert(name, onto) { return "" }
                function checkFromSetup(device, control, target) { return "" }
                // One kind to insert, so empty chart's menu has a row and opens.
                function insertMenu(box, point) {
                    return JSON.stringify({ quick: [{ tag: "map-to-vjoy", name: "Map to vJoy" }], groups: [] })
                }
                function connectionMoveReason(id, earlier) { return "" }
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

    function control(n) {
        return { device: "dev", device_name: "T.16000M", control: "button " + n, label: "Button " + n }
    }

    // Default chosen: Default's items as they are, Combat's `dim` (as Rust writes it).
    //   s1 (Default) -> its Mode gate -> b1 -> b3; b3 is shared (Combat's b2 reaches it too),
    //   so it stays normal; c4 b2 -> b3 has one faint end, so it is faint.
    //   s2 (Combat) passes Combat's Mode gate drawn once (central 0) -> b2.
    //   s5 (Combat) with its own Mode gate; a free control box of Combat; Combat's inherited chip.
    function dimChart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1000, h: 680 },
            modeFocus: "Default",
            modes: [
                { mode: "Default", parent: "" },
                { mode: "Combat", parent: "Default",
                  inherited: { text: "Button 3 · inherited from Default", sub: "they run Default's paths",
                               id: "inherited/Combat", place: { x: 24, y: 580 }, tag: "Combat", dim: true } }
            ],
            bindings: [
                { mode: 0, tag: "Default", start: "s1", n: 0, placed: false, control: control(1),
                  place: { x: 24, y: 40 },
                  gates: { mode: { text: "Mode: Default · active", state: "active" }, pause: false },
                  gate_places: { mode: { x: 224, y: 40 } } },
                { mode: 1, tag: "Combat", start: "s2", n: 0, placed: false, control: control(2), dim: true,
                  place: { x: 24, y: 200 },
                  gates: { mode: { text: "Mode: Combat", state: "not active" }, pause: false },
                  gate_places: {},
                  through: [{ kind: "mode", gate: 0, number: 1, left: { x: 224, y: 246 }, right: { x: 384, y: 246 } }] },
                { mode: 1, tag: "Combat", start: "s5", n: 0, placed: false, control: control(5), dim: true,
                  place: { x: 24, y: 340 },
                  gates: { mode: { text: "Mode: Combat", state: "not active" }, pause: false },
                  gate_places: { mode: { x: 224, y: 340 } } },
                { mode: 1, tag: "Combat", start: "", pending: true, free: "free/dev/button 9", placed: true,
                  control: control(9), place: { x: 24, y: 460 }, dim: true }
            ],
            central: [
                { kind: "mode", device: null, gate: 0, mode: 1, dim: true, place: { x: 224, y: 180 },
                  size: { w: 160, h: 92 }, title: "Mode: Combat", state: { text: "not active", state: "not active" },
                  count: "1 path", tip: "",
                  rows: [{ start: "s2", number: 1, left: { x: 224, y: 246 }, right: { x: 384, y: 246 },
                           state: "not active", label: "", tip: "path 1 mode" }] }
            ],
            boxes: [
                { id: "b1", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 1", mode: 0, binding: "s1",
                  place: { x: 424, y: 40 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] },
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 2", mode: 1, binding: "s2",
                  dim: true, place: { x: 424, y: 200 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] },
                { id: "b3", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 3", mode: 0, binding: "s1",
                  place: { x: 704, y: 120 }, placed: false, keeps_running_while_paused: false, points: [] }
            ],
            leaders: [
                { id: "c1", from: { box: "s1", point: "" }, to: { box: "b1" }, loose: false, order: 0, loop_back: false },
                { id: "c2", from: { box: "s2", point: "" }, to: { box: "b2" }, loose: false, order: 0, loop_back: false, dim: true },
                { id: "c3", from: { box: "b1", point: "out" }, to: { box: "b3" }, loose: false, order: 0, loop_back: false },
                { id: "c4", from: { box: "b2", point: "out" }, to: { box: "b3" }, loose: false, order: 0, loop_back: false, dim: true }
            ]
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = dimChart()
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

    function drawn(name) {
        var item = find(name)
        verify(item !== null, name + " is drawn")
        return item
    }

    // ---- faint, whole, at the one opacity -------------------------------------

    function test_dim_opacity_is_the_one_constant() {
        compare(World.DIM_OPACITY, 0.35)
        compare(World.opacityOf(true), World.DIM_OPACITY)
        compare(World.opacityOf(false), 1)
        compare(World.opacityOf(undefined), 1)
    }

    function test_the_other_modes_items_are_drawn_faint() {
        var faint = ["flowBox:s2", "flowBox:s5", "flowBox:b2", "flowBox:free/dev/button 9", "flowGate:s5/mode",
                     "flowCentralGate:1:mode:", "flowInheritedChip", "flowLeader:c2", "flowRowLine:s2:0"]
        for (var i = 0; i < faint.length; i++)
            fuzzyCompare(drawn(faint[i]).opacity, World.DIM_OPACITY, 1e-6, faint[i])
        var normal = ["flowBox:s1", "flowBox:b1", "flowGate:s1/mode", "flowLeader:c1", "flowLeader:c3"]
        for (var j = 0; j < normal.length; j++)
            compare(drawn(normal[j]).opacity, 1, normal[j])
    }

    function test_a_box_the_chosen_mode_reaches_stays_normal_and_a_line_from_a_faint_box_is_faint() {
        // b3 is reached from Default's b1 and Combat's b2: Rust leaves it normal (16 S69).
        compare(drawn("flowBox:b3").opacity, 1)
        fuzzyCompare(drawn("flowLeader:c4").opacity, World.DIM_OPACITY, 1e-6)
        // The mode tag and the live words are the box's own children: they fade with it.
        verify(drawn("flowBox:s2").modeTag === "Combat")
    }

    function test_choosing_all_modes_draws_everything_normal_again() {
        var c = JSON.parse(dimChart())
        c.modeFocus = ""
        function clear(list) { (list || []).forEach(function(e) { delete e.dim }) }
        clear(c.bindings); clear(c.boxes); clear(c.central); clear(c.leaders)
        delete c.modes[1].inherited.dim
        win.ed.chartJson = JSON.stringify(c)
        wait(20)
        var names = ["flowBox:s2", "flowBox:b2", "flowGate:s5/mode", "flowCentralGate:1:mode:", "flowInheritedChip",
                     "flowLeader:c2", "flowLeader:c4", "flowRowLine:s2:0"]
        for (var i = 0; i < names.length; i++)
            compare(drawn(names[i]).opacity, 1, names[i])
        compare(win.canvas.hitAt(104, 228).kind, "start")
    }

    // ---- no hits: not clicked, selected, dragged, connected or dropped on ------

    function test_a_point_over_a_faint_item_is_empty_chart() {
        var faint = [[104, 228, "s2's box"], [304, 226, "the gate drawn once"], [204, 240, "s2's line into it"],
                     [304, 368, "s5's own gate"], [504, 228, "b2"], [404, 237, "c2"], [104, 488, "the free box"],
                     [264, 608, "the inherited chip"]]
        for (var i = 0; i < faint.length; i++) {
            var hit = win.canvas.hitAt(faint[i][0], faint[i][1])
            compare(hit.kind, "chart", faint[i][2])
        }
        // The items of the chosen mode are hit as before.
        compare(win.canvas.hitAt(104, 68).kind, "start")
        compare(win.canvas.hitAt(304, 68).kind, "gate")
        compare(win.canvas.hitAt(504, 68).kind, "box")
        compare(win.canvas.hitAt(784, 148).kind, "box")
        compare(win.canvas.hitAt(304, 68).gate.id, "s1/mode")
    }

    function test_a_click_on_a_faint_box_selects_nothing() {
        mouseClick(mouse(), 104, 228)
        compare(callsOf("select.box").length, 0)
        // A click on empty chart selects nothing (16 S82).
        compare(callsOf("select.none").length, 1)
        mouseClick(mouse(), 504, 228, Qt.LeftButton, Qt.ControlModifier)
        compare(callsOf("select.box").length, 0)
        mouseClick(mouse(), 504, 68)
        compare(callsOf("select.box").length, 1)
        compare(callsOf("select.box")[0].args.box, "b1")
    }

    function test_a_faint_box_cannot_be_dragged() {
        var m = mouse()
        mousePress(m, 504, 228)
        for (var i = 1; i <= 4; i++)
            mouseMove(m, 504 + 30 * i, 228 + 20 * i, 0, Qt.LeftButton)
        mouseRelease(m, 624, 308)
        compare(callsOf("box.move").length, 0)
        compare(callsOf("select.box").length, 0)
        // The press started a band on empty chart instead (16 S82).
        compare(callsOf("select.area").length, 1)
    }

    function test_a_faint_box_is_no_target_for_a_connection_or_a_drop() {
        // A leader drawn from b1's out point let go over b2 (16 S78): nothing to connect to, the
        // point over it is empty chart, so the leader keeps a free end (L5).
        var m = mouse()
        mousePress(m, 584, 68)
        for (var i = 1; i <= 4; i++)
            mouseMove(m, 584 - 20 * i, 68 + 40 * i, 0, Qt.LeftButton)
        mouseRelease(m, 504, 228)
        compare(callsOf("leader.draw").filter(function(c) { return c.args.to_box !== undefined }).length, 0)
        // A library row over s5's control box lands on blank canvas, not onto it (16 S200).
        compare(win.canvas.dropCheck("Map to vJoy", 104, 368).onto, "")
        compare(win.canvas.dropCheck("Map to vJoy", 104, 68).onto, "s1")
        win.canvas.dropLeave()
        // A Setup control over b2's way in is not taken (16 S204); over b1's it is.
        var c = { device: "dev", control: "button 7" }
        verify(!win.canvas.setupCheck(c, 424, 228).ok)
        verify(win.canvas.setupCheck(c, 424, 68).ok)
        win.canvas.dropLeave()
        // A Setup control let go over a faint box is let go on empty chart (D-16-FREE-CONTROL).
        verify(win.canvas.controlCheck(104, 228))
    }

    function test_the_right_click_menu_over_a_faint_box_is_the_charts() {
        mouseClick(mouse(), 504, 228, Qt.RightButton)
        tryVerify(function() { return win.canvas.menu.opened })
        compare(win.canvas.menu.context.kind, "chart")
        win.canvas.menu.close()
        wait(50)
        // Over the chosen mode's box it is the box's menu, as before.
        mouseClick(mouse(), 504, 68, Qt.RightButton)
        tryVerify(function() { return win.canvas.menu.context && win.canvas.menu.context.kind === "box" })
        compare(win.canvas.menu.context.node.id, "b1")
        win.canvas.menu.close()
    }
}
