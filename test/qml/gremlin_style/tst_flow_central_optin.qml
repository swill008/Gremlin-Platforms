// SPDX-License-Identifier: GPL-3.0-only
//
// The person's central boxes on the canvas (16 S70; the user, 2026-12-24:
// "Right-clicking a Mode or Claim gate offers Make a Central Box ...
// Right-clicking the central box offers Split into Gates"): the right-click
// contexts (flow_drag.js menuContext), the menu rows and their ids
// (FlowCanvasMenu.qml), a path's own gate's `joinable` (flow_cull.js gatesOf),
// and a central box's move, which takes the editor's own move rules
// (flow_drag.js startMove / moveTo / finishMove: the same start distance and
// rounding, drawn place less `origin`) and never selects or hands over.
// Every case fails on the code before this change: menuContext gave no
// context for a gate or a central box, gatesOf had no `joinable`, and a press
// on a central box started no move.
import QtQuick
import QtTest
import "../../../qml"
import "../../../qml/flow_cull.js" as Cull
import "../../../qml/flow_drag.js" as FlowDrag

TestCase {
    id: testCase
    name: "FlowCentralOptIn"

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    // A central box as chart_json gives it, made by flow_central.js gatesOf.
    function central(kind) {
        return { id: "j1", kind: kind, device: kind === "mode" ? null : "dev", gate: 0,
                 origin: { x: 24, y: 40 }, x: 224, y: 132, w: 160, h: 192, rows: [] }
    }

    function binding(joinable) {
        return { start: "s1", gates: { mode: { text: "active", state: "active" },
                                       claim: { text: "claimed: T.16000M", state: "active" } },
                 gate_places: { mode: { x: 224, y: 40 }, claim: { x: 424, y: 40 } },
                 joinable: joinable }
    }

    property var ran: []

    QtObject {
        id: fakeCanvas
        property var editor: QtObject {
            property bool running: false
            property string selectionJson: "{}"
            function insertMenu() { return "{}" }
        }
        function act(id, args) { testCase.ran.push({ id: id, args: args }) }
    }

    FlowCanvasMenu {
        id: menu
        canvas: fakeCanvas
    }

    function test_a_paths_own_gate_says_whether_it_can_be_joined() {
        var gates = Cull.gatesOf(binding(["mode"]), "Default", layout, false)
        compare(gates.length, 2)
        compare(gates[0].gate, "mode")
        verify(gates[0].joinable)
        compare(gates[1].gate, "claim")
        verify(!gates[1].joinable)
        verify(!Cull.gatesOf(binding(undefined), "Default", layout, false)[0].joinable)
    }

    function test_a_mode_or_claim_gate_offers_make_a_central_box() {
        var gates = Cull.gatesOf(binding(["mode"]), "Default", layout, false)
        for (var i = 0; i < 2; i++) {
            var ctx = FlowDrag.menuContext({ kind: "gate", gate: gates[i] })
            compare(ctx.kind, "gate")
            var m = menu.modelFor(ctx)
            compare(m.quick.length, 1)
            var row = m.quick[0]
            compare(row.text, "Make a Central Box")
            compare(row.actionId, "flowEditor.gate.joinCentral")
            compare(row.enabled, i === 0)
            compare(row.tip, i === 0 ? "" : "No other path in this mode passes this gate.")
            verify(row.shownOff)
            ran = []
            row.run()
            compare(ran.length, 1)
            compare(ran[0].id, "gate.joinCentral")
            compare(ran[0].args.start, "s1")
            compare(ran[0].args.gate, gates[i].gate)
        }
        var pause = { start: "s1", gate: "pause", x: 624, y: 40, w: 160 }
        compare(FlowDrag.menuContext({ kind: "gate", gate: pause }), null)
        compare(FlowDrag.menuContext({ kind: "gate", gate: { start: "s1", gate: "folded" } }), null)
    }

    function test_a_central_box_offers_split_into_gates() {
        var hits = [{ kind: "central", gate: central("mode") },
                    { kind: "centralPoint", gate: central("claim"), start: "s1", side: "left" }]
        for (var i = 0; i < hits.length; i++) {
            var ctx = FlowDrag.menuContext(hits[i])
            compare(ctx.kind, "central")
            var m = menu.modelFor(ctx)
            compare(m.quick.length, 1)
            compare(m.quick[0].text, "Split into Gates")
            compare(m.quick[0].actionId, "flowEditor.central.split")
            verify(m.quick[0].enabled)
            ran = []
            m.quick[0].run()
            compare(ran[0].id, "central.split")
            compare(ran[0].args.central, "j1")
        }
        // The Pause central box follows its Claim box: no menu of its own.
        compare(FlowDrag.menuContext({ kind: "central", gate: central("pause") }), null)
    }

    function test_the_rows_run_while_the_profile_runs() {
        fakeCanvas.editor.running = true
        var gates = Cull.gatesOf(binding(["mode"]), "Default", layout, false)
        verify(menu.modelFor(FlowDrag.menuContext({ kind: "gate", gate: gates[0] })).quick[0].enabled)
        verify(menu.modelFor({ kind: "central", gate: central("mode") }).quick[0].enabled)
        fakeCanvas.editor.running = false
    }

    function test_a_central_box_moves_like_a_box_and_sends_its_world_point() {
        var c = central("mode")
        var p = FlowDrag.press({ kind: "central", gate: c }, false, { boxIds: [] }, [], false, 300, 200, 1)
        compare(p.call, null, "a press selects nothing")
        compare(p.drag.kind, "move")
        compare(p.drag.ids, ["central:j1"])
        // Under the start distance it is a click: nothing runs, nothing is selected.
        var small = FlowDrag.moveTo(p.drag, 302, 201)
        verify(!small.started)
        compare(FlowDrag.release(small, "", false, 3, null, null), null)
        var moved = FlowDrag.moveTo(p.drag, 340.4, 219.6)
        verify(moved.started)
        compare(FlowDrag.movedPlace(moved, "central:j1", c.x, c.y), { x: c.x + 40.4, y: c.y + 19.6 })
        compare(FlowDrag.movedPlace(moved, "s1", 24, 40), { x: 24, y: 40 }, "no box moves with it")
        verify(!FlowDrag.handsOver(moved, 2, true), "a central box never hands the selection over")
        var call = FlowDrag.release(moved, "", false, 2, null, null)
        compare(call.id, "central.move")
        compare(call.args, { central: "j1", x: 224 + 40 - 24, y: 132 + 20 - 40 })
        // A Pause central box doesn't move: it follows its Claim box.
        var pause = FlowDrag.press({ kind: "central", gate: central("pause") }, false, { boxIds: [] }, [], false, 0, 0, 1)
        compare(pause.drag.kind, "")
    }
}
