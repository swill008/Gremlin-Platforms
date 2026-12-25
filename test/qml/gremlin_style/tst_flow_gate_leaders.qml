// SPDX-License-Identifier: GPL-3.0-only
//
// Gate leaders (gates pass 2026-12-25, LG1 34-44 a; contract 2.5, 2.6, 2.8): the leader from a
// control into its Mode gate and from the Mode gate into its Claim gate is drawn and driven as
// any leader through the real FlowCanvas over a stand-in for the window's FlowEditor and an
// `act` that records each declared id the canvas runs. No Rust: what Rust answers is the
// stand-in's. Each case says why it fails on the code before the gates pass. Any QML warning
// fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_central.js" as Central

TestCase {
    id: testCase
    name: "FlowGateLeaders"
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

    function look() {
        return { weight: 15, color: "", outline: "solid", head_start: "none", head_end: "none" }
    }

    // `start` at `top` with its own Mode and Claim gates; `fold`: chart_json's `gates_fold`.
    function binding(start, label, top, fold) {
        return { mode: 0, tag: "", start: start, n: 0, placed: true,
                 control: { device: "dev", device_name: "T.16000M", control: label.toLowerCase(), label: label },
                 place: { x: 24, y: top },
                 gates: { mode: { text: "active", state: "active" },
                          claim: { text: "claimed: T.16000M", state: "active" } },
                 gate_places: { mode: { x: 224, y: top }, claim: { x: 424, y: top } },
                 gates_fold: fold }
    }

    // s1: whole gate leaders and a connection from its last gate to b1. s2: its leader into its
    // Claim gate detached at the input end (loose, a free end at 610, 350). s3: its leader into
    // its Mode gate deleted (not listed: Gone). A connection c2 from s1 to b2 bends at a trunk
    // (`elbow_x` 560).
    function chart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1000, h: 600 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [binding("s1", "Button 1", 40, true), binding("s2", "Button 2", 240, false),
                       binding("s3", "Button 3", 440, false)],
            central: [],
            boxes: [
                { id: "b1", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 1", mode: 0,
                  place: { x: 624, y: 40 }, placed: true, keeps_running_while_paused: false, points: [] },
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button 2", mode: 0,
                  place: { x: 724, y: 140 }, placed: true, keeps_running_while_paused: false, points: [] }
            ],
            leaders: [
                { id: "s1/into-mode", gate: "mode", start: "s1", from: { box: "s1", point: "out" },
                  to: { box: "s1/mode" }, loose: false, cut: null, first: "right-angle", spines: [], style: look() },
                { id: "s1/into-claim", gate: "claim", start: "s1", from: { box: "s1/mode", point: "out" },
                  to: { box: "s1/claim" }, loose: false, cut: null, first: "right-angle", spines: [], style: look() },
                { id: "c1", from: { box: "s1", point: "" }, to: { box: "b1" }, loose: false, order: 0,
                  loop_back: false, first: "right-angle", spines: [], style: look() },
                { id: "c2", from: { box: "s1", point: "" }, to: { box: "b2" }, loose: false, order: 1,
                  loop_back: false, first: "right-angle", spines: [], style: look(), elbow_x: 600 },
                { id: "s2/into-mode", gate: "mode", start: "s2", from: { box: "s2", point: "out" },
                  to: { box: "s2/mode" }, loose: false, cut: null, first: "right-angle", spines: [], style: look() },
                { id: "s2/into-claim", gate: "claim", start: "s2", from: { box: "s2/mode", point: "out" },
                  to: { x: 610, y: 350 }, loose: true, cut: "input", first: "right-angle", spines: [], style: look() },
                { id: "s3/into-claim", gate: "claim", start: "s3", from: { box: "s3/mode", point: "out" },
                  to: { box: "s3/claim" }, loose: false, cut: null, first: "right-angle", spines: [], style: look() }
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

    // ---- drawing (2.8) -------------------------------------------------------------------

    // A gate leader is drawn like any leader: into Mode from the control's own out point (its
    // box's right edge, not its last gate), into Claim from the Mode gate's out point to the
    // Claim gate's in point; the control's own connections leave its last gate. Fails on the old
    // code: a leader end on "s1/mode" named no drawn box, so lineOf() drew nothing.
    function test_gate_leaders_join_the_control_to_its_gates() {
        compare(lineOf("s1/into-mode").pts, [{ x: 184, y: 68 }, { x: 224, y: 68 }])
        compare(lineOf("s1/into-claim").pts, [{ x: 384, y: 68 }, { x: 424, y: 68 }])
        compare(lineOf("c1").pts[0], { x: 584, y: 68 })
        verify(find("flowLeader:s1/into-claim") !== null)
        compare(find("flowGateLeg", find("flowGate:s1/mode")), null)
    }

    // A cut gate leader is loose: dashed, dimmer, an open ring at its free end (G3). Fails on the
    // old code: it was not drawn.
    function test_a_cut_gate_leader_is_loose_with_a_ring() {
        var l = find("flowLeader:s2/into-claim")
        verify(l !== null)
        verify(l.loose)
        compare(find("flowConnection:s2/into-claim").outline, "dashed")
        verify(find("flowLeaderRing:input", l).visible)
        compare(lineOf("s2/into-claim").b, { x: 610, y: 350 })
    }

    // A leader with `elbow_x` bends there (a central box's trunk, G1). Fails on the old code: it
    // bent half way, at 654.
    function test_a_leader_with_an_elbow_bends_at_the_trunk() {
        var pts = lineOf("c2").pts
        compare(pts.length, 4)
        compare(pts[1].x, 600)
        compare(pts[2].x, 600)
    }

    // ---- presses and drags (36 a, 37 a; 2.6) ---------------------------------------------

    // A press on a control's out point while its Mode leader is whole takes that leader's output
    // end; let go on empty chart: leader.moveEnd (Rust detaches it there). Fails on the old code:
    // the press drew a new connection (leader.draw from s1).
    function test_the_controls_out_point_takes_its_mode_leader() {
        dragPath(184, 68, 300, 150, true)
        compare(callsOf("leader.draw").length, 0)
        compare(callsOf("leader.moveEnd").length, 1)
        compare(callsOf("leader.moveEnd")[0].args, { id: "s1/into-mode", end: "output", x: 300, y: 150 })
    }

    // The Mode leader's output end goes back only on its own control: over another control's
    // out point it is refused with 2.6's words, over its own it fits; reconnect names point
    // "out". Fails on the old code: no gate leader was taken (the press drew a connection).
    function test_a_gate_leader_end_goes_back_only_on_its_own_spot() {
        dragPath(184, 68, 184, 268, false)
        compare(win.canvas.drag.kind, "end")
        compare(win.canvas.drag.refused, "A control's leader goes into its own Mode gate.")
        mouseMove(mouse(), 184, 72, 0, Qt.LeftButton)
        compare(win.canvas.drag.to, "s1")
        compare(win.canvas.drag.refused, "")
        mouseRelease(mouse(), 184, 72)
        compare(callsOf("leader.reconnect")[0].args, { id: "s1/into-mode", end: "output", box: "s1", point: "out",
                                                     x: 184, y: 72 })
    }

    // A deleted Mode leader (Gone) is drawn again from the control's out point, only into its
    // own Mode gate: over a box it is refused (no skipping gates, 37 a). Fails on the old code:
    // a gate took no line (no in point) and the box took it without a word.
    function test_a_controls_new_leader_goes_only_into_its_mode_gate() {
        dragPath(184, 468, 624, 68, false)
        compare(win.canvas.drag.to, "b1")
        compare(win.canvas.drag.refused, "A path goes through its Mode and Claim gates.")
        mouseMove(mouse(), 226, 468, 0, Qt.LeftButton)
        compare(win.canvas.drag.to, "s3/mode")
        compare(win.canvas.drag.refused, "")
        mouseRelease(mouse(), 226, 468)
        compare(callsOf("leader.draw")[0].args, { from_box: "s3", from_point: "out", to_box: "s3/mode",
                                                to_x: 226, to_y: 468 })
    }

    // A connection is drawn from the path's last gate: from_box the Claim gate, checked as the
    // control's own (check_connection unchanged, 2.6). Fails on the old code: the Claim gate
    // had no out point to press.
    function test_a_connection_from_the_last_gate_is_the_controls() {
        dragPath(584, 68, 726, 168, true)
        compare(callsOf("leader.draw").length, 1)
        compare(callsOf("leader.draw")[0].args, { from_box: "s1/claim", from_point: "out", to_box: "b2",
                                                to_x: 726, to_y: 168 })
        compare(win.ed.checks[win.ed.checks.length - 1], ["s1", "", "b2"])
    }

    // ---- the fold rule (39 a) ------------------------------------------------------------

    // Below 60% the gates fold into "Mode · Claim" only where chart_json's `gates_fold` says so;
    // a path cut at a gate keeps each gate its own chip, titled. Fails on the old code: every
    // path's gates folded.
    function test_gates_fold_only_when_both_are_whole() {
        win.ed.zoomPercent = 40
        tryVerify(function() { return win.canvas.chips })
        verify(find("flowGate:s1/folded") !== null)
        compare(find("flowGate:s2/folded"), null)
        var mode = find("flowGate:s2/mode")
        verify(mode !== null)
        compare(find("flowGateText", mode).text, "Mode: Default")
        compare(find("flowGateText", find("flowGate:s2/claim")).text, "Claim")
    }

    // ---- central boxes (G1, 2.5) ---------------------------------------------------------

    // The piece into a central box turns on its left trunk, and a piece into a gate the path is
    // cut at is marked cut (drawn dashed). Fails on the old code: it turned half way, never cut.
    function test_a_central_piece_turns_on_the_trunk_and_shows_a_cut() {
        var b = { start: "s1", through: [{ kind: "mode", gate: 0, left: { x: 400, y: 120 }, right: { x: 560, y: 120 } }] }
        var start = { id: "s1", kind: "start", x: 24, y: 40, binding: b }
        var central = [{ id: "c", kind: "mode", trunk: { left: 240, right: null },
                         rows: [{ start: "s1", cut: "mode" }] }]
        var ps = Central.rowPieces(b, start, layout, central)
        compare(ps[0].pts, [{ x: 184, y: 68 }, { x: 240, y: 68 }, { x: 240, y: 120 }, { x: 400, y: 120 }])
        verify(ps[0].cut)
        central[0].rows[0].cut = null
        verify(!Central.rowPieces(b, start, layout, central)[0].cut)
    }
}
