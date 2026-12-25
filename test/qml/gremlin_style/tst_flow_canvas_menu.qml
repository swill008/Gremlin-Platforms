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
//
// LG17 (78 a, 79 a; 16 S386-S390): every menu starts with Undo and Redo (the step's name and its
// key), and each kind shows the rows its abilities give: a box Cut, Copy, Duplicate, Copy and
// Paste Format, Copy and Paste Settings and Select Same Kind; a control box Copy and Paste
// Format, Select Same Kind, Show in Setup and History…; a free control box Select Same Kind and
// Show in Setup; a gate and a central box Select Same Kind; empty chart Paste Here; with two or
// more selected Align ›, Distribute › and New Frame from Selection. Fails on the old code: none of
// these rows existed and the menu began with Reset Size.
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
            property string undoText: "Undo Resize Map to vJoy"
            property string redoText: "Redo"
            property bool canUndo: true
            property bool canRedo: false
            property string clipboardJson: "{}"
            function insertMenu() { return "{}" }
            function connectionMoveReason() { return "" }
            function bindingMoveReason() { return "" }
            property string ownName: ""
            function controlName() { return ownName }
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

    // Every row of a menu model, its submenus and sections too.
    function rowsOf(m) {
        var out = []
        var walk = function(list) {
            (list || []).forEach(function(r) {
                if (!r)
                    return
                out.push(r)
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
              own: ["flowEditor.box.edit", "flowEditor.box.duplicate"],
              rows: ["cut", "copy", "box.duplicate", "box.copyFormat", "box.pasteFormat", "box.copySettings",
                     "box.pasteSettings", "select.sameKind"] },
            { name: "control box", ctx: { kind: "start", node: start }, resize: "s1",
              own: ["flowEditor.box.edit", "flowEditor.binding.moveEarlier", "flowEditor.binding.moveLater"],
              rows: ["box.copyFormat", "box.pasteFormat", "select.sameKind", "setup.reveal", "control.history",
                     "control.rename"] },
            { name: "free control box", ctx: { kind: "pending", node: free }, resize: "f1", own: [],
              rows: ["select.sameKind", "setup.reveal", "control.rename"] },
            { name: "gate", ctx: { kind: "gate", gate: { id: "s1/mode", start: "s1", gate: "mode", joinable: false } },
              resize: "s1/mode", own: ["flowEditor.gate.joinCentral"], rows: ["select.sameKind"] },
            { name: "central box", ctx: { kind: "central", gate: { id: "j1", kind: "mode", rows: [] } },
              resize: "central/j1", own: ["flowEditor.central.split"], rows: ["select.sameKind"] },
            { name: "leader", ctx: { kind: "leader", leader: "c2" }, look: true,
              own: ["flowEditor.connection.moveEarlier", "flowEditor.leader.delete"], rows: [] },
            { name: "empty chart", ctx: { kind: "chart", x: 10, y: 20 }, own: [], rows: ["paste"] }
        ]
        var every = ["cut", "copy", "paste", "box.copyFormat", "box.pasteFormat", "box.copySettings",
                     "box.pasteSettings", "select.sameKind", "setup.reveal", "control.history", "control.rename",
                     "control.clearName"]
        for (var i = 0; i < kinds.length; i++) {
            var k = kinds[i]
            var can = menu.abilitiesOf(k.ctx)
            compare(can.resize, k.resize || "", k.name + ": what Reset Size acts on")
            compare(can.remove ? can.remove.id : "", k.remove || "", k.name + ": its Delete")
            var m = menu.modelFor(k.ctx)
            verify(m !== null, k.name + " has a menu")
            var ids = idsOf(m)
            compare(m.quick[0].actionId, "flowEditor.undo", k.name + ": Undo first")
            compare(m.quick[0].label || m.quick[0].text, "Undo Resize Map to vJoy", k.name + ": Undo names its step")
            compare(m.quick[1].actionId, "flowEditor.redo", k.name + ": then Redo")
            compare(m.quick[2].kind, "separator", k.name + ": then a divider")
            if (k.resize) {
                compare(m.quick[3].actionId, "flowEditor.box.resetSize", k.name + ": Reset Size next")
                compare(m.quick[4].kind, "separator", k.name + ": then a divider")
                ran = []
                m.quick[3].run()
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
            for (var r = 0; r < every.length; r++) {
                var shown = ids.indexOf("flowEditor." + every[r]) >= 0
                compare(shown, k.rows.indexOf(every[r]) >= 0, k.name + (shown ? " shows " : " has no ") + every[r])
            }
        }
        // Empty chart can't be resized or deleted; it pastes at its point.
        var chart = menu.abilitiesOf({ kind: "chart", x: 0, y: 0 })
        compare(chart.resize, "")
        compare(chart.remove, null)
        compare(chart.paste, { x: 0, y: 0 })
    }

    // With two or more boxes selected, a selected box's menu and empty chart's have Align ›,
    // Distribute › and New Frame from Selection, and Zoom to Selection; Cut on a box outside the
    // selection selects it first. Fails on the old code: none of these rows were in the menu.
    function test_a_selection_gets_the_arrange_rows() {
        var box = { id: "b1", kind: "box", mode: 0, x: 424, y: 40,
                    box: { id: "b1", name: "Tempo", kind: "tempo", points: [] } }
        fakeCanvas.editor.selectionJson = JSON.stringify({ boxes: ["b1", "b2"] })
        var ids = idsOf(menu.modelFor({ kind: "box", node: box }))
        var chart = idsOf(menu.modelFor({ kind: "chart", x: 0, y: 0 }))
        for (var i = 0; i < 4; i++) {
            var id = ["flowEditor.align", "flowEditor.distribute", "flowEditor.frame.fromSelection",
                      "flowEditor.zoomToSelection"][i]
            verify(ids.indexOf(id) >= 0, "a selected box shows " + id)
            verify(chart.indexOf(id) >= 0, "empty chart shows " + id)
        }
        var other = { id: "b9", kind: "box", mode: 0, x: 0, y: 400, box: { id: "b9", name: "Key A", kind: "map-to-keyboard", points: [] } }
        var m = menu.modelFor({ kind: "box", node: other })
        verify(idsOf(m).indexOf("flowEditor.align") < 0, "a box outside the selection has no Align")
        var cut = m.quick.filter(function(r) { return r.actionId === "flowEditor.cut" })[0]
        ran = []
        cut.run()
        compare(ran[0].id, "select.box")
        compare(ran[0].args.box, "b9")
        compare(ran[1].id, "cut")
        fakeCanvas.editor.selectionJson = "{}"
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

    // LG19 (the user 2026-12-25: "it should show the the system name unless its been renamed, then the
    // custom name."): a control box has Rename…; Clear Name only when it has a name of its own; a
    // control the owner keeps no name for (the Logical Device's) has neither. Fails on the old code:
    // the menu had neither row.
    function test_a_control_box_has_rename_and_clear_name_only_when_renamed() {
        var plain = { id: "s1", kind: "start", mode: 0, x: 24, y: 40,
                      binding: { start: "s1", mode: 0, control: control("Button 1") } }
        var idsPlain = idsOf(menu.modelFor({ kind: "start", node: plain }))
        verify(idsPlain.indexOf("flowEditor.control.rename") >= 0, "Rename… is there")
        verify(idsPlain.indexOf("flowEditor.control.clearName") < 0, "no Clear Name without a name of its own")
        var named = control("Fire")
        named.renamed = true
        named.system_label = "Button 1"
        var renamed = { id: "s2", kind: "start", mode: 0, x: 24, y: 40,
                        binding: { start: "s2", mode: 0, control: named } }
        var m = menu.modelFor({ kind: "start", node: renamed })
        verify(idsOf(m).indexOf("flowEditor.control.clearName") >= 0, "Clear Name for a renamed control")
        var clear = rowsOf(m).filter(function(r) { return r.actionId === "flowEditor.control.clearName" })[0]
        ran = []
        clear.run()
        compare(ran[0].id, "control.clearName")
        compare(ran[0].args.control, "fire")
        var logical = control("Button 3")
        logical.nameable = false
        var other = { id: "s3", kind: "start", mode: 0, x: 24, y: 40,
                      binding: { start: "s3", mode: 0, control: logical } }
        verify(idsOf(menu.modelFor({ kind: "start", node: other })).indexOf("flowEditor.control.rename") < 0,
               "a control with no owner of names has no Rename…")
    }
}
