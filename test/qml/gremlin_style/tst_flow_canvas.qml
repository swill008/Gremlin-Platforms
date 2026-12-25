// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowCanvas.qml, the Binding Flow Editor's canvas (16 S67-S82, S96, S99,
// S102-S113, S200-S203), driven with the mouse and keys over a stand-in for the
// window's FlowEditor (a QtObject with the reads the canvas calls and the JSON
// it draws) and an `act` that records each declared id the canvas runs (R2).
// No Rust: the canvas only draws chart_json and runs ids; what Rust answers is
// the stand-in's. Every case fails on the code before BINDING-FLOW wave 2: there
// was no canvas. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_cull.js" as Cull
import "../../../qml/flow_zoom.js" as Zoom
import "../../../qml/flow_find.js" as Find
import "../../../qml/flow_actions.js" as FlowActions

TestCase {
    id: testCase
    name: "FlowCanvas"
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

    // 500 bindings in one mode, each a start and one box, 80 units apart.
    function bigChart() {
        var bindings = []
        var boxes = []
        for (var i = 0; i < 500; i++) {
            bindings.push({ mode: 0, tag: "", start: "s" + i, n: 0, placed: false,
                            control: { device: "dev", device_name: "Stick", control: "button " + (i + 1),
                                       label: "Button " + (i + 1) },
                            place: { x: 24, y: 40 + 80 * i },
                            gates: { mode: { text: "Mode: Default · active", state: "active" }, pause: false },
                            gate_places: { mode: { x: 224, y: 40 + 80 * i } } })
            boxes.push({ id: "x" + i, kind: "map-to-vjoy", name: "Map to vJoy", line: "", mode: 0,
                         place: { x: 424, y: 40 + 80 * i }, placed: false, points: [],
                         keeps_running_while_paused: false })
        }
        return JSON.stringify({
            layout: layout, bounds: { x: 0, y: 0, w: 800, h: 40 + 80 * 500 },
            modes: [{ mode: "Default", parent: "" }], bindings: bindings, central: [],
            boxes: boxes, leaders: []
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

    function countPrefix(prefix, from) {
        var start = from || win.contentItem
        var n = (start.objectName || "").indexOf(prefix) === 0 ? 1 : 0
        for (var i = 0; i < start.children.length; i++)
            n += countPrefix(prefix, start.children[i])
        return n
    }

    function mouse() { return find("flowCanvasMouse") }

    function callsOf(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    // A drag from (x0, y0) to (x1, y1) in content units, in a few steps.
    function dragPath(x0, y0, x1, y1, release) {
        var m = mouse()
        mousePress(m, x0, y0)
        for (var i = 1; i <= 4; i++)
            mouseMove(m, x0 + (x1 - x0) * i / 4, y0 + (y1 - y0) * i / 4, 0, Qt.LeftButton)
        if (release)
            mouseRelease(m, x1, y1)
    }

    // ---- leaders (16 S78-S81; to-do 272 L5) ---------------------------------------

    // L5 (answer 86 a): let go on empty chart, the drawn leader keeps a free input end there.
    // Fails on the old code: a drag off every target made no call.
    function test_a_drag_ending_on_empty_chart_draws_a_leader_with_a_free_end() {
        // From the control's out point to empty chart.
        dragPath(184, 68, 500, 300, true)
        var draws = callsOf("leader.draw")
        compare(draws.length, 1)
        compare(draws[0].args, { from_box: "s1", from_point: "", to_x: 500, to_y: 300 })
        compare(win.calls.length, 1)
        verify(!find("flowDragLine").visible)
    }

    function test_esc_cancels_a_drag() {
        dragPath(784, 59, 900, 68, false)
        verify(find("flowDragLine").visible)
        keyClick(Qt.Key_Escape)
        verify(!find("flowDragLine").visible)
        mouseRelease(mouse(), 900, 68)
        compare(callsOf("leader.draw").length, 0)
        compare(callsOf("select.none").length, 0)
    }

    // One leader.draw with both ends and the let-go place (a refused fit leaves that end free
    // there, L5 answer 88 a). Fails on the old code: it ran connection.add.
    function test_a_drag_onto_a_box_runs_leader_draw_once() {
        dragPath(784, 59, 904, 168, true)
        var adds = callsOf("leader.draw")
        compare(adds.length, 1)
        compare(adds[0].args, { from_box: "b1", from_point: "short", to_box: "b3", to_x: 904, to_y: 168 })
        compare(win.ed.checks[win.ed.checks.length - 1], ["b1", "short", "b3"])
    }

    function test_a_drag_from_a_boxs_way_in_onto_a_point_connects_it() {
        // From Map to vJoy's way in back to Tempo, nearest its long point (16 S78): the let-go
        // end is the output end.
        dragPath(824, 168, 700, 77, true)
        var adds = callsOf("leader.draw")
        compare(adds.length, 1)
        compare(adds[0].args, { from_box: "b1", from_point: "long", to_box: "b3", from_x: 700, from_y: 77 })
        compare(win.ed.checks[win.ed.checks.length - 1], ["b1", "long", "b3"])
    }

    function test_release_over_a_red_target_runs_leader_draw_once_and_makes_no_step() {
        var sentence = "Not connected: that would make a loop without a Wait box."
        win.ed.refuse = sentence
        dragPath(984, 68, 704, 68, false)
        verify(find("flowDragLine").refused)
        verify(find("flowRefusalTip").visible)
        compare(find("flowRefusalText").text, sentence)
        // The target point is ringed red (L5).
        verify(find("flowDragTarget").visible)
        verify(find("flowDragTarget").refused)
        mouseRelease(mouse(), 704, 68)
        var adds = callsOf("leader.draw")
        compare(adds.length, 1)
        compare(adds[0].args.from_box, "b2")
        compare(adds[0].args.to_box, "b1")
        verify(!find("flowRefusalTip").visible)
    }

    function test_drawing_is_greyed_while_the_profile_is_running() {
        win.ed.running = true
        dragPath(784, 59, 904, 168, true)
        compare(callsOf("leader.draw").length, 0)
    }

    function test_a_number_shows_only_on_a_point_with_two_connections() {
        compare(find("flowConnection:c2").number, "1")
        compare(find("flowConnection:c3").number, "2")
        // b2's point has one connection: no number, whatever chart_json sends.
        compare(find("flowConnection:c4").number, "")
        compare(find("flowConnection:c1").number, "")
        verify(find("flowConnectionNumber", find("flowConnection:c2")).visible)
        verify(!find("flowConnectionNumber", find("flowConnection:c4")).visible)
    }

    function test_a_single_point_has_no_label() {
        var single = find("flowBox:b2")
        verify(!find("flowPointLabel:out", single).visible)
        var two = find("flowBox:b1")
        verify(find("flowPointLabel:short", two).visible)
        verify(find("flowPointLabel:long", two).visible)
    }

    function test_the_wait_loop_back_is_dashed_with_a_mark() {
        var loop = find("flowConnection:c5")
        verify(loop.loopBack)
        verify(find("flowLoopMark", loop).visible)
        var plain = find("flowConnection:c2")
        verify(!plain.loopBack)
        verify(!find("flowLoopMark", plain).visible)
    }

    // The menu's rows after Undo, Redo and their divider (LG17 78 a: every menu of the map starts
    // with them; tst_flow_canvas_menu.qml checks them).
    function _body(m) {
        var q = m.quick.slice()
        while (q.length && (q[0].actionId === "flowEditor.undo" || q[0].actionId === "flowEditor.redo"))
            q.shift()
        if (q.length && q[0].kind === "separator")
            q.shift()
        return q
    }

    function test_the_connection_menu_offers_move_earlier_and_later() {
        var m = win.canvas.menu.modelFor({ kind: "leader", leader: "c2" })
        // L10, L11: Delete Leader is the Leader section's (the Mapping Editor's names), not a
        // quick row.
        compare(_body(m).map(function(r) { return r.text }), ["Move Earlier", "Move Later"])
        _body(m)[0].run()
        _body(m)[1].run()
        compare(callsOf("connection.moveEarlier")[0].args.connection, "c2")
        compare(callsOf("connection.moveLater")[0].args.connection, "c2")
    }

    // 16 S21 (changed 2026-12-24, Move Earlier/Later at the ends a), as the Mapping Editor's
    // 07 S135: at the ends the connection's and the control box's Move Earlier / Move Later
    // stay in the menu, greyed, with the reason as the tip; the other direction is on. Fails
    // on the old code: the connection's rows were hidden (no shownOff) and the control
    // box's were always on.
    function test_move_rows_at_the_ends_stay_greyed_with_the_reason() {
        win.ed.moveWhys = { "c2 earlier": "It is already the first connection.",
                            "s1 later": "It is already the last binding." }
        var c = win.canvas.menu.modelFor({ kind: "leader", leader: "c2" })
        compare(_body(c)[0].text, "Move Earlier")
        compare(_body(c)[0].enabled, false)
        compare(_body(c)[0].shownOff, true)
        compare(_body(c)[0].tip, "It is already the first connection.")
        compare(_body(c)[1].text, "Move Later")
        compare(_body(c)[1].enabled, true)
        // After Reset Size and its divider (55 a, LG9: a control's box can be resized).
        var s = win.canvas.menu.modelFor({ kind: "start", node: win.canvas.nodes["s1"] })
        compare(_body(s)[3].text, "Move Earlier")
        compare(_body(s)[3].enabled, true)
        compare(_body(s)[4].text, "Move Later")
        compare(_body(s)[4].enabled, false)
        compare(_body(s)[4].shownOff, true)
        compare(_body(s)[4].tip, "It is already the last binding.")
    }

    // Insert is the row menu's submenu, from the one OfferedKinds converter
    // (control_menu_insert.js): on empty chart a kind runs box.add there; on a
    // control's box it runs box.add after it, with no point.
    function test_insert_lists_the_kinds_that_fit_and_runs_box_add() {
        win.ed.kinds = JSON.stringify({ quick: [{ tag: "map-to-vjoy", name: "Map to vJoy" }],
                                        groups: [{ title: "Logic and Timing",
                                                   kinds: [{ tag: "tempo", name: "Tempo" }] }] })
        var m = win.canvas.menu.modelFor({ kind: "chart", x: 300.4, y: 250 })
        var insert = _body(m)[0]
        compare(insert.kind, "submenu")
        compare(insert.quick.map(function(r) { return r.text }), ["Map to vJoy"])
        compare(insert.sections[0].items[0].text, "Tempo")
        insert.quick[0].run()
        compare(callsOf("box.add")[0].args, { kind: "map-to-vjoy", x: 300, y: 250 })
        var start = win.canvas.menu.modelFor({ kind: "start", node: win.canvas.nodes["s1"] })
        _body(start)[5].sections[0].items[0].run()
        compare(callsOf("box.add")[1].args, { kind: "tempo", after: { box: "s1" } })
    }

    // ---- selecting and moving (16 S82, S96) -----------------------------------

    // One call for the grabbed box, at its world point (its drawn place as it
    // is, D-16-WORLD-CANVAS); Rust moves the rest of the selection. Fails on the
    // old code: it sent the drawn place less the box's `origin` (its band's top).
    function test_a_move_of_selected_boxes_is_one_call_on_release() {
        win.ed.selectionJson = JSON.stringify({ boxes: ["b2", "b3"], leaders: [] })
        var m = mouse()
        mousePress(m, 880, 50)
        for (var i = 1; i <= 5; i++)
            mouseMove(m, 880 + 6 * i, 50 + 4 * i, 0, Qt.LeftButton)
        compare(callsOf("box.move").length, 0)
        // Both selected boxes are drawn where the drag has them.
        compare(find("flowBox:b3").y, 160)
        mouseRelease(m, 910, 70)
        var moves = callsOf("box.move")
        compare(moves.length, 1)
        compare(moves[0].args, { box: "b2", x: 854, y: 60 })
        compare(callsOf("select.box").length, 0)
    }

    function test_a_band_on_empty_chart_selects_the_area_and_a_click_selects_none() {
        dragPath(450, 200, 950, 380, true)
        var areas = callsOf("select.area")
        compare(areas.length, 1)
        compare(areas[0].args, { x: 450, y: 200, width: 500, height: 180 })
        mouseClick(mouse(), 500, 300)
        compare(callsOf("select.none").length, 1)
    }

    function test_double_click_on_a_box_runs_box_edit() {
        mouseDoubleClickSequence(mouse(), 700, 60)
        var edits = callsOf("box.edit")
        compare(edits.length, 1)
        compare(edits[0].args.box, "b1")
    }

    function test_double_click_runs_gate_open_on_a_claim_gate_only() {
        mouseDoubleClickSequence(mouse(), 300, 68)
        compare(callsOf("gate.open").length, 0)
        mouseDoubleClickSequence(mouse(), 500, 68)
        var opens = callsOf("gate.open")
        compare(opens.length, 1)
        compare(opens[0].args, { start: "s1", gate: "claim" })
    }

    // D-16-MOVE-ANY (16 S72, S74, S96): a gate and a mode's inherited chip take a
    // click selection and a drag moves them, one box.move on release in saved
    // units (a gate's from its control's box, the chip's its world point,
    // D-16-WORLD-CANVAS). Fails on the old code: a press on a gate or a chip ran
    // nothing; then the chip's place was sent from its row's top.
    function test_a_gate_takes_a_click_selection_and_a_drag_moves_it() {
        mouseClick(mouse(), 300, 68)
        var picks = callsOf("select.box")
        compare(picks.length, 1)
        compare(picks[0].args, { box: "s1/mode", add: false })
        verify(find("flowGate:s1/mode").selected)
        verify(!find("flowGate:s1/claim").selected)
        dragPath(300, 68, 330, 88, true)
        var moves = callsOf("box.move")
        compare(moves.length, 1)
        compare(moves[0].args, { box: "s1/mode", x: 230, y: 20 })
    }

    function test_the_inherited_chip_takes_a_click_selection_and_a_drag_moves_it() {
        var chip = find("flowInheritedChip")
        verify(chip.visible)
        var p = chip.mapToItem(mouse(), 40, chip.height / 2)
        mouseClick(mouse(), p.x, p.y)
        var picks = callsOf("select.box")
        compare(picks.length, 1)
        compare(picks[0].args, { box: "inherited/Combat", add: false })
        verify(chip.selected)
        dragPath(p.x, p.y, p.x + 40, p.y + 12, true)
        var moves = callsOf("box.move")
        compare(moves.length, 1)
        compare(moves[0].args, { box: "inherited/Combat", x: 64, y: 452 })
    }

    // ---- zoom and the one plane (16 S102-S104) ----------------------------------

    function test_below_60_percent_boxes_draw_as_chips() {
        win.ed.zoomPercent = 59
        verify(win.canvas.chips)
        verify(!find("flowBoxLine", find("flowBox:b1")).visible)
        verify(find("flowGate:s1/folded") !== null)
        compare(find("flowGateText", find("flowGate:s1/folded")).text, "Mode · Claim")
        verify(find("flowGate:s1/mode") === null)
        var combat = find("flowInheritedChip")
        verify(combat.visible)
        verify(!find("flowInheritedSub", combat).visible)
        compare(countPrefix("flowInheritedChip"), 1, "Default inherits nothing: one chip")
        win.ed.zoomPercent = 60
        verify(!win.canvas.chips)
        verify(find("flowBoxLine", find("flowBox:b1")).visible)
        verify(find("flowGate:s1/mode") !== null)
        verify(find("flowGate:s1/claim") !== null)
        verify(find("flowInheritedSub", combat).visible)
    }

    function test_zoom_is_kept_from_10_to_400_percent() {
        compare(Zoom.clamp(5, layout), 10)
        compare(Zoom.clamp(1000, layout), 400)
        compare(Zoom.step(100, 1, layout), 125)
        compare(Zoom.step(100, -1, layout), 80)
        compare(Zoom.step(400, 1, layout), 400)
        compare(Zoom.step(10, -1, layout), 10)
        verify(Zoom.isChip(59, layout))
        verify(!Zoom.isChip(60, layout))
        win.canvas.zoomStep(1)
        compare(callsOf("zoom")[0].args.percent, 125)
    }

    // 16 S105: "into view" leaves out the part of the chart under an open unpinned side
    // panel. Fails on the old code: the box at x 1024..1184 counted as in view while the
    // panel (400 wide) covered it, so the chart stayed where it was.
    function test_bring_into_view_leaves_out_the_part_under_a_panel() {
        var view = find("flowCanvasView")
        verify(view !== null)
        win.canvas.coveredRight = 400
        win.canvas.bringIntoView(["b4"])
        var right = (1024 + testCase.layout.box.w) * win.canvas.zoom + win.canvas.panX
        verify(right <= view.width - 400 + 1, "the box ends at " + right + ", the visible part at " + (view.width - 400))
    }

    // 16 S105, covered left: the box is brought to the right of a left panel. Fails on the old
    // code: it had no coveredLeft and put the box at the view's own left edge.
    function test_bring_into_view_with_a_left_panel_clears_it() {
        var view = find("flowCanvasView")
        win.ed.zoomPercent = 400
        tryVerify(function() { return win.canvas.zoom === 4 })
        win.canvas.coveredLeft = 300
        win.canvas.panX = -2300
        win.canvas.bringIntoView(["b1"])
        var left = 624 * 4 + win.canvas.panX
        verify(left >= 300 - 1, "box at " + left + ", visible part from 300")
        verify(left + 160 * 4 <= view.width + 1)
    }

    // A box already wholly in the visible part does not scroll the chart; with no cover the
    // result is today's.
    function test_a_box_wholly_in_view_does_not_scroll() {
        win.canvas.bringIntoView(["b1"])
        compare(win.canvas.panX, 0)
        win.canvas.coveredRight = 300
        win.canvas.bringIntoView(["b1"])
        compare(win.canvas.panX, 0)
    }

    // Zoom to Selection centres the selection in the part of the view not under a panel.
    function test_zoom_to_selection_centres_in_the_visible_part() {
        var view = find("flowCanvasView")
        win.canvas.coveredRight = 300
        win.act("select.box", { box: "b2" })
        win.canvas.zoomToSelection()
        var seen = view.width - 300
        var centre = (824 + 80) * win.canvas.zoom + win.canvas.panX
        compare(Math.round(centre - seen / 2), 0)
    }

    function test_only_boxes_in_view_are_made() {
        win.ed.chartJson = bigChart()
        var made = countPrefix("flowBox:")
        verify(made > 0)
        verify(made < 200, "made " + made + " of 1000 boxes")
        verify(find("flowBox:s0") !== null)
        verify(find("flowBox:s499") === null)
        win.canvas.bringIntoView(["s499"])
        verify(find("flowBox:s499") !== null)
        verify(find("flowBox:s0") === null)
    }

    // A small scroll or a resize step keeps the boxes already made
    // (16 S103); before, each one made every box again.
    function test_a_small_scroll_or_resize_remakes_nothing() {
        win.ed.chartJson = bigChart()
        var box = find("flowBox:s2")
        var items = find("flowItems")
        verify(box !== null)
        win.canvas.panY = -40
        verify(find("flowBox:s2") === box)
        win.height = 660
        verify(find("flowItems") === items)
        verify(find("flowBox:s2") === box)
        // Far away, what is made follows.
        win.canvas.panY = -20000
        verify(find("flowBox:s2") === null)
    }

    // A new view (status_json.shown) brings each mode's first binding into view (2.3).
    function test_a_new_view_brings_its_bindings_into_view() {
        win.ed.chartJson = bigChart()
        win.canvas.panY = -20000
        verify(find("flowBox:s0") === null)
        win.ed.statusJson = JSON.stringify({ view: "View 100%", shown: "Showing: Stick · Button 1" })
        tryVerify(function() { return find("flowBox:s0") !== null })
        compare(win.canvas.panY, 0)
    }

    // D-16-NO-BANDS (the user, 2026-12-24: "... with no bands"): the chart is one
    // blank plane. No band rectangle, band title or lane is drawn; every item of
    // every mode, the Combat chip too, is in the one layer of items, at its world
    // point. Fails on the old code: each mode's band was a FlowLane with its
    // titled rectangle ("Mode Default") and its own items.
    function test_no_band_is_drawn_and_every_item_is_in_one_layer() {
        compare(countPrefix("flowLane"), 0)
        verify(!hasText(win.contentItem, "Mode Default"), "no band title")
        var items = find("flowItems")
        verify(items !== null)
        compare(items.x, 0)
        compare(items.y, 0)
        verify(find("flowBox:s1", items) !== null)
        verify(find("flowBox:b4", items) !== null)
        var chip = find("flowInheritedChip", items)
        compare(chip.x, 24)
        compare(chip.y, 440)
        // The world's first child is the grid (D-16-NO-BANDS, the background), the second
        // the labelled frames' layer (D-16-FRAMES, drawn under every item); the third draws
        // the items.
        var world = find("flowCanvasWorld")
        compare(world.children[0].objectName, "flowGrid")
        compare(world.children[1].objectName, "flowFrames")
        verify(world.children[2] === items)
    }

    // 16 S69 (D-16-NO-BANDS question 3, the approved picture 1): with two or more
    // modes each control box and inherited chip shows its mode's name in a small
    // tag above its top left; Rust gives `tag` "" with one mode and then none is
    // drawn. Fails on the old code: no tag existed.
    function test_the_mode_tag_shows_only_when_chart_json_gives_one() {
        var c = JSON.parse(smallChart())
        c.bindings[0].tag = "Default"
        c.modes[1].inherited.tag = "Combat"
        win.ed.chartJson = JSON.stringify(c)
        var tag = find("flowModeTag", find("flowBox:s1"))
        verify(tag.visible)
        compare(find("flowModeTagText", tag).text, "Default")
        verify(tag.y + tag.height <= 0, "above the box: " + tag.y)
        verify(tag.y >= -Cull.TAG_ROOM)
        var chipTag = find("flowModeTag", find("flowInheritedChip"))
        verify(chipTag.visible)
        compare(find("flowModeTagText", chipTag).text, "Combat")
        // An action box has no tag.
        verify(!find("flowModeTag", find("flowBox:b1")) || !find("flowModeTag", find("flowBox:b1")).visible)
        // One mode: `tag` "", nothing drawn.
        win.ed.chartJson = bigChart()
        verify(!find("flowModeTag", find("flowBox:s0")).visible)
    }

    // A control dropped from Setup on empty chart (16 S63, answer 13 a) is placed
    // where it was let go, anywhere on the plane: below every item and left of the
    // origin too; it sends the point only (the mode is the one the status bar shows,
    // Rust's). Fails on the old code: below the last band there was no lane under
    // the point and nothing was sent, and a point left of the origin was moved to 0.
    function test_a_control_dropped_anywhere_on_empty_chart_is_placed_at_its_point() {
        var source = { flowControl: "dev/button 7" }
        verify(win.canvas.controlCheck(300, 640))
        verify(win.canvas.controlDropAt(win.canvas.controlName({ source: source }), 300, 640))
        verify(win.canvas.controlDropAt("dev/button 8", 40, 300))
        var placed = callsOf("control.place")
        compare(placed.length, 2)
        compare(placed[0].args, { device: "dev", control: "button 7", x: 220, y: 612 })
        compare(placed[1].args, { device: "dev", control: "button 8", x: -40, y: 272 })
    }

    // A line drawn from a picked control's box (16 S63) adds its binding in that
    // box's own mode (chart_json's `mode` index into `modes`), wherever the box is.
    // Fails on the old code: the mode came from `chart.lanes`, which is gone.
    function test_a_line_from_a_picked_control_adds_its_binding_in_its_own_mode() {
        var c = JSON.parse(smallChart())
        c.bindings.push({ mode: 1, tag: "", start: "", n: 0, pending: true, placed: false,
                          control: { device: "dev", device_name: "T.16000M", control: "button 9",
                                     label: "Button 9" },
                          place: { x: 24, y: 240 } })
        win.ed.chartJson = JSON.stringify(c)
        verify(find("flowBox:pending:1:1") !== null)
        // Its out point is the middle of its right edge; b3's body is at (824, 140).
        dragPath(24 + 160, 240 + 28, 900, 168, true)
        var adds = callsOf("binding.add")
        compare(adds.length, 1)
        compare(adds[0].args, { device: "dev", control: "button 9", mode: "Combat", to: "b3" })
    }

    // The world is one plane: after a pan the places sent are world places
    // (also true of the old code, whose lane scroll was undone; kept as a pin).
    function test_places_sent_are_world_places_after_a_pan() {
        win.ed.chartJson = bigChart()
        win.canvas.panY = -800
        // x 700 is empty chart beside the boxes' columns.
        verify(win.canvas.dropAt("Map to vJoy", 700, 300))
        var ins = callsOf("flow.insert")
        compare(ins.length, 1)
        compare(ins[0].args, { item: "Map to vJoy", x: 620, y: 300 + 800 - 28, onto: "" })
    }

    // ---- drops from the library (16 S200, S202, S203) -------------------------

    function test_a_drop_on_empty_chart_inserts_it_there() {
        verify(win.canvas.dropAt("Map to vJoy", 500, 300))
        compare(callsOf("flow.insert")[0].args, { item: "Map to vJoy", x: 420, y: 272, onto: "" })
    }

    // LG11 (66 a): that drop reaches the editor. Its call, run by the declared flow.insert
    // (flow_actions.js, as the window's act runs it), inserts at the point with no box. Fails on
    // the old code: onto "" was looked up as a box name (not_found) and nothing was inserted.
    function test_a_drop_on_empty_chart_reaches_the_editor() {
        verify(win.canvas.dropAt("Map to vJoy", 500, 300))
        var inserted = []
        var ed = { running: false,
                   boxNamed: function(name) { return JSON.stringify(name === "" ? { error: "No box is named .", code: "not_found" } : { box: name }) },
                   insertItem: function(item, at, onto) { inserted.push([item, at, onto]); return "" } }
        var insert = FlowActions.list({ title: "Binding Flow Editor", editor: ed })
            .filter(function(a) { return a.id === "flowEditor.flow.insert" })[0]
        insert.run(callsOf("flow.insert")[0].args)
        compare(inserted, [["Map to vJoy", JSON.stringify({ x: 420, y: 272 }), ""]])
    }

    function test_a_drop_on_a_control_box_inserts_and_connects() {
        verify(win.canvas.dropAt("Map to vJoy", 104, 68))
        compare(callsOf("flow.insert")[0].args, { item: "Map to vJoy", onto: "s1" })
        verify(callsOf("flow.insert")[0].args.x === undefined && callsOf("flow.insert")[0].args.y === undefined)
    }

    function test_a_drop_anywhere_else_does_nothing() {
        verify(!win.canvas.dropAt("Map to vJoy", 704, 68))   // an action box
        verify(!win.canvas.dropAt("Map to vJoy", 300, 68))   // a gate
        win.ed.insertRefuse = "Not inserted: Map to vJoy takes a button."
        verify(!win.canvas.dropAt("Map to vJoy", 104, 68))
        win.ed.insertRefuse = ""
        win.ed.running = true
        verify(!win.canvas.dropAt("Map to vJoy", 500, 300))
        compare(callsOf("flow.insert").length, 0)
    }

    // A library row's drag is one system drag (16 S202, D-Q3 a): the drop reads the row's key
    // from the payload under the program's own data type, never from the dragged item, so a
    // row from the panel and from the Action Library window are one drag. A system drag can't
    // be driven offscreen (contract D risk 1): the event is a stand-in with the DragEvent
    // calls the DropArea makes. Fails on f8c8078d3: dragName read `source.flowItem` ("").
    function test_a_dragged_library_row_drops_by_its_payload() {
        var mime = "application/x-gremlin-library-item"
        compare(win.canvas.dragKey, mime)
        var payload = JSON.stringify({ key: "builtIn:3", name: "Short / long press", kind: "flow",
                                       fits: ["button"] })
        var event = { source: null,
                      hasFormat: function(f) { return f === mime },
                      getDataAsString: function(f) { return f === mime ? payload : "" } }
        compare(win.canvas.dragName(event), "builtIn:3")
        // Anything else carries no row: no name, no drop.
        compare(win.canvas.dragName({ source: { flowItem: "Map to vJoy" },
                                      hasFormat: function(f) { return false },
                                      getDataAsString: function(f) { return "" } }), "")
        verify(win.canvas.dropAt(win.canvas.dragName(event), 500, 300))
        compare(callsOf("flow.insert")[0].args, { item: "builtIn:3", x: 420, y: 272, onto: "" })
    }

    // 16 S192, detail 3.10 b: a library row dropped on a box's way in counts as empty chart
    // there: inserted at that point, nothing connected. Fails on f8c8078d3: an in-point took
    // no drop.
    function test_a_library_drop_on_an_in_point_connects_nothing() {
        verify(win.canvas.dropAt("builtIn:3", 824, 168))
        var ins = callsOf("flow.insert")
        compare(ins.length, 1)
        compare(ins[0].args.onto, "")
        verify(ins[0].args.x >= 0 && ins[0].args.y >= 0)
    }

    // ---- a real in-window drag through Qt's drop delivery (G1.1, 16 S202, S204) -------------

    // Moves a drag source to view point (vx, vy) of the chart: its hot spot is its top left.
    function dragSourceTo(source, vx, vy) {
        var p = find("flowCanvasView").mapToItem(win.contentItem, vx, vy)
        source.x = p.x
        source.y = p.y
    }

    // A Setup control dragged in over a box, moved on to empty chart and let go there places
    // its free control box (16 S63, S204), through Qt's own drag delivery. Fails on ff881a065:
    // the DropArea refused the DragEnter over the box (no way in there, no empty chart), Qt put
    // it on its ignore list for as long as the drag stayed inside, so neither the move onto
    // empty chart nor the drop reached it and no control.place ran.
    function test_a_setup_drag_that_enters_over_a_box_drops_on_empty_chart() {
        var s = win.setupSource
        dragSourceTo(s, 700, 60)
        compare(win.canvas.hitAt(700, 60).kind, "box")
        s.Drag.active = true
        dragSourceTo(s, 600, 200)
        dragSourceTo(s, 500, 300)
        verify(find("flowSetupDrop").containsDrag, "the drop area still holds the drag")
        s.Drag.drop()
        s.Drag.active = false
        var placed = callsOf("control.place")
        compare(placed.length, 1)
        compare(placed[0].args, { device: "dev", control: "button 8", x: 420, y: 272 })
    }

    // A drag of the library rows' data type that enters over a box is still the chart's when it
    // moves on to empty chart (the drop is checked point by point). Fails on ff881a065: the
    // refused DragEnter over the box put the area on Qt's ignore list, so it lost the drag.
    // (An in-window drag carries no data offscreen, so the row's insert itself is driven by
    // the cases above; a system drag can't be driven offscreen.)
    function test_a_library_drag_that_enters_over_a_box_stays_the_charts() {
        var s = win.rowSource
        dragSourceTo(s, 700, 60)
        s.Drag.active = true
        verify(find("flowLibraryDrop").containsDrag, "taken where it entered, over a box")
        dragSourceTo(s, 500, 300)
        verify(find("flowLibraryDrop").containsDrag, "still the chart's over empty chart")
        s.Drag.active = false
        compare(callsOf("flow.insert").length, 0)
    }

    // 16 S204, D-Q7 a: a control dragged from the Setup tree and dropped on a box's way in runs
    // flowEditor.connection.fromSetup {device, control, target}. The source carries
    // `setupControl` (FlowSetupPanel.qml); an in-window drag, so the DropArea's event has that
    // source. Fails on f8c8078d3: the canvas took no Setup drop.
    function test_a_setup_control_on_an_in_point_runs_from_setup() {
        var control = { device: "dev", control: "button 3" }
        compare(win.canvas.setupKey, "application/x-gremlin-setup-control")
        compare(win.canvas.setupControlOf({ source: { setupControl: control } }), control)
        compare(win.canvas.setupControlOf({ source: { flowItem: "x" } }), null)
        verify(win.canvas.setupCheck(control, 824, 168).ok)          // Map to vJoy's way in
        verify(win.canvas.setupDropAt(control, 824, 168))
        var ins = callsOf("connection.fromSetup")
        compare(ins.length, 1)
        compare(ins[0].args, { device: "dev", control: "button 3", target: "b3" })
        // The box lights as a library drop's target does while the drag is over it.
        win.canvas.setupCheck(control, 824, 168)
        compare(win.canvas.targetOf("b3"), "ok")
        win.canvas.dropLeave()
        compare(win.canvas.targetOf("b3"), "")
        // A control the box doesn't take (S190) or a running profile is refused: no call.
        win.ed.setupRefuse = "Not connected: Button 3 can't go into Map to vJoy."
        verify(!win.canvas.setupCheck(control, 824, 168).ok)
        verify(!win.canvas.setupDropAt(control, 824, 168))
        win.ed.setupRefuse = ""
        win.ed.running = true
        verify(!win.canvas.setupDropAt(control, 824, 168))
        compare(callsOf("connection.fromSetup").length, 1)
    }

    // 16 S204 / 16 S63: a Setup control on empty chart, a gate, a box's body or a control's box does
    // nothing (pin).
    function test_a_setup_control_on_empty_chart_does_nothing() {
        var control = { device: "dev", control: "button 3" }
        verify(!win.canvas.setupDropAt(control, 500, 300))    // empty chart
        verify(!win.canvas.setupDropAt(control, 300, 68))     // a gate
        verify(!win.canvas.setupDropAt(control, 704, 68))     // an action box
        verify(!win.canvas.setupDropAt(control, 104, 68))     // a control's box
        verify(!win.canvas.setupDropAt(null, 824, 168))       // no control carried
        compare(callsOf("connection.fromSetup").length, 0)
        compare(win.calls.length, 0)
    }

    // 16 S205 (source): with boxes selected, pressing one and moving it off the chart starts
    // FlowSelectionDrag (one system drag, MIME application/x-gremlin-flow-selection, the selected
    // ids); the boxes are not moved. Inside the chart the same move still moves the boxes (S96),
    // and with nothing selected no drag starts. The drag runs as Qt's own in this window
    // (`system` false): a system drag can't be driven offscreen (contract D risk 1).
    // Fails on f8c8078d3: no FlowSelectionDrag.
    function test_selected_boxes_start_a_selection_drag() {
        var mime = "application/x-gremlin-flow-selection"
        var sd = win.canvas.selectionDrag
        sd.system = false
        win.ed.selectionJson = JSON.stringify({ boxes: ["b1", "b2"], leaders: [] })
        var m = mouse()
        mousePress(m, 704, 68)                     // Tempo, selected with Smart Toggle
        mouseMove(m, 720, 80, 0, Qt.LeftButton)
        mouseMove(m, 760, 90, 0, Qt.LeftButton)
        verify(!sd.active)                         // still on the chart: it moves the boxes
        mouseMove(m, 760, -10, 0, Qt.LeftButton)   // off the chart
        verify(sd.active)
        compare(sd.Drag.keys, [mime])
        compare(JSON.parse(sd.Drag.mimeData[mime]), { boxes: ["b1", "b2"] })
        compare(sd.payload, { boxes: ["b1", "b2"] })
        mouseRelease(m, 760, -10)
        sd.stop()
        compare(callsOf("box.move").length, 0)
        verify(!win.canvas.drag.kind)
    }

    function test_no_selection_drag_without_a_selection_or_inside_the_chart() {
        var sd = win.canvas.selectionDrag
        sd.system = false
        // Nothing selected: a press on empty chart is a band, which never becomes a drag.
        dragPath(500, 300, 600, -10, false)
        verify(!sd.active)
        mouseRelease(mouse(), 600, -10)
        // A box moved inside the chart is a move, not a drag.
        win.ed.selectionJson = JSON.stringify({ boxes: ["b1", "b2"], leaders: [] })
        dragPath(704, 68, 740, 100, true)
        verify(!sd.active)
        compare(callsOf("box.move").length, 1)
        // A start with nothing to carry starts none.
        verify(!sd.start([]))
        verify(!sd.active)
    }

    // ---- the live layer (16 S105, S107-S113) ----------------------------------

    // A control's lights (D-16-LIGHTS-PER-CONTROL): a new event on the same control
    // replaces them.
    function test_lights_fade_after_2_s_and_a_new_record_replaces_the_old() {
        win.ed.running = true
        // The canvas's own fade (16 S107): still lit at 1.5 s, out by 2 s.
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 0, boxes: [{ id: "b4" }] })
        compare(find("flowBox:b4").light, "lit")
        wait(1500)
        compare(find("flowBox:b4").light, "lit")
        tryCompare(find("flowBox:b4"), "light", "", 1100)
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: "b1" }],
                                             connections: [{ id: "c2", tip: "Tempo → Smart Toggle · 0.02 ms" }] })
        compare(find("flowBox:b1").light, "lit")
        verify(find("flowConnection:c2").lit)
        win.ed.lightsJson = oneControl({ event: "release", at_ms: 2, boxes: [{ id: "b2" }] })
        compare(find("flowBox:b1").light, "")
        compare(find("flowBox:b2").light, "lit")
        verify(!find("flowConnection:c2").lit)
        // Stopping the profile clears the lights (16 S113).
        win.ed.running = false
        compare(find("flowBox:b2").light, "")
    }

    // D-16-LIGHTS-PER-CONTROL (the user, 2026-12-24: "give the input and output a diffrent
    // color so it stands out"): while lit, the control's box and an output box are solid
    // bright green with dark words; a box between them is green as a lit gate is. Fails on the
    // old code: every lit box was filled okFillDeep, near black, with light words.
    function test_a_lit_control_box_and_output_box_are_bright() {
        win.ed.running = true
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1,
                                         boxes: [{ id: "s1" }, { id: "b1" }, { id: "b3", output: true }] })
        var body = function(id) { return find("flowBoxBody", find("flowBox:" + id)) }
        var title = function(id) { return find("flowBoxTitle", find("flowBox:" + id)) }
        compare(find("flowBox:b3").light, "output")
        verify(Qt.colorEqual(body("s1").color, Style.okBright), "the control's box: " + body("s1").color)
        verify(Qt.colorEqual(body("b3").color, Style.okBright), "the output box: " + body("b3").color)
        verify(Qt.colorEqual(body("b1").color, Style.okFill), "a box between them: " + body("b1").color)
        verify(Qt.colorEqual(title("s1").color, Style.okBrightText), "dark words on the bright fill")
        verify(Qt.colorEqual(title("b3").color, Style.okBrightText), "dark words on the bright fill")
        verify(Qt.colorEqual(title("b1").color, Style.fgStrong), "light words on green")
        verify(!Qt.colorEqual(Style.okBrightText, Style.okBright))
        // The profile stops: no lights (16 S113).
        win.ed.running = false
        verify(Qt.colorEqual(body("s1").color, Style.bgRaised))
        verify(Qt.colorEqual(body("b3").color, Style.bgCard))
    }

    // The stop words stay on one line (16 S109; picture 05), so they sit in the band
    // flow_cull.js keeps for them under the box (NOTE_BAND), above the next row.
    // Before, words longer than 1.5 box widths wrapped onto a second line that ran
    // into the next row's box.
    function test_the_stop_words_stay_on_one_line_above_the_next_row() {
        var words = "stopped here: TWCS Throttle Button 3 and TWCS Throttle Button 4 aren't all held"
                    + " (nothing on false)"
        win.ed.running = true
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1,
                                             boxes: [{ id: "b1", count: "×3" }, { id: "b2", stop: words }] })
        var box = find("flowBox:b2")
        var note = find("flowBoxNote", box)
        compare(note.text, words)
        var metrics = createTemporaryQmlObject("import QtQuick; TextMetrics {}", testCase)
        metrics.font = note.font
        metrics.text = words
        verify(metrics.advanceWidth > 1.5 * box.width,
               "the words are longer than the old wrap width: " + metrics.advanceWidth)
        compare(note.lineCount, 1)
        verify(!note.truncated)
        verify(note.y + note.height <= box.height + Cull.NOTE_BAND, "the note ends at " + (note.y + note.height))
        // In a red frame as long as the words, also above the next row.
        var frame = find("flowBoxNoteFrame", box)
        verify(frame.visible)
        verify(frame.width >= note.x + note.implicitWidth)
        verify(frame.y + frame.height <= box.height + Cull.NOTE_BAND, "the frame ends at " + (frame.y + frame.height))
        // A count is plain green words, with no frame.
        verify(!find("flowBoxNoteFrame", find("flowBox:b1")).visible)
        compare(find("flowBoxNote", find("flowBox:b1")).lineCount, 1)
    }

    function test_a_stop_turns_red_with_its_words_and_a_count_shows() {
        var words = "stopped here: Button 5 isn't held (nothing on false)"
        win.ed.running = true
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1,
                                             boxes: [{ id: "b1", count: "×3" }, { id: "b2", stop: words }] })
        compare(find("flowBox:b2").light, "stop")
        compare(find("flowBoxNote", find("flowBox:b2")).text, words)
        compare(find("flowBoxNote", find("flowBox:b1")).text, "×3")
    }

    // The found control's path is outlined and carries no words (16 S105,
    // D-16-FOUND-NO-WORDS). Fails on the old code: "flowBoxFound" beside the
    // outline said "found: you pressed it".
    function test_found_outlines_the_control_with_no_words() {
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 3" })
        win.ed.found()
        tryVerify(function() { return find("flowBox:s1").found })
        var path = find("flowFoundPath:s1", find("flowItems"))
        verify(path !== null)
        verify(find("flowFoundOutline", path).visible)
        verify(find("flowBoxFound", path) === null, "no found words item")
        verify(find("flowBoxFoundBacking", path) === null, "no found words backing")
        verify(!hasText(win.contentItem, "found: you pressed it"), "no item shows the found words")
        verify(!find("flowBox:b1").found)
    }

    // True when an item at or under `from` has `text` as its text.
    function hasText(from, text) {
        if (from.text === text)
            return true
        for (var i = 0; i < from.children.length; i++) {
            if (hasText(from.children[i], text))
                return true
        }
        return false
    }

    // Joystick buttons, axes and hats only (user question 11 a): not the
    // Keyboard's bound keys, not the Logical Device (setup_json's `logical`).
    function test_a_press_is_found_once_per_press() {
        var setup = { devices: [{ id: "dev/", device: "dev", name: "Stick", plugged: true, groups: [
            { title: "Buttons (1)", rows: [{ id: "dev/button 3", device: "dev", control: "button 3",
                                              label: "Button 3", bound: true, kind: "button", index: 3 }] },
            { title: "Axes (1)", rows: [{ id: "dev/axis 1", device: "dev", control: "axis 1",
                                           label: "X Axis", bound: true, kind: "axis", index: 1 }] }] },
            { id: "kbd/", device: "kbd", name: "Keyboard", plugged: true, groups: [
            { title: "Keys (1)", rows: [{ id: "kbd/key 30", device: "kbd", control: "key 30",
                                           label: "A", bound: true, kind: "key", index: 30 }] }] }],
            logical: { id: "ld/", name: "Logical Device", groups: [
            { title: "Buttons (1)", rows: [{ id: "ld/button 1", device: "ld", control: "button 1",
                                              label: "Button 1", bound: true, kind: "button", index: 1 }] }] } }
        var list = Find.controls(setup)
        compare(list.length, 2)
        compare(Find.devices(list), ["dev"])
        var values = { button: 0, axis: 0 }
        var read = function(device, kind, index) { return values[kind] }
        // A stand-in for the program's Significance (the editor's axisSignificant).
        var sig = function(device, index, value) { return value > 0.5 }
        var t = Find.tick(list, read, {}, sig, 0)
        compare(t.hit, null)
        values.button = 1
        t = Find.tick(list, read, t.prev, sig, 50)
        compare(t.hit.control, "button 3")
        t = Find.tick(list, read, t.prev, sig, 100)
        compare(t.hit, null)
        values.button = 0
        values.axis = 0.65
        t = Find.tick(list, read, t.prev, sig, 150)
        compare(t.hit.control, "axis 1")
        values.axis = 0.4
        t = Find.tick(list, read, t.prev, sig, 200)
        compare(t.hit, null)
        values.axis = 0.2
        t = Find.tick(list, read, t.prev, sig, 250)
        values.axis = 0.5
        t = Find.tick(list, read, t.prev, sig, 300)
        compare(t.hit, null)
    }

    // A throttle resting at idle (|v| = 1) when the editor opens is not a press (the
    // significance rule counts nothing for a first reading); moving it out is.
    function test_a_resting_axis_is_not_found_when_the_editor_opens() {
        var list = [{ device: "dev", control: "axis 3", kind: "axis", index: 3 }]
        var value = -1
        var read = function() { return value }
        var sig = function(device, index, v) { return v > -0.5 }
        var t = Find.tick(list, read, undefined, sig, 0)
        compare(t.hit, null)
        t = Find.tick(list, read, t.prev, sig, 50)
        compare(t.hit, null)
        value = 0
        t = Find.tick(list, read, t.prev, sig, 100)
        compare(t.hit.control, "axis 3")
        // A control new to the list (a device plugged in, a filter changed) is only noted.
        var more = list.concat([{ device: "pad", control: "button 1", kind: "button", index: 1 }])
        var held = function(device) { return device === "pad" ? 1 : value }
        t = Find.tick(more, held, t.prev, sig, 150)
        compare(t.hit, null)
    }

    // D-16-AXIS-ONE-RULE: an axis sweeping on is found once; found again only after it was quiet
    // for a second. Fails on the old code: a moving axis was found by its own percentage rule.
    function test_a_swept_axis_is_found_once_until_it_has_been_quiet() {
        var list = [{ device: "dev", control: "axis 3", kind: "axis", index: 3 }]
        var on = false
        var sig = function() { return on }
        var track = {}
        var t = Find.tick(list, function() { return 0 }, undefined, sig, 0, track)
        on = true
        t = Find.tick(list, function() { return 0 }, t.prev, sig, 50, track)
        compare(t.hit.control, "axis 3")
        on = false
        t = Find.tick(list, function() { return 0 }, t.prev, sig, 100, track)
        on = true
        t = Find.tick(list, function() { return 0 }, t.prev, sig, 150, track)
        compare(t.hit, null, "moving again 100 ms later is the same sweep")
        on = false
        t = Find.tick(list, function() { return 0 }, t.prev, sig, 1300, track)
        on = true
        t = Find.tick(list, function() { return 0 }, t.prev, sig, 1350, track)
        compare(t.hit.control, "axis 3")
    }

    // While paused a box that keeps running carries its mark (16 S75), and a
    // box two modes reach carries Rust's "shared" (16 S69); neither as a chip.
    function test_paused_and_shared_marks() {
        var c = JSON.parse(smallChart())
        c.boxes[1].keeps_running_while_paused = true
        c.boxes[2].shared = "shared"
        win.ed.chartJson = JSON.stringify(c)
        var mark = function(name, id) { return find(name, find("flowBox:" + id)) }
        verify(!mark("flowBoxRunsPaused", "b2").visible)
        win.ed.paused = true
        verify(mark("flowBoxRunsPaused", "b2").visible)
        verify(!mark("flowBoxRunsPaused", "b1").visible)
        verify(mark("flowBoxShared", "b3").visible)
        compare(mark("flowBoxShared", "b3").text, "shared")
        verify(!mark("flowBoxShared", "b2").visible)
        win.ed.zoomPercent = 50
        verify(!mark("flowBoxRunsPaused", "b2").visible)
        verify(!mark("flowBoxShared", "b3").visible)
        win.ed.paused = false
        win.ed.zoomPercent = 100
        verify(!mark("flowBoxRunsPaused", "b2").visible)
    }

    // ---- the wheel and the chart's menu (16 S336, S337) -----------------------

    function wheel(mods, dx, dy) {
        win.canvas._wheel({ modifiers: mods, angleDelta: { x: dx, y: dy }, x: 300, y: 200 })
    }

    // Where the view's top left edge is on the world, times the zoom (the old scroll's place).
    function scrollX() { return -win.canvas.panX }
    function scrollY() { return -win.canvas.panY }

    // D-16-WHEEL-ZOOM: the plain wheel zooms at the pointer, Ctrl+wheel scrolls
    // up and down, Shift+wheel and a sideways touchpad event scroll across. On
    // the old code the plain wheel scrolled and Ctrl+wheel zoomed.
    function test_the_plain_wheel_zooms_ctrl_scrolls_shift_scrolls_across() {
        wheel(Qt.NoModifier, 0, 120)
        compare(callsOf("zoom").length, 1)
        verify(win.ed.zoomPercent > 100)
        win.ed.zoomPercent = 200
        wait(50)
        var zooms = callsOf("zoom").length
        var x0 = scrollX()
        var y0 = scrollY()
        wheel(Qt.ControlModifier, 0, -120)
        compare(callsOf("zoom").length, zooms)
        verify(scrollY() > y0, "Ctrl+wheel scrolls down: " + scrollY())
        compare(scrollX(), x0)
        var y1 = scrollY()
        wheel(Qt.ShiftModifier, 0, -120)
        compare(callsOf("zoom").length, zooms)
        verify(scrollX() > x0, "Shift+wheel scrolls across")
        compare(scrollY(), y1)
        var x1 = scrollX()
        wheel(Qt.NoModifier, -120, 0)
        compare(callsOf("zoom").length, zooms)
        verify(scrollX() > x1, "a sideways event scrolls across")
    }

    // D-16-NO-EMPTY-MENU: a menu with no rows never opens (the Insert row is
    // left out when no kind fits), and the chart menu opens right of the last
    // box and below every item (16 S337: any empty point is empty chart). On
    // the old code both opened or lacked Insert. The empty chart's menu always has Layout and
    // Reset Layout (62 a, 63 a), so the menu with no rows is a control's with no box.
    function test_a_menu_with_no_rows_never_opens_and_the_chart_menu_works_right_of_the_boxes() {
        var m = win.canvas.menu
        win.ed.kinds = "{\"quick\":[],\"groups\":[]}"
        var bare = { binding: { mode: 0, control: { device: "d", control: "c", device_name: "T.16000M", label: "Button 3" } }, mode: 0 }
        compare(m.openFor({ kind: "pending", node: bare }, win.contentItem, 200, 200), false)
        win.ed.kinds = JSON.stringify({ quick: [{ tag: "tempo", name: "Tempo" }], groups: [] })
        // Right of the last box.
        compare(win.canvas.menuAt(1180, 100, win.contentItem, 200, 200), true)
        m.close()
        // Below every item (the chart is 520 units tall): empty chart, at its point.
        compare(win.canvas.menuAt(300, 600, win.contentItem, 200, 200), true)
        m.close()
        var hit = win.canvas.hitAt(300, 600)
        compare(hit.kind, "chart")
        compare(hit.y, 600)
        // No kind fits: the chart menu has no Insert row but its layout rows (62 a, 63 a).
        win.ed.kinds = "{\"quick\":[],\"groups\":[]}"
        compare(win.canvas.menuAt(1180, 100, win.contentItem, 200, 200), true)
        m.close()
    }

    // D-16-NO-EMPTY-MENU: while the profile runs every row of these menus is
    // greyed, and the menu hides greyed rows, so it would open blank. Judged
    // by the rows the menu would show, none of them opens. On the old code the
    // row-count guard let all three through.
    function test_while_running_no_blank_menu_opens_on_chart_connection_or_pending() {
        var m = win.canvas.menu
        win.ed.kinds = JSON.stringify({ quick: [{ tag: "tempo", name: "Tempo" }], groups: [] })
        win.ed.running = true
        // The chart menu's Layout and Reset Layout work while running (a layout is layout, 16 S93),
        // so it has rows and is not blank.
        compare(win.canvas.menuAt(1180, 100, win.contentItem, 200, 200), true)
        tryVerify(function() { return m.opened })
        m.close()
        tryVerify(function() { return !m.opened })
        // A leader's look works while running (16 S93), so its menu has rows and is not blank.
        compare(m.openFor({ kind: "leader", leader: "c2" }, win.contentItem, 200, 200), true)
        tryVerify(function() { return m.opened })
        m.close()
        tryVerify(function() { return !m.opened })
        var node = { binding: { mode: 0, control: { device: "d", control: "c", device_name: "T.16000M", label: "Button 3" } }, mode: 0 }
        compare(m.openFor({ kind: "pending", node: node }, win.contentItem, 200, 200), false)
        compare(m.opened, false)
        // Stopped, the same menus have rows and open.
        win.ed.running = false
        compare(m.openFor({ kind: "leader", leader: "c2" }, win.contentItem, 200, 200), true)
        tryVerify(function() { return m.opened })
        m.close()
    }

    // The chart menu really opens (not only returns true) right of the last
    // box and below every item, with Insert enabled.
    function test_the_chart_menu_is_open_right_of_the_boxes_and_below_every_item() {
        var m = win.canvas.menu
        win.ed.running = false
        win.ed.kinds = JSON.stringify({ quick: [{ tag: "tempo", name: "Tempo" }], groups: [] })
        compare(win.canvas.menuAt(1180, 100, win.contentItem, 200, 200), true)
        tryVerify(function() { return m.opened })
        compare(m.context.kind, "chart")
        m.close()
        compare(win.canvas.menuAt(300, 600, win.contentItem, 200, 200), true)
        tryVerify(function() { return m.opened })
        compare(m.context.kind, "chart")
        m.close()
    }

    // ---- the world (16 S338, D-16-WORLD-CANVAS) --------------------------------

    function zoomed200() {
        win.ed.zoomPercent = 200
        wait(50)
        return find("flowCanvasView")
    }

    // A drag of the middle button anywhere pans the view with a closed hand and
    // selects nothing. On the old code there was no pan area and no middle drag.
    function test_a_middle_drag_pans_with_a_closed_hand_and_selects_nothing() {
        zoomed200()
        var pan = find("flowCanvasPan")
        verify(pan !== null, "the canvas has a pan area")
        win.canvas.panX = -300
        win.canvas.panY = -200
        mousePress(pan, 400, 300, Qt.MiddleButton)
        compare(pan.cursorShape, Qt.ClosedHandCursor)
        mouseMove(pan, 350, 280, 0, Qt.MiddleButton)
        mouseMove(pan, 300, 250, 0, Qt.MiddleButton)
        compare(win.canvas.panX, -400)
        compare(win.canvas.panY, -250)
        mouseRelease(pan, 300, 250, Qt.MiddleButton)
        compare(pan.cursorShape, Qt.ArrowCursor)
        compare(win.calls.length, 0)
    }

    // Space + left-drag pans, with an open hand while Space is held; without
    // Space a left-drag does not pan (it is a band). On the old code Space did
    // nothing and a left-drag on empty chart only drew a band.
    function test_space_and_a_left_drag_pans_with_an_open_hand() {
        zoomed200()
        var pan = find("flowCanvasPan")
        verify(pan !== null, "the canvas has a pan area")
        win.canvas.forceActiveFocus()
        win.canvas.panX = -300
        win.canvas.panY = -200
        compare(win.canvas.spaceHeld, false)
        compare(pan.cursorShape, Qt.ArrowCursor)
        keyPress(Qt.Key_Space)
        compare(win.canvas.spaceHeld, true)
        compare(pan.cursorShape, Qt.OpenHandCursor)
        mousePress(pan, 400, 300, Qt.LeftButton)
        compare(pan.cursorShape, Qt.ClosedHandCursor)
        mouseMove(pan, 330, 260, 0, Qt.LeftButton)
        mouseMove(pan, 300, 250, 0, Qt.LeftButton)
        compare(win.canvas.panX, -400)
        compare(win.canvas.panY, -250)
        mouseRelease(pan, 300, 250, Qt.LeftButton)
        keyRelease(Qt.Key_Space)
        compare(win.canvas.spaceHeld, false)
        compare(pan.cursorShape, Qt.ArrowCursor)
        compare(win.calls.length, 0)
        // Space let go: a left-drag on empty chart is a band again, no pan.
        var m = mouse()
        mousePress(m, 1000, 500)
        mouseMove(m, 900, 450, 0, Qt.LeftButton)
        mouseRelease(m, 900, 450)
        compare(win.canvas.panX, -400)
        compare(callsOf("select.area").length, 1)
    }

    // The view pans past the outermost item (16 S338): at 200% the chart's bottom right corner
    // (1200 x 520 units) can sit in the view's middle, the empty room right of and below it in
    // view, and every part of that room takes clicks: a band starts there. Fails on ff881a065:
    // the canvas had no pan; its scroll stopped a margin past the chart.
    function test_the_view_pans_past_the_outermost_item_and_its_room_takes_clicks() {
        var view = zoomed200()
        win.canvas.panX = view.width / 2 - 1200 * 2
        win.canvas.panY = view.height / 2 - 520 * 2
        var m = mouse()
        var x = view.width - 30
        var y = view.height - 30
        mousePress(m, x, y)
        mouseMove(m, x - 200, y - 100, 0, Qt.LeftButton)
        mouseRelease(m, x - 200, y - 100)
        var areas = callsOf("select.area")
        compare(areas.length, 1)
        compare(areas[0].args.width, 100)
        compare(areas[0].args.height, 50)
        compare(areas[0].args.x, Math.round((x - 200 - win.canvas.panX) / 2))
        verify(areas[0].args.x > 1200, "the band is right of the chart: " + areas[0].args.x)
    }

    // A right-click in the room past every item opens the chart's menu (a pin: the old canvas
    // took right-clicks over its whole view too).
    function test_a_right_click_in_the_margin_opens_the_chart_menu() {
        var view = zoomed200()
        win.ed.kinds = JSON.stringify({ quick: [{ tag: "tempo", name: "Tempo" }], groups: [] })
        win.canvas.panX = view.width / 2 - 1200 * 2
        win.canvas.panY = view.height / 2 - 520 * 2
        mouseClick(mouse(), view.width - 30, view.height - 30, Qt.RightButton)
        tryVerify(function() { return win.canvas.menu.opened })
        compare(win.canvas.menu.context.kind, "chart")
        win.canvas.menu.close()
    }

    // 16 S104 is removed: Ctrl+wheel scrolls the canvas up and down only, also
    // over a mode's items taller than the view. On the old code the lane
    // scrolled and the canvas stayed.
    function test_ctrl_wheel_scrolls_the_canvas_over_a_tall_column_of_items() {
        win.ed.chartJson = bigChart()
        var y0 = scrollY()
        wheel(Qt.ControlModifier, 0, -120)
        verify(scrollY() > y0, "the canvas scrolled: " + scrollY())
    }

    // ---- zoom at the pointer and a free pan (G2, question 65 a; 16 S338) -----------------------

    // A plain wheel event at view point (vx, vy): `dy` as a notch's angle, or as a touchpad's
    // pixels when `pixels` is set.
    function wheelAt(dy, vx, vy, pixels) {
        win.canvas._wheel({ modifiers: Qt.NoModifier, angleDelta: { x: 0, y: dy },
                            pixelDelta: { x: 0, y: pixels ? dy : 0 }, x: vx, y: vy })
    }

    // The user (question 65 a): "It needs to follow the mouse and not be grabbed and centered
    // while zooming." A notch keeps the world point under the pointer there, with the chart's
    // top left well inside the view, all the way out past Zoom to Fit to 10%. Fails on
    // ff881a065: the view could not go left of or above the chart's start (flow_zoom.js
    // around's Math.max(0) and the Flickable's own clamp), so each notch out pulled the chart to
    // the view's top left and the point left the pointer; and there was no pan to set.
    function test_the_wheel_keeps_the_point_under_the_pointer_past_the_charts_top_left() {
        win.canvas.panX = 300
        win.canvas.panY = 200
        // World (10, 10): just inside the chart's top left corner.
        var vx = 310
        var vy = 210
        for (var i = 0; i < 20; i++) {
            wheelAt(-120, vx, vy)
            var w = win.canvas._toWorld(vx, vy)
            fuzzyCompare(w.x, 10, 0.01)
            fuzzyCompare(w.y, 10, 0.01)
        }
        compare(win.ed.zoomPercent, 10)
        verify(win.canvas.panX > 300 && win.canvas.panY > 200, "the chart was not pulled to the top left: "
               + win.canvas.panX + ", " + win.canvas.panY)
    }

    // The same near the chart's bottom right corner, in and out. Fails on ff881a065: no pan.
    function test_the_wheel_keeps_the_point_under_the_pointer_near_the_bottom_right_edge() {
        // The chart's bottom right corner (1200, 520) at view point (900, 500).
        win.canvas.panX = 900 - 1200
        win.canvas.panY = 500 - 520
        var vx = 890
        var vy = 490
        var steps = [120, 120, 120, -120, -120, -120, -120, -120, -120, -120]
        for (var i = 0; i < steps.length; i++) {
            wheelAt(steps[i], vx, vy)
            var w = win.canvas._toWorld(vx, vy)
            fuzzyCompare(w.x, 1190, 0.01)
            fuzzyCompare(w.y, 510, 0.01)
        }
        verify(win.ed.zoomPercent < 100)
    }

    // The wheel zooms by the Device Mapping Editor's smooth factor, 1.0012^delta
    // (RigPointerArea.qml): a notch of 120 from 100% gives 115%, and a touchpad's small steps add
    // up instead of being lost to the whole percents. Fails on ff881a065: every event was a fixed
    // x1.25 step (125%), however small, so ten small steps went to 400%.
    function test_the_wheel_zooms_by_a_smooth_factor_and_small_steps_add_up() {
        wheelAt(120, 300, 200)
        compare(win.ed.zoomPercent, 115)
        win.ed.zoomPercent = 100
        for (var i = 0; i < 10; i++)
            wheelAt(2, 300, 200, true)
        compare(win.ed.zoomPercent, 102)
        // Keys and the menu keep their steps (x1.25).
        win.canvas.zoomStep(1)
        compare(win.ed.zoomPercent, 128)
    }

    // A pan past the chart's edge is kept where it is let go while a fifth of the view still
    // shows the chart, and comes back only as far as that fifth (the Device Mapping Editor's
    // clampPan); while the drag goes the chart follows the pointer exactly. Fails on ff881a065:
    // there was no pan; the scroll was held inside the chart and its margin, so the chart's right
    // edge could never come left of the view's right part.
    function test_a_pan_past_the_edge_is_kept_until_only_a_fifth_of_the_view_shows_the_chart() {
        var view = find("flowCanvasView")
        var pan = find("flowCanvasPan")
        var right = win.canvas.chartWidth
        var fifth = view.width / 5
        // Dragged left until the chart's right edge is at 30% of the view: kept.
        var dx = view.width * 0.3 - right
        mousePress(pan, 1100, 300, Qt.MiddleButton)
        mouseMove(pan, 1100 + dx / 2, 300, 0, Qt.MiddleButton)
        mouseMove(pan, 1100 + dx, 300, 0, Qt.MiddleButton)
        mouseRelease(pan, 1100 + dx, 300, Qt.MiddleButton)
        fuzzyCompare(win.canvas.panX, dx, 0.5)
        fuzzyCompare(right + win.canvas.panX, view.width * 0.3, 0.5)
        // Dragged on until only 5% shows: followed while it drags, back to a fifth when let go.
        var by = -view.width * 0.25
        mousePress(pan, 1000, 300, Qt.MiddleButton)
        mouseMove(pan, 1000 + by, 300, 0, Qt.MiddleButton)
        fuzzyCompare(win.canvas.panX, dx + by, 0.5)
        mouseRelease(pan, 1000 + by, 300, Qt.MiddleButton)
        fuzzyCompare(right + win.canvas.panX, fifth, 0.5)
        // Down, the chart's top at 70% of the view: kept.
        var dy = view.height * 0.7
        mousePress(pan, 600, 100, Qt.MiddleButton)
        mouseMove(pan, 600, 100 + dy, 0, Qt.MiddleButton)
        mouseRelease(pan, 600, 100 + dy, Qt.MiddleButton)
        fuzzyCompare(win.canvas.panY, dy, 0.5)
        compare(win.calls.length, 0)
    }

    // A zoom keeps a fifth of the view on the chart: zoomed in at a point far left of the chart,
    // the chart is pushed off to the right only until its left edge is a fifth from the view's
    // right edge, and its world point under the pointer goes as far as that lets it. Fails on
    // ff881a065: no pan.
    function test_a_zoom_far_from_the_chart_keeps_a_fifth_of_the_view_on_it() {
        var view = find("flowCanvasView")
        // The chart's left edge (world 0) a fifth from the view's right edge: the most allowed.
        win.canvas.panX = view.width * 0.8
        wheelAt(120, 10, 300)
        compare(win.ed.zoomPercent, 115)
        fuzzyCompare(win.canvas.panX, view.width * 0.8, 0.5)
    }

    // 16 S21 (FIX-LIST 67): a right-click on a leader's line, or within the line's reach,
    // opens that leader's menu, not the chart's Insert menu (contract Addendum A: kind "leader"). Check on trial 9's base (the
    // 8b run got only an Insert popup); it holds, so this stays as the guard.
    function test_a_right_click_on_a_connection_opens_its_menu_not_insert() {
        var m = win.canvas.menu
        win.ed.kinds = JSON.stringify({ quick: [{ tag: "tempo", name: "Tempo" }], groups: [] })
        var pts = find("flowConnection:c4").pts
        verify(pts.length >= 2)
        var i = pts.length >= 4 ? 1 : 0
        var x = (pts[i].x + pts[i + 1].x) / 2
        var y = (pts[i].y + pts[i + 1].y) / 2
        var near = pts[i].x === pts[i + 1].x ? [3, 0] : [0, 3]
        compare(win.canvas.menuAt(x, y, win.contentItem, 200, 200), true)
        tryVerify(function() { return m.opened })
        compare(m.context.kind, "leader")
        compare(m.context.leader, "c4")
        compare(m.context.segment, 0)
        m.close()
        compare(win.canvas.menuAt(x + near[0], y + near[1], win.contentItem, 200, 200), true)
        tryVerify(function() { return m.opened })
        compare(m.context.kind, "leader")
        m.close()
    }
}
