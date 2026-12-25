// SPDX-License-Identifier: GPL-3.0-only
//
// The layout rows of the Binding Flow Editor (62 a, 63 a, 65 a; pictures review/layout/L2 and L3):
// flow_layout_menu.js rows() is what the map's and the Setup tree's right-click menus render,
// FlowCanvasMenu.qml shows them on empty map, a box, a control box and a gate, each acting on
// what was clicked (empty map = everything, a box = its control, a selection = the selection),
// and flow_layout_actions.js declares layout.apply, layout.reset and option.defaultLayout, each
// only calling the editor's invokable. Over stand-ins; no Rust. Fails on the old code: none of
// the three modules' rows or ids existed.
import QtQuick
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_layout_menu.js" as LayoutMenu
import "../../../qml/flow_layout_actions.js" as LayoutActions

TestCase {
    id: testCase
    name: "FlowLayoutMenu"

    property var ran: []
    property var called: []

    QtObject {
        id: fakeCanvas
        property var chart: ({ modes: [{ mode: "Default", parent: "" }], central: [], leaders: [],
                               bindings: [{ start: "s1" }], boxes: [{ id: "b1" }] })
        property var editor: QtObject {
            property bool running: false
            property string selectionJson: "{}"
            property string optionsJson: "{\"flow-editor-default-layout\": \"bands-by-mode\"}"
            property string chartJson: ""
            property bool leaderFormatHeld: false
            function insertMenu() { return "{}" }
            function connectionMoveReason() { return "" }
            function bindingMoveReason() { return "" }
            function applyLayout(preset, scope) { testCase.called.push(["applyLayout", preset, scope]); return "" }
            function resetLayout(scope) { testCase.called.push(["resetLayout", scope]); return "" }
            function setOption(key, value) { testCase.called.push(["setOption", key, value]); return "" }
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

    function rowNamed(m, text) {
        var all = (m.quick || []).concat((m.sections || []).reduce(function(a, s) { return a.concat(s.items || []) }, []))
        for (var i = 0; i < all.length; i++)
            if (all[i] && all[i].text === text)
                return all[i]
        return null
    }

    function test_rows_are_layout_and_reset_layout_with_the_four_layouts() {
        var rows = LayoutMenu.rows({ canvas: fakeCanvas, editor: fakeCanvas.editor }, "")
        compare(rows.length, 2)
        compare(rows[0].text, "Layout")
        compare(rows[0].sub.map(function(r) { return r.text }),
                ["Left to Right", "Top to Bottom", "Bands by Mode", "Bands by Device"])
        compare(rows[0].sub.map(function(r) { return r.preset }),
                ["left-to-right", "top-to-bottom", "bands-by-mode", "bands-by-device"])
        compare(rows[1].text, "Reset Layout")
        verify(rows[0].enabled && rows[1].enabled)
        compare(rows[0].reason, "")
    }

    function test_an_empty_map_greys_the_rows_with_the_reason() {
        var empty = { canvas: { chart: { bindings: [], boxes: [] } }, editor: fakeCanvas.editor }
        var rows = LayoutMenu.rows(empty, "")
        verify(!rows[0].enabled && !rows[1].enabled)
        compare(rows[0].reason, "There's nothing to lay out here.")
        compare(rows[0].sub[1].reason, "There's nothing to lay out here.")
    }

    function test_empty_map_acts_on_everything() {
        var m = menu.modelFor({ kind: "chart", x: 10, y: 20 })
        var layout = rowNamed(m, "Layout")
        verify(layout !== null, "Layout is on the empty map's menu")
        var reset = rowNamed(m, "Reset Layout")
        verify(reset !== null)
        ran = []
        reset.run()
        compare(ran[0].id, "layout.reset")
        compare(JSON.parse(ran[0].args.scope), { all: true })
        ran = []
        layout.quick[1].run()
        compare(ran[0].id, "layout.apply")
        compare(ran[0].args.preset, "top-to-bottom")
        compare(JSON.parse(ran[0].args.scope), { all: true })
    }

    function test_a_box_acts_on_its_control_and_a_selection_on_the_selection() {
        var box = { id: "b1", kind: "box", mode: 0, x: 424, y: 40,
                    box: { id: "b1", name: "Tempo", points: [{ name: "out", label: "" }] } }
        var start = { id: "s1", kind: "start", mode: 0, x: 24, y: 40,
                      binding: { start: "s1", mode: 0, control: control("Button 1") } }
        fakeCanvas.editor.selectionJson = "{}"
        ran = []
        rowNamed(menu.modelFor({ kind: "box", node: box }), "Reset Layout").run()
        compare(JSON.parse(ran[0].args.scope), { box: "b1" })
        ran = []
        rowNamed(menu.modelFor({ kind: "start", node: start }), "Reset Layout").run()
        compare(JSON.parse(ran[0].args.scope), { box: "s1" })
        ran = []
        rowNamed(menu.modelFor({ kind: "gate", gate: { id: "s1/mode", start: "s1", gate: "mode", joinable: false } }),
                 "Reset Layout").run()
        compare(JSON.parse(ran[0].args.scope), { box: "s1" })
        // In a selection of two or more the click acts on the selection ("").
        fakeCanvas.editor.selectionJson = JSON.stringify({ boxes: ["b1", "b2"] })
        ran = []
        rowNamed(menu.modelFor({ kind: "box", node: box }), "Reset Layout").run()
        compare(ran[0].args.scope, "")
        // A box outside the selection acts on its own control.
        fakeCanvas.editor.selectionJson = JSON.stringify({ boxes: ["b8", "b9"] })
        ran = []
        rowNamed(menu.modelFor({ kind: "box", node: box }), "Reset Layout").run()
        compare(JSON.parse(ran[0].args.scope), { box: "b1" })
        fakeCanvas.editor.selectionJson = "{}"
    }

    function test_declared_actions_only_call_the_editor() {
        var arg = function(name, type, required, about, choices) { return { name: name, type: type, required: required, about: about } }
        var answer = function(t) { return String(t) === "" ? undefined : t }
        var list = LayoutActions.actions({ editor: fakeCanvas.editor }, arg, answer)
        compare(list.map(function(a) { return a.id }), ["flowEditor.layout.apply", "flowEditor.layout.reset", "flowEditor.option.defaultLayout"])
        compare(list.map(function(a) { return a.text }), ["Layout", "Reset Layout", "Default Layout"])
        called = []
        list[0].run({ preset: "bands-by-device", scope: { device: "d1" } })
        list[0].run({ preset: "left-to-right" })
        list[1].run({})
        list[2].run({ preset: "top-to-bottom" })
        compare(called, [["applyLayout", "bands-by-device", "{\"device\":\"d1\"}"],
                         ["applyLayout", "left-to-right", ""],
                         ["resetLayout", ""],
                         ["setOption", "flow-editor-default-layout", "\"top-to-bottom\""]])
        compare(list[2].checked(), "bands-by-mode", "checked is the Default Layout's current key")
        compare(list[0].args[0].name, "preset")
        verify(list[0].args[0].required)
        compare(list[0].args[1].name, "scope")
        verify(!list[0].args[1].required)
    }
}
