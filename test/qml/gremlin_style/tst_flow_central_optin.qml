// SPDX-License-Identifier: GPL-3.0-only
//
// The person's central boxes on the canvas (16 S70; the user, 2026-12-24:
// "Right-clicking a Mode or Claim gate offers Make a Central Box ...
// Right-clicking the central box offers Split into Gates"): the right-click
// contexts (flow_drag.js menuContext), the menu rows and their ids
// (FlowCanvasMenu.qml), a path's own gate's `joinable` (flow_cull.js gatesOf),
// and a central box selected and moved like any box (16 S72; the user,
// 2026-12-24: "approved as recommended", question 37 a): a press selects
// "central/<id>" and moves it with the selection by the editor's own move
// rules (flow_drag.js startMove / moveTo / finishMove: the same start distance
// and rounding; its drawn place is its world point, D-16-WORLD-CANVAS), the
// frame is drawn in the selection colour, and Delete of central boxes alone
// runs while the profile runs (flow_actions.js canDelete).
// Every case fails on the code before this change: menuContext gave no
// context for a gate or a central box, gatesOf had no `joinable`, a press on a
// central box selected nothing and sent central.move, FlowCentralGate had no
// `selected`, and Delete was greyed whenever the profile ran.
import QtQuick
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_cull.js" as Cull
import "../../../qml/flow_drag.js" as FlowDrag
import "../../../qml/flow_actions.js" as FlowActions

TestCase {
    id: testCase
    name: "FlowCentralOptIn"

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    // A central box as chart_json gives it, made by flow_central.js gatesOf.
    function central(kind) {
        return { id: "j1", kind: kind, device: kind === "mode" ? null : "dev", gate: 0,
                 x: 224, y: 132, w: 160, h: 192, rows: [] }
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

    function test_a_mode_or_claim_gate_offers_make_a_central_box() {
        var gates = Cull.gatesOf(binding(["mode"]), "Default", layout, false)
        for (var i = 0; i < 2; i++) {
            var ctx = FlowDrag.menuContext({ kind: "gate", gate: gates[i] })
            compare(ctx.kind, "gate")
            var m = menu.modelFor(ctx)
            // Reset Size and its divider first (55 a, LG9: a gate can be resized), then its own row,
            // then a divider and Layout and Reset Layout (62 a, 63 a).
            // Reset Size, Make a Central Box, Layout ›, Reset Layout, then Select Same Kind (78 a).
            compare(_body(m).length, 8)
            compare(_body(m)[0].text, "Reset Size")
            var row = _body(m)[2]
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
            // Reset Size, Split into Gates, then Select Same Kind (78 a).
            compare(_body(m).length, 5)
            compare(_body(m)[0].text, "Reset Size")
            compare(_body(m)[2].text, "Split into Gates")
            compare(_body(m)[2].actionId, "flowEditor.central.split")
            verify(_body(m)[2].enabled)
            ran = []
            _body(m)[2].run()
            compare(ran[0].id, "central.split")
            compare(ran[0].args.central, "j1")
        }
        // The Pause central box follows its Claim box: no menu of its own.
        compare(FlowDrag.menuContext({ kind: "central", gate: central("pause") }), null)
    }

    // Reset Size on a central box (55 a, LG9) is on when it has a size the person gave: its item
    // id is "central/<id>". Fails on the old code: the saved size was kept under the bare id and
    // looked for under "central/central/<id>", so a resized central box's Reset Size was greyed.
    function test_reset_size_of_a_resized_central_box_is_on() {
        var w = { editor: { selectionJson: "{}", chartJson: JSON.stringify({
            central: [{ id: "j1", size: { w: 240, h: 192, saved: true } }, { id: "j2", size: { saved: false } }] }) } }
        verify(FlowActions.canResetSize(w, ["central/j1"]))
        verify(!FlowActions.canResetSize(w, ["central/j2"]))
        verify(!FlowActions.canResetSize(w, ["j1"]))
    }

    function test_the_rows_run_while_the_profile_runs() {
        fakeCanvas.editor.running = true
        var gates = Cull.gatesOf(binding(["mode"]), "Default", layout, false)
        verify(menu.modelFor(FlowDrag.menuContext({ kind: "gate", gate: gates[0] })).quick[2].enabled)
        verify(menu.modelFor({ kind: "central", gate: central("mode") }).quick[2].enabled)
        fakeCanvas.editor.running = false
    }

    // A selection as flow_select.js parse() reads selection_json.
    function sel(ids) {
        var boxes = {}
        for (var i = 0; i < ids.length; i++)
            boxes[ids[i]] = true
        return { boxIds: ids, boxes: boxes, leaderIds: [], leaders: {}, spine: null }
    }

    function test_a_central_box_is_selected_and_moved_like_a_box() {
        var c = central("mode")
        var p = FlowDrag.press({ kind: "central", gate: c }, false, sel([]), [], false, 300, 200, 1)
        compare(p.call, { id: "select.box", args: { box: "central/j1", add: false } }, "a press selects it")
        compare(p.drag.kind, "move")
        compare(p.drag.ids, ["central/j1"])
        // Ctrl+press waits for the release, which adds it (a click).
        var ctrl = FlowDrag.press({ kind: "central", gate: c }, false, sel(["s1"]), [], true, 300, 200, 1)
        compare(ctrl.call, null)
        var click = FlowDrag.moveTo(ctrl.drag, 302, 201)
        verify(!click.started)
        compare(FlowDrag.release(click, true, 1, null, null),
                { id: "select.box", args: { box: "central/j1", add: true } })
        // Selected with a box, a press moves both and selects nothing new.
        var held = FlowDrag.press({ kind: "central", gate: c }, false, sel(["central/j1", "s1"]), [], false,
                                  300, 200, 1)
        compare(held.call, null)
        compare(held.drag.ids, ["central/j1", "s1"])
        var moved = FlowDrag.moveTo(held.drag, 340.4, 219.6)
        verify(moved.started)
        compare(FlowDrag.movedPlace(moved, "central/j1", c.x, c.y), { x: c.x + 40.4, y: c.y + 19.6 })
        compare(FlowDrag.movedPlace(moved, "s1", 24, 40), { x: 24 + 40.4, y: 40 + 19.6 }, "the box moves with it")
        verify(FlowDrag.handsOver(moved, 2, true), "off the chart the selection is handed over, as a box's")
        var call = FlowDrag.release(moved, false, 2, null, null)
        compare(call.id, "box.move")
        compare(call.args, { box: "central/j1", x: 224 + 40, y: 132 + 20 })
        // A Pause central box doesn't move: it follows its Claim box.
        var pause = FlowDrag.press({ kind: "central", gate: central("pause") }, false, sel([]), [], false, 0, 0, 1)
        compare(pause.drag.kind, "")
        compare(pause.call, null)
    }

    Component {
        id: gateComponent
        FlowCentralGate {}
    }

    function test_a_selected_central_box_is_drawn_in_the_selection_colour() {
        var c = central("mode")
        c.title = "Mode: Default"
        var g = createTemporaryObject(gateComponent, testCase, { gate: c })
        verify(g !== null)
        var frame = null
        for (var i = 0; i < g.children.length; i++)
            if (g.children[i].objectName === "flowCentralFrame")
                frame = g.children[i]
        verify(frame !== null)
        var path = null
        for (var d = 0; d < frame.data.length; d++)
            if (frame.data[d].strokeColor !== undefined)
                path = frame.data[d]
        verify(path !== null)
        compare(path.strokeWidth, 1)
        verify(Qt.colorEqual(path.strokeColor, Style.lineStrong))
        g.selected = true
        compare(path.strokeWidth, 2)
        verify(Qt.colorEqual(path.strokeColor, Style.accent))
    }

    function test_delete_of_central_boxes_alone_runs_while_the_profile_runs() {
        function win(running, boxes) {
            return { editor: { running: running, selectionJson: JSON.stringify({ boxes: boxes, leaders: [] }) } }
        }
        verify(FlowActions.canDelete(win(true, ["central/j1"])))
        verify(FlowActions.canDelete(win(true, ["central/j1", "central/j2"])))
        verify(!FlowActions.canDelete(win(true, ["central/j1", "k1"])), "a box is not layout")
        verify(FlowActions.canDelete(win(false, ["central/j1", "k1"])))
        verify(!FlowActions.canDelete(win(true, [])))
    }
}
