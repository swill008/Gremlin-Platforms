// SPDX-License-Identifier: GPL-3.0-only
//
// The guard of 55 a (LG9; the user, 2026-12-25: "for this binding flow editor only."): the
// Binding Flow Editor's right-click menu (FlowCanvasMenu.qml, its one menu owner) builds the
// rows every item shares from what the item can do (abilitiesOf()): an item that can be resized
// has Reset Size first, then a divider; one that can be deleted has its Delete; a leader (it has
// a look) has Copy Format and Paste Format in its Leader section; each keeps its own rows. Every
// kind of right-click context flow_drag.js menuContext() gives is listed here with what it can
// do, so a new kind of item must be added here. Over a stand-in canvas; no Rust. Fails on the
// old code: a central box's menu had only Split into Gates, a gate's only Make a Central Box, a
// control's box no Reset Size, and there was no abilitiesOf().
import QtQuick
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowCanvasMenu"

    property var ran: []

    QtObject {
        id: fakeCanvas
        property var chart: ({ modes: [{ mode: "Default", parent: "" }], central: [],
                               leaders: [{ id: "c2", from: { box: "b1", point: "out" }, to: { box: "b2" }, loose: false }] })
        property var editor: QtObject {
            property bool running: false
            property string selectionJson: "{}"
            property string chartJson: ""
            property bool leaderFormatHeld: false
            function insertMenu() { return "{}" }
            function connectionMoveReason() { return "" }
            function bindingMoveReason() { return "" }
        }
        function act(id, args) { testCase.ran.push({ id: id, args: args }) }
    }

    FlowCanvasMenu {
        id: menu
        canvas: fakeCanvas
    }

    function control(label) {
        return { device: "dev", device_name: "T.16000M", control: label.toLowerCase(), label: label }
    }

    // Every action id in a menu model, its submenus and sections too.
    function idsOf(m) {
        var out = []
        var walk = function(list) {
            (list || []).forEach(function(r) {
                if (!r)
                    return
                if (r.actionId)
                    out.push(r.actionId)
                walk(r.quick)
                ;(r.sections || []).forEach(function(sec) { walk(sec.items) })
            })
        }
        walk(m.quick)
        ;(m.sections || []).forEach(function(sec) { walk(sec.items) })
        return out
    }

    function test_every_kind_shows_the_rows_of_what_it_can_do() {
        var box = { id: "b1", kind: "box", mode: 0, x: 424, y: 40,
                    box: { id: "b1", name: "Tempo", points: [{ name: "out", label: "" }] } }
        var start = { id: "s1", kind: "start", mode: 0, x: 24, y: 40,
                      binding: { start: "s1", mode: 0, control: control("Button 1") } }
        var free = { id: "f1", kind: "pending", mode: 0, x: 24, y: 400,
                     binding: { free: "f1", mode: 0, control: control("Button 9") } }
        var kinds = [
            { name: "box", ctx: { kind: "box", node: box }, resize: "b1", remove: "box.delete",
              own: ["flowEditor.box.edit", "flowEditor.box.duplicate"] },
            { name: "control box", ctx: { kind: "start", node: start }, resize: "s1",
              own: ["flowEditor.box.edit", "flowEditor.binding.moveEarlier", "flowEditor.binding.moveLater"] },
            { name: "free control box", ctx: { kind: "pending", node: free }, resize: "f1", own: [] },
            { name: "gate", ctx: { kind: "gate", gate: { id: "s1/mode", start: "s1", gate: "mode", joinable: false } },
              resize: "s1/mode", own: ["flowEditor.gate.joinCentral"] },
            { name: "central box", ctx: { kind: "central", gate: { id: "j1", kind: "mode", rows: [] } },
              resize: "central/j1", own: ["flowEditor.central.split"] },
            { name: "leader", ctx: { kind: "leader", leader: "c2" }, look: true,
              own: ["flowEditor.connection.moveEarlier", "flowEditor.leader.delete"] }
        ]
        for (var i = 0; i < kinds.length; i++) {
            var k = kinds[i]
            var can = menu.abilitiesOf(k.ctx)
            compare(can.resize, k.resize || "", k.name + ": what Reset Size acts on")
            compare(can.remove ? can.remove.id : "", k.remove || "", k.name + ": its Delete")
            var m = menu.modelFor(k.ctx)
            verify(m !== null, k.name + " has a menu")
            var ids = idsOf(m)
            if (k.resize) {
                compare(m.quick[0].actionId, "flowEditor.box.resetSize", k.name + ": Reset Size first")
                compare(m.quick[1].kind, "separator", k.name + ": then a divider")
                ran = []
                m.quick[0].run()
                compare(ran[0].args.ids, k.resize, k.name + ": Reset Size names it")
            } else {
                verify(ids.indexOf("flowEditor.box.resetSize") < 0, k.name + " is never resized")
            }
            if (k.remove)
                verify(ids.indexOf("flowEditor." + k.remove) >= 0, k.name + " shows Delete")
            if (k.look) {
                verify(ids.indexOf("flowEditor.leader.copyFormat") >= 0, k.name + " shows Copy Format")
                verify(ids.indexOf("flowEditor.leader.pasteFormat") >= 0, k.name + " shows Paste Format")
            }
            for (var j = 0; j < k.own.length; j++)
                verify(ids.indexOf(k.own[j]) >= 0, k.name + " keeps " + k.own[j])
        }
        // Empty chart can't be resized or deleted.
        compare(menu.abilitiesOf({ kind: "chart", x: 0, y: 0 }), { resize: "", remove: null })
    }

    // A free control box's menu shows Reset Size even when no kind fits after it (it can be
    // resized); a picked control with no box of its own has no menu. Fails on the old code: the
    // free control box's menu was Insert only, so it had none.
    function test_a_free_control_box_has_a_menu_for_its_size() {
        var free = { id: "f1", kind: "pending", mode: 0, x: 24, y: 400,
                     binding: { free: "f1", mode: 0, control: control("Button 9") } }
        verify(menu.modelFor({ kind: "pending", node: free }) !== null)
        var picked = { id: "p0", kind: "pending", mode: 0, x: 24, y: 400,
                       binding: { pending: true, mode: 0, control: control("Button 8") } }
        compare(menu.modelFor({ kind: "pending", node: picked }), null)
    }
}
