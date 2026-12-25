// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor's unbound items in Setup (16 S62, S63, S106; the user, 2026-12-25, 64 a,
// 69 a, 70 a): the tree's Unbound group (FlowSetupPanel.qml: last, after Outputs, by mode, each
// row an item no binding reaches), its click (Show on Map) and right-click menu (FlowSetupMenu.qml:
// Show on Map, Delete, then N-LAYOUT's Layout and Reset Layout with the row's scope), and the two
// declared actions (flow_unbound_actions.js: Options › Show Unbound Items and Show on Map), over
// stand-in windows with the `setupJson` and `optionsJson` the Rust backend gives; no Rust. Any QML
// warning fails the case. Fails on the old code: none of these existed.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_actions.js" as FlowActions
import "../../../qml/flow_unbound_actions.js" as UnboundActions

TestCase {
    id: testCase
    name: "FlowSetupUnbound"
    when: windowShown
    width: 100
    height: 100

    readonly property string freeId: "unbound/free/dev/button/9/Default"

    // One stick with two buttons, its modes Default and Combat, and four unbound rows: a flow
    // (head into tail), a lone box in Combat, a loop and a free control box.
    function setup(selected, find) {
        return JSON.stringify({
            filter: "all", find: find || "", selected: selected || "",
            devices: [{ id: "dev/", device: "dev", name: "Stick", plugged: true,
                        groups: [{ title: "Buttons (2)", rows: [
                            { id: "dev/button 1", device: "dev", control: "button 1", label: "Button 1", bound: true, kind: "button", index: 1 },
                            { id: "dev/button 2", device: "dev", control: "button 2", label: "Button 2", bound: true, kind: "button", index: 2 } ] }] }],
            modes: [{ id: "mode/Default", name: "Default", label: "Mode Default" }],
            outputs: [{ id: "output/vjoy1", name: "vJoy 1" }],
            unbound: { title: "Unbound (4)", modes: [
                { mode: "Default", title: "Default (3)", rows: [
                    { id: "unbound/head", kind: "flow", name: "Short press (2 boxes)", boxes: ["head", "tail"] },
                    { id: "unbound/w1", kind: "flow", name: "Wait (2 boxes)", boxes: ["w1", "w2"] },
                    { id: freeId, kind: "control", name: "Button 9", boxes: ["free/dev/button/9/Default"] } ] },
                { mode: "Combat", title: "Combat (1)", rows: [
                    { id: "unbound/lone", kind: "box", name: "Map to vJoy", boxes: ["lone"] } ] } ] }
        })
    }

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 320
            height: 420
            visible: true
            Component.onDestruction: testCase.winGone = true
            property alias panel: _panel
            property var calls: []
            property var canvas: QtObject {
                property var litControls: ({})
                property int zoomed: 0
                function zoomToSelection() { zoomed++ }
            }
            property var editor: QtObject {
                property string setupJson: ""
                property string foundJson: "{}"
                property string optionsJson: "{\"flow-editor-show-unbound\":true}"
                property bool running: false
                property var shown: []
                property string refuse: ""
                signal found()
                function setOption(key, text) {
                    var o = JSON.parse(optionsJson)
                    o[key] = JSON.parse(text)
                    optionsJson = JSON.stringify(o)
                    return ""
                }
                function showUnboundItem(id) { shown.push(id); return refuse }
            }
            function act(id, args) {
                calls.push({ id: id, args: args })
                var list = UnboundActions.actions(_win, testCase.arg, FlowActions.answer)
                for (var i = 0; i < list.length; i++)
                    if (list[i].id === "flowEditor." + id)
                        return list[i].run(args || {})
                return ""
            }
            FlowSetupPanel {
                id: _panel
                anchors.fill: parent
            }
        }
    }

    function arg(name, type, required, about) { return { name: name, type: type, required: required, about: about } }

    property var win: null
    property bool winGone: false

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win)
        win.editor.setupJson = setup("")
        waitForRendering(win.contentItem)
    }

    function cleanup() {
        if (!win) return
        winGone = false
        win.destroy()
        tryVerify(function() { return winGone }, 2000, "the window is destroyed")
        win = null
    }

    function tree() { return findChild(win.contentItem, "flowSetupTree") }
    function row(id) { return findChild(tree(), "flowSetupItem:" + id) }

    function texts() { return win.panel.rows.map(function(r) { return r.text }) }

    // 64 a, 70 a: the Unbound group is drawn last, after Outputs, folded until a row of it is
    // picked or Find is used; open, each mode is a group of its rows.
    function test_the_unbound_group_is_last_and_lists_its_rows_by_mode() {
        var t = texts()
        compare(t[t.length - 1], "Unbound (4)", "last, after Outputs")
        compare(t[t.length - 2], "Outputs")
        win.panel.toggleFold("#Unbound", true)
        tryVerify(function() { return texts().indexOf("Combat (1)") >= 0 })
        win.panel.toggleFold("#Unbound#Default", true)
        win.panel.toggleFold("#Unbound#Combat", true)
        tryVerify(function() { return texts().indexOf("Map to vJoy") >= 0 })
        var after = texts().slice(texts().indexOf("Unbound (4)"))
        compare(after, ["Unbound (4)", "Default (3)", "Short press (2 boxes)", "Wait (2 boxes)", "Button 9",
                        "Combat (1)", "Map to vJoy"])
    }

    // 70 a: a picked Unbound row opens its group (the editor's `selected` after Show on Map).
    function test_a_picked_unbound_row_opens_its_parts() {
        win.editor.setupJson = setup("unbound/lone")
        tryVerify(function() { return row("unbound/lone") !== null })
        verify(row("unbound/lone").picked)
    }

    // 64 a: nothing unbound, no group.
    function test_no_unbound_group_when_nothing_is_unbound() {
        var j = JSON.parse(setup(""))
        delete j.unbound
        win.editor.setupJson = JSON.stringify(j)
        tryVerify(function() { return texts().indexOf("Outputs") >= 0 })
        verify(texts().filter(function(t) { return t.indexOf("Unbound") === 0 }).length === 0)
    }

    // 70 a: a click on an Unbound row runs Show on Map with the row's id, not a Setup pick.
    function test_a_click_on_an_unbound_row_runs_show_on_map() {
        win.editor.setupJson = setup("unbound/head")
        tryVerify(function() { return row("unbound/head") !== null })
        var item = row("unbound/head")
        mouseClick(item, item.width - 20, item.height / 2)
        compare(win.calls.length, 1)
        compare(win.calls[0].id, "unbound.show")
        compare(win.calls[0].args.id, "unbound/head")
        compare(win.editor.shown, ["unbound/head"])
        compare(win.canvas.zoomed, 1, "and the map zooms to it")
    }

    // The menu context each row gives (a row with no menu gives null).
    function test_the_rows_that_have_a_menu_name_their_scope() {
        var p = win.panel
        compare(p.menuContext({ kind: "unbound", id: "unbound/head", boxes: ["head", "tail"] }),
                { kind: "unbound", id: "unbound/head", boxes: ["head", "tail"] })
        compare(p.menuContext({ kind: "control", id: "dev/button 1" }),
                { kind: "control", controls: ["dev/button 1"], renamed: false, nameable: false })
        compare(p.menuContext({ kind: "device", id: "dev/", device: "dev" }), { kind: "device", device: "dev" })
        var group = p.rows.filter(function(r) { return r.kind === "group" && r.text === "Buttons (2)" })
        win.panel.toggleFold("dev/", true)
        tryVerify(function() { return p.rows.some(function(r) { return r.text === "Buttons (2)" }) })
        group = p.rows.filter(function(r) { return r.text === "Buttons (2)" })
        compare(p.menuContext(group[0]), { kind: "group", controls: ["dev/button 1", "dev/button 2"] })
        compare(p.menuContext({ kind: "heading", id: "", text: "Outputs" }), null)
        compare(p.menuContext({ kind: "row", id: "mode/Default", text: "Default" }), null)
    }

    FlowSetupMenu {
        id: menu
    }

    function textsOf(model) { return model.quick.map(function(r) { return r.kind === "separator" ? "-" : r.text }) }

    // 70 a: an Unbound row's menu is Show on Map, Delete, a divider, then Layout › and Reset
    // Layout; Delete shows the item first, then deletes it (one Undo step).
    function test_an_unbound_rows_menu_is_show_on_map_delete_then_the_layout_rows() {
        menu.win = win
        var m = menu.modelFor({ kind: "unbound", id: "unbound/head", boxes: ["head", "tail"] })
        compare(textsOf(m), ["Show on Map", "Delete", "-", "Layout", "Reset Layout"])
        m.quick[1].run()
        compare(win.calls.map(function(c) { return c.id }), ["unbound.show", "delete"])
        compare(win.calls[0].args.id, "unbound/head")
        win.calls = []
        m.quick[0].run()
        compare(win.calls[0].id, "unbound.show")
        win.calls = []
        m.quick[4].run()
        compare(win.calls[0].id, "layout.reset")
        compare(JSON.parse(win.calls[0].args.scope), { ids: ["head", "tail"] })
        win.calls = []
        var layouts = m.quick[3]
        compare(layouts.kind, "submenu")
        compare(layouts.quick.map(function(r) { return r.text }),
                ["Left to Right", "Top to Bottom", "Bands by Mode", "Bands by Device"])
        layouts.quick[2].run()
        compare(win.calls[0].id, "layout.apply")
        compare(win.calls[0].args.preset, "bands-by-mode")
        compare(JSON.parse(win.calls[0].args.scope), { ids: ["head", "tail"] })
    }

    // 70 a: Delete is greyed while the profile runs (16 S92); Show on Map and the layout rows are not.
    function test_delete_is_greyed_while_the_profile_runs() {
        menu.win = win
        win.editor.running = true
        var m = menu.modelFor({ kind: "unbound", id: "unbound/lone", boxes: ["lone"] })
        compare(m.quick[0].enabled, true)
        compare(m.quick[1].enabled, false)
        compare(m.quick[1].tip, "The profile is running.")
        compare(m.quick[4].enabled, true)
    }

    // 62 a, 65 a (scopes): a control, a group and a device have the layout rows; a control and a
    // device start with Open View and a divider (89 a-99 a).
    function test_a_control_a_group_and_a_device_have_only_the_layout_rows() {
        menu.win = win
        var control = menu.modelFor({ kind: "control", controls: ["dev/button 1"] })
        compare(textsOf(control), ["Open View", "-", "Layout", "Reset Layout"])
        control.quick[3].run()
        compare(JSON.parse(win.calls[0].args.scope), { controls: ["dev/button 1"] })
        win.calls = []
        var device = menu.modelFor({ kind: "device", device: "dev" })
        compare(textsOf(device), ["Open View", "-", "Layout", "Reset Layout"])
        device.quick[3].run()
        compare(JSON.parse(win.calls[0].args.scope), { device: "dev" })
    }

    // 69 a: Options › Show Unbound Items is on by default, flips when `on` is left out, takes
    // true or false, and is checked from the editor's optionsJson.
    function test_show_unbound_items_is_an_option_that_flips() {
        var list = UnboundActions.actions(win, arg, FlowActions.answer)
        var option = list.filter(function(a) { return a.id === "flowEditor.option.showUnbound" })[0]
        compare(option.text, "Show Unbound Items")
        compare(option.checked(), true)
        compare(option.run({}), undefined)
        compare(JSON.parse(win.editor.optionsJson)["flow-editor-show-unbound"], false)
        compare(option.checked(), false)
        option.run({ on: true })
        compare(option.checked(), true)
        option.run({ on: false })
        compare(option.checked(), false)
    }

    // R3: Show on Map answers what the editor gives: a sentence is a refusal, and a refusal
    // zooms nowhere.
    function test_show_on_map_answers_the_editors_refusal() {
        var list = UnboundActions.actions(win, arg, FlowActions.answer)
        var show = list.filter(function(a) { return a.id === "flowEditor.unbound.show" })[0]
        compare(show.text, "Show on Map")
        win.editor.refuse = "No unbound item is called x."
        var r = show.run({ id: "x" })
        verify(r !== undefined, "a refusal")
        compare(win.canvas.zoomed, 0)
        win.editor.refuse = ""
        compare(show.run({ id: "unbound/head" }), undefined)
        compare(win.canvas.zoomed, 1)
    }
}
