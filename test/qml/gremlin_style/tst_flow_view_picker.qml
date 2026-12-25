// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor's views (16 S55, S62, S63; the user, 2026-12-25, 89 a-99 a; contract
// 2.4, 2.6, 2.7): the View dropdown at the top of Setup (FlowViewPicker.qml: Overview first, a
// divider, the views opened, × on each closable one), the Overview's check boxes in the tree
// (setupJson `check`), a double-click on a device or control row and the row menu's Open View
// (view.open), the four declared ids of flow_view_actions.js, the pan rule (applied only when
// `serial` changes) and FlowCanvas's panEnded. Over a stand-in editor with the contract's names
// (switchView, openView, closeView, check, keepPan, viewsJson) and JSON; no Rust. Any QML warning
// fails the case. Fails on the old code: none of these existed.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_actions.js" as FlowActions
import "../../../qml/flow_view_actions.js" as ViewActions

TestCase {
    id: testCase
    name: "FlowViewPicker"
    when: windowShown
    width: 100
    height: 100

    readonly property string uuid: "{aaaa}"

    function views(current, serial, extra) {
        var list = [{ id: "overview", kind: "overview", name: "Overview", closable: false }]
        if (extra !== false) {
            list.push({ id: uuid + "/button 2", kind: "control", name: "Button 2", closable: true })
            list.push({ id: uuid + "/", kind: "device", name: "Stick", closable: true })
        }
        return JSON.stringify({ current: current || "overview", serial: serial || 1, zoom: 100,
                                panX: 0, panY: 0, views: list })
    }

    // One stick with two buttons; `overview` puts checks on (the Overview is shown).
    function setup(overview) {
        function t(s) { return overview ? s : undefined }
        return JSON.stringify({
            filter: "all", find: "", selected: "", overview: overview, modesCheck: t("on"),
            devices: [{ id: uuid + "/", name: "Stick", plugged: true, check: t("some"),
                        groups: [{ title: "Buttons (2)", id: uuid + "#Buttons", check: t("some"), rows: [
                            { id: uuid + "/button 1", device: uuid, control: "button 1", label: "Button 1",
                              bound: true, kind: "button", index: 1, check: t("on") },
                            { id: uuid + "/button 2", device: uuid, control: "button 2", label: "Button 2",
                              bound: true, kind: "button", index: 2, check: t("off") } ] }] }],
            modes: [{ id: "mode/Default", name: "Default", label: "Mode Default", check: t("on") }],
            outputs: [{ id: "output/vjoy1", name: "vJoy 1" }]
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
                property real panX: 12.4
                property real panY: -7.6
            }
            property var editor: QtObject {
                property string setupJson: ""
                property string foundJson: "{}"
                property string viewsJson: ""
                property bool running: false
                property var made: []
                property string answer: ""
                signal found()
                function switchView(view, x, y) { made.push(["switchView", view, x, y]); return answer }
                function openView(row, x, y) { made.push(["openView", row, x, y]); return answer }
                function closeView(view) { made.push(["closeView", view]); return answer }
                function check(row, state) { made.push(["check", row, state]); return answer }
                function keepPan(x, y) { made.push(["keepPan", x, y]) }
            }
            function act(id, args) {
                calls.push({ id: id, args: args })
                var list = ViewActions.actions(_win, testCase.arg, FlowActions.answer)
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

    Component {
        id: canvasHarness
        ApplicationWindow {
            width: 900
            height: 500
            visible: true
            property alias canvas: _canvas
            property int panEnds: 0
            Connections {
                target: _canvas
                function onPanEnded() { panEnds++ }
            }
            QtObject {
                id: _ed
                property string chartJson: JSON.stringify({
                    layout: { box: { w: 240, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } },
                    bounds: { x: 0, y: 0, w: 1200, h: 460 }, modes: [{ mode: "Default", parent: "" }],
                    bindings: [], central: [], boxes: [], leaders: [] })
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
                function insertMenu(box, point) { return "{\"quick\":[],\"groups\":[]}" }
                function pressFound(device, control) {}
                function measuredRows(json) { return "" }
            }
            FlowCanvas {
                id: _canvas
                anchors.fill: parent
                editor: _ed
                act: function(id, args) { return "" }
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
        win.editor.viewsJson = views()
        win.editor.setupJson = setup(true)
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
    function checkOf(id) { return findChild(tree(), "flowSetupCheck:" + id) }
    function picker() { return findChild(win.contentItem, "flowViews") }

    function unfold() {
        win.panel.toggleFold(uuid + "/", true)
        win.panel.toggleFold(uuid + "/#Buttons (2)", true)
        tryVerify(function() { return row(uuid + "/button 1") !== null })
    }

    function inList(name) { return findChild(picker().popup.contentItem, name) }

    function openList() {
        mouseClick(findChild(win.contentItem, "flowViewBox"))
        tryVerify(function() { return picker().popup.opened })
        // The list is laid out: the last row is below the first.
        tryVerify(function() { return inList("flowViewRow:" + uuid + "/").parent.y > 0 })
    }

    // 89 a, 99 a: the dropdown is at the top of Setup and holds the Overview first, then the
    // views in the order opened; the box shows the view shown.
    function test_the_dropdown_lists_the_overview_then_the_views_in_order() {
        verify(picker() !== null, "the View dropdown")
        compare(picker().names, ["Overview", "Button 2", "Stick"])
        compare(findChild(win.contentItem, "flowViewCurrent").text, "Overview")
        win.editor.viewsJson = views(uuid + "/button 2", 2)
        compare(findChild(win.contentItem, "flowViewCurrent").text, "Button 2")
        var p = picker().mapToItem(win.contentItem, 0, 0)
        var f = findChild(win.contentItem, "flowSetupFind").mapToItem(win.contentItem, 0, 0)
        verify(p.y < f.y, "above Find a control")
    }

    // 99 a: a row switches to its view with the canvas's pan; the Overview has no ×, the others do.
    function test_a_row_switches_and_only_the_closable_views_have_a_cross() {
        openList()
        verify(inList("flowViewRow:overview") !== null)
        verify(!inList("flowViewClose:overview").visible, "the Overview can't be closed")
        verify(inList("flowViewClose:" + uuid + "/button 2").visible)
        verify(inList("flowViewClose:" + uuid + "/").visible)
        mouseClick(inList("flowViewRow:" + uuid + "/button 2"), 20, 5)
        compare(win.editor.made, [["switchView", uuid + "/button 2", 12, -8]])
        compare(win.calls[0].id, "view.switch")
    }

    // 99 a: × closes that view (closeView), and nothing else.
    function test_the_cross_closes_that_view() {
        openList()
        var x = inList("flowViewClose:" + uuid + "/button 2")
        mouseClick(x)
        compare(win.editor.made, [["closeView", uuid + "/button 2"]])
        compare(win.calls[0].id, "view.close")
    }

    // 95 a, picture V3: check boxes only while the Overview is shown, tri-state, none on outputs.
    function test_checks_show_in_the_overview_only_with_their_state() {
        unfold()
        compare(checkOf(uuid + "/").checkState, "some")
        compare(checkOf(uuid + "#Buttons").checkState, "some")
        compare(checkOf(uuid + "/button 1").checkState, "on")
        compare(checkOf(uuid + "/button 2").checkState, "off")
        compare(checkOf("mode/Default"), null, "Modes is folded: its rows are not drawn")
        win.panel.toggleFold("#Modes", true)
        tryVerify(function() { return checkOf("mode/Default") !== null })
        compare(checkOf("mode/Default").checkState, "on")
        verify(checkOf(uuid + "/button 1").visible)
        win.editor.setupJson = setup(false)
        tryVerify(function() { return !checkOf(uuid + "/button 1").visible })
        verify(!checkOf(uuid + "/").visible)
    }

    // 95 a: a click on a check box runs overview.check for its row: off to on, on to off, and
    // some to on.
    function test_a_check_click_runs_overview_check() {
        unfold()
        mouseClick(checkOf(uuid + "/button 2"))
        mouseClick(checkOf(uuid + "/button 1"))
        mouseClick(checkOf(uuid + "#Buttons"))
        compare(win.editor.made, [["check", uuid + "/button 2", "on"], ["check", uuid + "/button 1", "off"],
                                  ["check", uuid + "#Buttons", "on"]])
        compare(win.calls[0].id, "overview.check")
    }

    // 93 a: a double-click on a control row or a device row opens its view with the canvas's pan.
    function test_a_double_click_opens_the_view() {
        unfold()
        mouseDoubleClickSequence(row(uuid + "/button 2"), 100, 10)
        var opened = win.editor.made.filter(function(m) { return m[0] === "openView" })
        verify(opened.length >= 1)
        compare(opened[0], ["openView", uuid + "/button 2", 12, -8])
        win.editor.made = []
        mouseDoubleClickSequence(row(uuid + "/"), 100, 10)
        opened = win.editor.made.filter(function(m) { return m[0] === "openView" })
        verify(opened.length >= 1)
        compare(opened[0], ["openView", uuid + "/", 12, -8])
    }

    // 93 a: the row menu's first row is Open View, then a divider; it opens that row's view.
    FlowSetupMenu { id: menu }

    function test_the_row_menu_starts_with_open_view() {
        menu.win = win
        var m = menu.modelFor({ kind: "control", controls: [uuid + "/button 2"] })
        compare(m.quick[0].text, "Open View")
        compare(m.quick[1].kind, "separator")
        m.quick[0].run()
        compare(win.calls[0], { id: "view.open", args: { device: uuid, control: "button 2" } })
        compare(win.editor.made, [["openView", uuid + "/button 2", 12, -8]])
        win.editor.made = []
        menu.modelFor({ kind: "device", device: uuid }).quick[0].run()
        compare(win.editor.made, [["openView", uuid + "/", 12, -8]])
        compare(menu.modelFor({ kind: "group", controls: [uuid + "/button 1"] }).quick[0].text, "Layout")
    }

    // 13 S169 (contract 2.7): the four ids, their texts and what each calls; a device is found by
    // id or shown name, a control by text or shown name; a miss is show_control's not_found.
    function test_the_declared_ids_call_the_editor() {
        var list = ViewActions.actions(win, arg, FlowActions.answer)
        function by(id) { return list.filter(function(a) { return a.id === "flowEditor." + id })[0] }
        compare(list.map(function(a) { return a.text }),
                ["Open View", "Switch View", "Close View", "Select or Clear in the Overview"])
        compare(by("view.open").run({ device: "stick", control: "BUTTON 1" }), undefined)
        compare(by("view.open").run({ device: uuid }), undefined)
        compare(win.editor.made, [["openView", uuid + "/button 1", 12, -8], ["openView", uuid + "/", 12, -8]])
        win.editor.made = []
        compare(by("view.switch").run({ view: "overview" }), undefined)
        compare(by("view.close").run({ view: uuid + "/" }), undefined)
        by("overview.check").run({ row: "modes" })
        by("overview.check").run({ row: "unbound", on: true })
        by("overview.check").run({ row: "unbound", on: false })
        compare(win.editor.made, [["switchView", "overview", 12, -8], ["closeView", uuid + "/"],
                                  ["check", "modes", ""], ["check", "unbound", "on"], ["check", "unbound", "off"]])
        var miss = null
        try { by("view.open").run({ device: "Nothing" }) } catch (e) { miss = e }
        verify(miss !== null, "not_found")
        win.editor.answer = "The Overview can't be closed."
        verify(by("view.close").run({ view: "overview" }) !== undefined, "a refusal is the run's answer")
    }

    // 99 a (contract 2.4): the window applies panX/panY only when `serial` changes, with the zoom
    // the view is shown at (so the canvas keeps that pan when the zoom comes back).
    function test_the_pan_is_applied_only_when_the_serial_changes() {
        var d = { serial: 3, panX: -40, panY: 12, zoom: 150 }
        compare(ViewActions.panFor(d, -1), { serial: 3, x: -40, y: 12, zoom: 150 })
        compare(ViewActions.panFor(d, 3), null)
        compare(ViewActions.panFor({ serial: 4, panX: 5, panY: 6 }, 3), { serial: 4, x: 5, y: 6, zoom: 100 })
        compare(ViewActions.panFor(null, -1), null)
        compare(ViewActions.panFor({}, -1), null)
    }

    // 99 a: a pan that ends tells the window (it calls keepPan): the scroll pan and the drag.
    function test_a_pan_that_ends_is_announced() {
        var cw = createTemporaryObject(canvasHarness, testCase)
        verify(cw)
        waitForRendering(cw.contentItem)
        mouseWheel(cw.contentItem, 400, 250, 0, -120, Qt.NoButton, Qt.ShiftModifier)
        compare(cw.panEnds, 1)
        var pan = findChild(cw.contentItem, "flowCanvasPan")
        mousePress(pan, 300, 200, Qt.MiddleButton)
        mouseMove(pan, 330, 210, 0, Qt.MiddleButton)
        compare(cw.panEnds, 1, "not while it drags")
        mouseRelease(pan, 330, 210, Qt.MiddleButton)
        compare(cw.panEnds, 2)
        cw.destroy()
    }
}
