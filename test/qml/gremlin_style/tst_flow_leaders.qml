// SPDX-License-Identifier: GPL-3.0-only
//
// The leaders of the Binding Flow Editor's canvas (to-do 272 L1-L5, L12, L15; contract
// 2026-12-25-leaders, CANVAS): qml/FlowLeader.qml and qml/flow_leaders.js drawn and driven
// through the real FlowCanvas over a stand-in for the window's FlowEditor (chart_json with
// `leaders`, contract 2.4) and an `act` that records each declared id the canvas runs (R2).
// No Rust: what Rust answers is the stand-in's. Every case fails on the code before the
// leaders: there was no flow_leaders.js nor FlowLeader.qml (the file does not load), chart_json
// had `connections` and a line could not be styled, left loose, dragged by its ends or bent
// at a spine. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_leaders.js" as Leaders
import "../../../qml/flow_drag.js" as FlowDrag

TestCase {
    id: testCase
    name: "FlowLeaders"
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

    // A control s1 -> Tempo b1 (c1, right-angle, the default look); Tempo's short point ->
    // Map to vJoy b2 (c2: straight, weight 2.0, orange, dashed, a solid arrowhead at its input
    // end); Tempo's long point -> Map to vJoy b3 through a spine (c3: right-angle, then curved);
    // Response b4's point -> a free end (c4, loose, dotted); a free end -> b4's way in (c5,
    // loose). Places in chart units, no gates (no `gate_places`).
    function chart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1000, h: 520 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: true,
                         control: { device: "dev", device_name: "T.16000M", control: "button 3", label: "Button 3" },
                         place: { x: 24, y: 40 }, gates: {}, gate_places: {} }],
            central: [],
            boxes: [
                { id: "b1", kind: "tempo", name: "Tempo", line: "300 ms", mode: 0, binding: "s1",
                  place: { x: 324, y: 40 }, placed: true, keeps_running_while_paused: false,
                  points: [{ name: "short", label: "short", number_shown: false },
                           { name: "long", label: "long", number_shown: false }] },
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 2 · Button 1", mode: 0,
                  place: { x: 624, y: 40 }, placed: true, keeps_running_while_paused: false, points: [] },
                { id: "b3", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 2 · Button 2", mode: 0,
                  place: { x: 624, y: 240 }, placed: true, keeps_running_while_paused: false, points: [] },
                { id: "b4", kind: "response-curve", name: "Response Curve", line: "", mode: 0,
                  place: { x: 324, y: 240 }, placed: true, keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] }
            ],
            leaders: [
                { id: "c1", from: { box: "s1", point: "" }, to: { box: "b1" }, loose: false, order: 0,
                  loop_back: false, first: "right-angle", spines: [],
                  style: { weight: 15, color: "", outline: "solid", head_start: "none", head_end: "none" } },
                { id: "c2", from: { box: "b1", point: "short" }, to: { box: "b2" }, loose: false, order: 0,
                  loop_back: false, first: "straight", spines: [],
                  style: { weight: 20, color: "#ffa500", outline: "dashed", head_start: "none", head_end: "solid" } },
                { id: "c3", from: { box: "b1", point: "long" }, to: { box: "b3" }, loose: false, order: 0,
                  loop_back: false, first: "right-angle", spines: [{ x: 550, y: 160, shape: "curved" }],
                  style: { weight: 15, color: "", outline: "solid", head_start: "none", head_end: "none" } },
                { id: "c4", from: { box: "b4", point: "out" }, to: { x: 700, y: 400 }, loose: true, order: null,
                  loop_back: false, first: "right-angle", spines: [],
                  style: { weight: 15, color: "", outline: "dotted", head_start: "none", head_end: "none" } },
                { id: "c5", from: { x: 200, y: 450 }, to: { box: "b4" }, loose: true, order: null,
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

    function same(a, b, what) {
        verify(Qt.colorEqual(a, b), (what || "colour") + ": " + a + " is not " + b)
    }

    // ---- drawing (L4, L7) ----------------------------------------------------------------

    // The default shape is today's right-angle elbow; a spine splits the leader into segments,
    // each drawn by its own shape, and the line runs through the spine.
    function test_segments_follow_their_shapes_through_the_spines() {
        compare(Leaders.segmentsOf({ x: 0, y: 0 }, { x: 100, y: 50 }, "right-angle", [])[0].pts,
                [{ x: 0, y: 0 }, { x: 50, y: 0 }, { x: 50, y: 50 }, { x: 100, y: 50 }])
        var c1 = lineOf("c1")
        compare(c1.pts, [{ x: 184, y: 68 }, { x: 324, y: 68 }])
        var c2 = lineOf("c2")
        compare(c2.segs.length, 1)
        compare(c2.segs[0].shape, "straight")
        compare(c2.pts.length, 2)
        var c3 = lineOf("c3")
        compare(c3.segs.length, 2)
        compare(c3.segs[0].shape, "right-angle")
        compare(c3.segs[0].pts.length, 4)
        compare(c3.segs[0].pts[3], { x: 550, y: 160 })
        compare(c3.segs[1].shape, "curved")
        verify(c3.segs[1].pts.length > 4, "a curve is drawn with many points")
        compare(c3.segs[1].pts[0], { x: 550, y: 160 })
        compare(c3.pts[c3.pts.length - 1], { x: 624, y: 268 })
        // Drawn: one FlowLeader per leader, its line FlowConnection's.
        verify(find("flowLeader:c3") !== null)
        compare(find("flowConnection:c3").pts.length, c3.pts.length)
    }

    // Weight, colour, outline and arrowheads come from the leader's style (L4).
    function test_a_leaders_style_is_drawn() {
        var line = find("flowConnection:c2")
        compare(line.weight, 20)
        compare(line.outline, "dashed")
        verify(line._dashed)
        same(line.ink, "#ffa500", "c2's colour")
        var leader = find("flowLeader:c2")
        verify(find("flowLeaderHead:end", leader).visible)
        verify(!find("flowLeaderHead:start", leader).visible)
        // The default look: theme colour, solid, weight 1.5, no heads.
        var plain = find("flowConnection:c1")
        compare(plain.weight, 15)
        verify(!plain._dashed)
        same(plain.ink, Style.fgSoft, "c1's colour")
        verify(!find("flowLeaderHead:end", find("flowLeader:c1")).visible)
    }

    // A loose leader is dimmer and dashed (its own dotted kept) with an open ring at each free
    // end, and never lit (L6, L7).
    function test_a_loose_leader_is_dim_and_dashed_with_an_open_ring() {
        var c4 = find("flowLeader:c4")
        verify(c4.loose)
        fuzzyCompare(find("flowLeaderBody", c4).opacity, 0.6, 1e-6)
        compare(find("flowConnection:c4").outline, "dotted")
        verify(find("flowLeaderRing:input", c4).visible)
        verify(!find("flowLeaderRing:output", c4).visible)
        var c5 = find("flowLeader:c5")
        compare(find("flowConnection:c5").outline, "dashed")
        verify(find("flowLeaderRing:output", c5).visible)
        verify(!find("flowLeaderRing:input", c5).visible)
        compare(find("flowLeaderBody", find("flowLeader:c1")).opacity, 1)
        // A light naming it does not light it.
        win.ed.lightsJson = JSON.stringify({ status: "", controls: [{ key: "dev/button 3", n: 1, event: "press",
                                                                       boxes: [], gates: [],
                                                                       connections: [{ id: "c4", tip: "" }] }] })
        wait(20)
        verify(!c4.lit)
    }

    // ---- drawing a leader (L5) -------------------------------------------------------------

    // Press on a box's point and drag: a line follows the pointer and the way in under it is
    // ringed green; let go there, one leader.draw with both ends.
    function test_a_drag_from_a_point_draws_a_line_and_rings_the_target() {
        dragPath(484, 59, 624, 268, false)
        verify(find("flowDragLine").visible)
        var ring = find("flowDragTarget")
        verify(ring.visible)
        verify(!ring.refused)
        compare(ring.x + ring.width / 2, 624)
        compare(ring.y + ring.height / 2, 268)
        compare(win.ed.checks[win.ed.checks.length - 1], ["b1", "short", "b3"])
        mouseRelease(mouse(), 624, 268)
        compare(callsOf("leader.draw").length, 1)
        compare(callsOf("leader.draw")[0].args, { from_box: "b1", from_point: "short", to_box: "b3", to_x: 624, to_y: 268 })
        verify(!find("flowDragLine").visible)
        verify(!ring.visible)
    }

    // Let go on empty map: the free end lands where Snap to Grid puts it (L5, L12).
    function test_let_go_on_empty_map_leaves_a_free_end_on_the_grid() {
        win.canvas.snapOn = true
        win.canvas.gridSize = 8
        dragPath(484, 268, 551, 333, true)
        var draws = callsOf("leader.draw")
        compare(draws.length, 1)
        compare(draws[0].args, { from_box: "b4", from_point: "out", to_x: 552, to_y: 336 })
    }

    // A refused fit: the ring goes red, the sentence shows at the pointer, and the leader is
    // still drawn with the end where it was let go (Rust leaves it free, L5 answer 88 a).
    function test_a_refused_target_rings_red_and_still_draws() {
        var sentence = "Not connected: Axis Delta takes an axis; this point sends a button."
        win.ed.refuse = sentence
        dragPath(484, 59, 640, 70, false)
        verify(find("flowDragTarget").refused)
        verify(find("flowDragLine").refused)
        compare(find("flowRefusalText").text, sentence)
        mouseRelease(mouse(), 640, 70)
        compare(callsOf("leader.draw")[0].args, { from_box: "b1", from_point: "short", to_box: "b2", to_x: 640, to_y: 70 })
    }

    // ---- hover, select, ends and spines (L2, L12, L15) ------------------------------------

    // Hover draws a leader brighter; a click selects it (one select.leader); selected it is
    // green with a handle at each end.
    function test_hover_brightens_and_a_click_selects() {
        mouseMove(mouse(), 254, 68)
        compare(win.canvas.hoverLeader, "c1")
        verify(find("flowLeader:c1").hover)
        verify(!Qt.colorEqual(find("flowConnection:c1").ink, Style.fgSoft), "hover is brighter")
        mouseClick(mouse(), 254, 68)
        compare(callsOf("select.leader").length, 1)
        compare(callsOf("select.leader")[0].args, { id: "c1" })
        select(["c1"])
        var leader = find("flowLeader:c1")
        verify(leader.selected)
        same(find("flowConnection:c1").ink, Style.ok, "selected")
        verify(find("flowLeaderHandle:end:output", leader) !== null)
        verify(find("flowLeaderHandle:end:input", leader) !== null)
        mouseMove(mouse(), 254, 200)
        compare(win.canvas.hoverLeader, "")
    }

    // A selected leader's end dragged off its point follows the pointer and, let go on empty
    // map, runs one leader.moveEnd there (it is detached by Rust, L2).
    function test_an_end_dragged_off_its_point_moves_free() {
        select(["c2"])
        dragPath(624, 68, 700, 150, false)
        compare(lineOf("c2").b, { x: 700, y: 150 })
        mouseRelease(mouse(), 700, 150)
        compare(callsOf("leader.moveEnd").length, 1)
        compare(callsOf("leader.moveEnd")[0].args, { id: "c2", end: "input", x: 700, y: 150 })
        compare(callsOf("leader.draw").length, 0)
    }

    // Let go on another box's way in: one leader.reconnect, checked with the end that stays.
    function test_an_end_dragged_onto_another_box_reconnects() {
        select(["c2"])
        dragPath(624, 68, 624, 268, true)
        compare(callsOf("leader.reconnect").length, 1)
        compare(callsOf("leader.reconnect")[0].args, { id: "c2", end: "input", box: "b3", x: 624, y: 268 })
        compare(win.ed.checks[win.ed.checks.length - 1], ["b1", "short", "b3"])
        // The output end looks for a point: onto Response Curve's point.
        win.calls = []
        dragPath(484, 59, 484, 268, true)
        compare(callsOf("leader.reconnect")[0].args, { id: "c2", end: "output", box: "b4", point: "out", x: 484, y: 268 })
    }

    // A loose leader's free end is taken without selecting it first (its ring is drawn).
    function test_a_free_end_is_dragged_without_selecting() {
        dragPath(700, 400, 720, 424, true)
        compare(callsOf("leader.moveEnd")[0].args, { id: "c4", end: "input", x: 720, y: 424 })
    }

    // A selected leader's spine: a press selects it, a drag moves it, snapped to the grid.
    function test_a_spine_is_selected_and_dragged_on_the_grid() {
        select(["c3"])
        win.canvas.snapOn = true
        win.canvas.gridSize = 8
        dragPath(550, 160, 563, 171, true)
        compare(callsOf("select.leader")[0].args, { id: "c3", spine: 0 })
        compare(callsOf("leader.spine.move").length, 1)
        compare(callsOf("leader.spine.move")[0].args, { id: "c3", index: 0, x: 560, y: 168 })
        select(["c3"], { leader: "c3", index: 0 })
        compare(find("flowLeader:c3").spine, 0)
    }

    // Moving a box takes its leaders with it while the drag goes (L3); one box.move at the end.
    function test_moving_a_box_takes_its_leaders_with_it() {
        dragPath(700, 60, 760, 100, false)
        compare(lineOf("c2").b, { x: 684, y: 108 })
        var drawn = find("flowConnection:c2").pts
        compare(drawn[drawn.length - 1], { x: 684, y: 108 })
        mouseRelease(mouse(), 760, 100)
        compare(callsOf("box.move").length, 1)
    }

    // Esc drops an end drag: no call.
    function test_esc_cancels_an_end_drag() {
        select(["c2"])
        dragPath(624, 68, 700, 150, false)
        keyClick(Qt.Key_Escape)
        mouseRelease(mouse(), 700, 150)
        compare(callsOf("leader.moveEnd").length, 0)
        compare(lineOf("c2").b, { x: 624, y: 68 })
    }

    // ---- what the menus read (contract 3, Addendum A) --------------------------------------

    // A right-click on a leader gives {kind: "leader", leader, segment, x, y}; on a spine its
    // index instead of a segment.
    function test_the_right_click_context_names_the_leader_segment_and_spine() {
        var ctx = FlowDrag.menuContext(win.canvas.hitAt(254, 68))
        compare(ctx, { kind: "leader", leader: "c1", segment: 0, x: 254, y: 68 })
        var on = lineOf("c3").segs[1].pts[8]
        var seg = FlowDrag.menuContext(win.canvas.hitAt(on.x, on.y))
        compare(seg.kind, "leader")
        compare(seg.leader, "c3")
        compare(seg.segment, 1)
        select(["c3"])
        compare(FlowDrag.menuContext(win.canvas.hitAt(550, 160)), { kind: "leader", leader: "c3", spine: 0, x: 550, y: 160 })
    }

    // leaderMid(id, segment): where Add Straight/Curved Spine puts the spine.
    function test_leader_mid_is_the_middle_of_a_segment() {
        compare(win.canvas.leaderMid("c1", 0), { x: 254, y: 68 })
        compare(win.canvas.leaderMid("c3", 0), { x: 517, y: 119 })
        compare(win.canvas.leaderMid("nope", 0), null)
    }
}
