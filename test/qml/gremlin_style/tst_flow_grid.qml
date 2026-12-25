// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor's grid, snap and ruler guides on the canvas (qml/FlowCanvas.qml's GRID
// hooks, qml/FlowGuides.qml, qml/FlowGrid.qml; 16 S59, S339, S340; D-16-NO-BANDS), driven with
// the mouse over a stand-in for the window's FlowEditor (as tst_flow_canvas.qml) and an `act`
// that records each declared id the canvas runs. Every case fails on the old code: the canvas
// had no grid, no snap and no guides (a move ended where the pointer let go, a drop's top left
// was the pointer's, a drag out of a ruler did nothing). Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_world.js" as Wld

TestCase {
    id: testCase
    name: "FlowGrid"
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
                signal found()
                function checkConnection(from, point, to) { return "" }
                function checkInsert(name, onto) { return "" }
                function checkFromSetup(device, control, target) { return "" }
                function insertMenu(box, point) { return "{\"quick\":[],\"groups\":[]}" }
                function connectionMoveReason(id, earlier) { return "" }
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

    Component {
        id: setupHarness
        ApplicationWindow {
            id: _win
            width: 300
            height: 320
            visible: true
            property var calls: []
            property var canvas: QtObject {
                property var litControls: ({})
            }
            property var editor: QtObject {
                property string setupJson: ""
                property string foundJson: "{}"
                property bool running: false
                signal found()
            }
            function act(id, args) { calls.push({ id: id, args: args }); return "" }
            FlowSetupPanel {
                anchors.fill: parent
            }
        }
    }

    property var win: null

    // One mode, no bands (D-16-NO-BANDS: `modes`, one top-level `bindings` and `central`, the
    // box's nobands-json.md): a binding s1 at (24, 40) and a Tempo b1 at (627, 43), off every
    // grid line of 16; `guides` the ruler guides chart_json gives.
    function chart(guides) {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1200, h: 400 },
            guides: guides || { xs: [], ys: [] },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: false,
                         control: { device: "dev", device_name: "T.16000M", control: "button 3",
                                    label: "Button 3" },
                         place: { x: 24, y: 40 },
                         gates: { mode: { text: "Mode: Default · active", state: "active" }, pause: false },
                         gate_places: { mode: { x: 224, y: 40 } } }],
            central: [],
            boxes: [
                { id: "b1", kind: "tempo", name: "Tempo", line: "short 300 ms", mode: 0, binding: "s1",
                  place: { x: 627, y: 43 }, placed: true, keeps_running_while_paused: false,
                  points: [{ name: "short", label: "short", number_shown: true }] }
            ],
            leaders: [{ id: "c1", from: { box: "s1", point: "" }, to: { box: "b1" }, loose: false, order: 0, loop_back: false }]
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = chart()
        win.canvas.gridSize = 16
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

    function callsOf(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    // Tempo dragged by (37, 29) from (704, 68), with `mods` held while it moves.
    function moveTempo(mods) {
        var m = find("flowCanvasMouse")
        mousePress(m, 704, 68)
        for (var i = 1; i <= 4; i++)
            mouseMove(m, 704 + 37 * i / 4, 68 + 29 * i / 4, 0, Qt.LeftButton, mods || Qt.NoModifier)
        mouseRelease(m, 741, 97, Qt.LeftButton, mods || Qt.NoModifier)
        var moves = callsOf("box.move")
        compare(moves.length, 1)
        return moves[0].args
    }

    function test_a_move_with_snap_to_grid_on_ends_on_the_grid() {
        win.canvas.snapOn = true
        // Its top left (627 + 37, 43 + 29) = (664, 72) goes to the nearest point of the 16 grid.
        compare(moveTempo(), { box: "b1", x: 672, y: 80 })
    }

    function test_holding_ctrl_while_dragging_skips_snapping() {
        win.canvas.snapOn = true
        win.canvas.snapEntOn = true
        compare(moveTempo(Qt.ControlModifier), { box: "b1", x: 664, y: 72 })
    }

    function test_with_snapping_off_a_move_ends_where_it_is_let_go() {
        compare(moveTempo(), { box: "b1", x: 664, y: 72 })
    }

    function test_a_move_lands_on_a_ruler_guide_near_its_edge() {
        // A vertical guide at x 666: the box's left edge (664) is 2 from it.
        win.ed.chartJson = chart({ xs: [666], ys: [] })
        win.canvas.guidesOn = true
        compare(moveTempo().x, 666)
        // Show Guides off: the guide neither draws nor snaps.
        win.calls = []
        win.ed.chartJson = chart({ xs: [666], ys: [] })
        win.canvas.guidesOn = false
        compare(moveTempo().x, 664)
    }

    function test_a_drop_on_empty_chart_puts_its_top_left_on_the_grid() {
        win.canvas.snapOn = true
        // Middle under the pointer at (503, 333): top left (423, 305) -> (416, 304).
        verify(win.canvas.dropAt("plain/macro", 503, 333))
        compare(callsOf("flow.insert")[0].args, { item: "plain/macro", x: 416, y: 304, onto: "" })
        win.canvas.snapOn = false
        verify(win.canvas.dropAt("plain/macro", 503, 333))
        compare(callsOf("flow.insert")[1].args, { item: "plain/macro", x: 423, y: 305, onto: "" })
    }

    // 07 S142 (the lead: a drop ends a drag): a control let go on empty chart with Ctrl held is not
    // snapped; the drop reads Ctrl from the drag's source (Qt's drop event has no keys).
    function test_a_control_dropped_with_ctrl_held_lands_off_the_grid() {
        win.canvas.snapOn = true
        verify(win.canvas.controlDropAt("dev/button 5", 503, 333, true))
        compare(callsOf("control.place")[0].args, { device: "dev", control: "button 5", x: 423, y: 305 })
        verify(win.canvas.controlDropAt("dev/button 5", 503, 333, false))
        compare(callsOf("control.place")[1].args, { device: "dev", control: "button 5", x: 416, y: 304 })
        verify(win.canvas.guides.offAtDrop({ source: { snapOff: true } }))
        verify(!win.canvas.guides.offAtDrop({ source: { snapOff: false } }))
        verify(!win.canvas.guides.offAtDrop({ source: null }), "a drag not of ours (the Action Library)")
    }

    // The Setup tree's row says whether Ctrl is held while it is dragged (its `snapOff`).
    function test_a_setup_row_dragged_with_ctrl_held_says_so() {
        var w = createTemporaryObject(setupHarness, testCase)
        verify(w !== null)
        var rows = [{ id: "dev/button 1", device: "dev", control: "button 1", label: "Button 1", bound: true,
                      kind: "button", index: 1 }]
        w.editor.setupJson = JSON.stringify({ filter: "all", find: "", selected: "dev/button 1",
                                              devices: [{ id: "dev/", name: "Stick", plugged: true,
                                                          groups: [{ title: "Buttons", rows: rows }] }] })
        var item = null
        tryVerify(function() { item = findChild(w.contentItem, "flowSetupItem:dev/button 1"); return item !== null })
        var payload = findChild(item, "flowSetupDrag")
        verify(payload !== null)
        compare(payload.snapOff, false)
        mousePress(item, item.width / 2, item.height / 2)
        mouseMove(item, item.width / 2 + 30, item.height / 2 + 10, 0, Qt.LeftButton, Qt.ControlModifier)
        verify(payload.snapOff, "Ctrl held while dragging")
        mouseMove(item, item.width / 2 + 40, item.height / 2 + 20, 0, Qt.LeftButton, Qt.NoModifier)
        verify(!payload.snapOff, "let go of Ctrl")
        mouseRelease(item, item.width / 2 + 40, item.height / 2 + 20)
    }

    function test_a_guide_dragged_out_of_the_top_ruler_is_added_where_it_is_let_go() {
        var top = find("flowGuideRulerTop")
        verify(top !== null)
        mousePress(top, 300, 9)
        mouseMove(top, 300, 60, 0, Qt.LeftButton)
        mouseMove(top, 300, 18 + 200, 0, Qt.LeftButton)
        mouseRelease(top, 300, 18 + 200)
        compare(callsOf("guide.add").length, 1)
        compare(callsOf("guide.add")[0].args, { axis: "y", at: 200 })
        // Let go on the ruler itself: no guide.
        mousePress(top, 300, 9)
        mouseMove(top, 320, 12, 0, Qt.LeftButton)
        mouseRelease(top, 320, 12)
        compare(callsOf("guide.add").length, 1)
    }

    function test_a_guide_dragged_out_of_the_left_ruler_is_a_vertical_one() {
        var left = find("flowGuideRulerLeft")
        mousePress(left, 13, 100)
        mouseMove(left, 26 + 150, 100, 0, Qt.LeftButton)
        mouseRelease(left, 26 + 150, 100)
        compare(callsOf("guide.add")[0].args, { axis: "x", at: 150 })
    }

    function test_a_guide_on_empty_chart_moves_and_goes_back_onto_its_ruler() {
        win.ed.chartJson = chart({ xs: [300], ys: [] })
        win.canvas.guidesOn = true
        var drag = find("flowGuideDrag")
        verify(drag !== null)
        mousePress(drag, 301, 300)
        mouseMove(drag, 330, 300, 0, Qt.LeftButton)
        mouseRelease(drag, 341, 300)
        compare(callsOf("guide.move")[0].args, { axis: "x", index: 0, at: 341 }, "where it is let go")
        compare(callsOf("select.none").length, 0, "the press was the guide's, not the chart's")
        mousePress(drag, 300, 300)
        mouseMove(drag, 100, 300, 0, Qt.LeftButton)
        mouseRelease(drag, -8, 300)
        compare(callsOf("guide.remove")[0].args, { axis: "x", index: 0 })
    }

    function test_a_press_away_from_any_guide_goes_to_the_chart() {
        win.ed.chartJson = chart({ xs: [300], ys: [] })
        win.canvas.guidesOn = true
        var drag = find("flowGuideDrag")
        mouseClick(drag, 500, 300)
        compare(callsOf("select.none").length, 1)
        compare(win.calls.filter(function(c) { return c.id.indexOf("guide.") === 0 }).length, 0)
    }

    // ---- left of and above the origin (16 S104, S339; GRID-ORIGIN) ------------------------------

    // chart() with its bounds' top left at (-400, -300) (an item moved there), the view panned
    // to that top left: the view's (0, 0) is world (-400, -300).
    function leftChart(guides) {
        var c = JSON.parse(chart(guides))
        c.bounds = { x: -400, y: -300, w: 1600, h: 700 }
        win.ed.chartJson = JSON.stringify(c)
        win.canvas.panX = 400
        win.canvas.panY = 300
        wait(50)
        compare(win.canvas._toWorld(0, 0).x, -400)
        compare(win.canvas._toWorld(0, 0).y, -300)
    }

    // A guide dragged out of a ruler is added at the world place it is let go at. Fails on
    // 922f6a6d0: FlowGuides read the place as (view + scroll) / zoom, with no content start, so
    // it added the guide 300 lower (400 right).
    function test_a_guide_out_of_a_ruler_left_of_and_above_the_origin_is_at_its_world_place() {
        leftChart()
        var top = find("flowGuideRulerTop")
        mousePress(top, 300, 9)
        mouseMove(top, 300, 60, 0, Qt.LeftButton)
        mouseMove(top, 300, 18 + 200, 0, Qt.LeftButton)
        mouseRelease(top, 300, 18 + 200)
        compare(callsOf("guide.add")[0].args, { axis: "y", at: -100 })
        var left = find("flowGuideRulerLeft")
        mousePress(left, 13, 100)
        mouseMove(left, 26 + 150, 100, 0, Qt.LeftButton)
        mouseRelease(left, 26 + 150, 100)
        compare(callsOf("guide.add")[1].args, { axis: "x", at: -250 })
    }

    // A guide left of the origin is picked up where it is drawn and moved to the world place
    // it is let go at. Fails on 922f6a6d0: the press read world x 300, found no guide and went
    // to the chart.
    function test_a_guide_left_of_the_origin_is_picked_up_where_it_is_drawn() {
        leftChart({ xs: [-100], ys: [] })
        win.canvas.guidesOn = true
        var drag = find("flowGuideDrag")
        mousePress(drag, 300, 300)
        mouseMove(drag, 330, 300, 0, Qt.LeftButton)
        mouseRelease(drag, 341, 300)
        var moves = callsOf("guide.move")
        compare(moves.length, 1)
        compare(moves[0].args, { axis: "x", index: 0, at: -59 })
    }

    // The guide lines across the view and their marks on the rulers are drawn at the guides'
    // world places. Fails on 922f6a6d0: they were drawn 400 left and 300 up, outside the view.
    function test_guides_left_of_and_above_the_origin_are_drawn_at_their_places() {
        leftChart({ xs: [-100], ys: [-200] })
        win.canvas.guidesOn = true
        // x -100 is view x 300 (window 26 + 300); y -200 is view y 100 (window 18 + 100).
        var accent = Style.accent
        var img = null
        // The Canvas paints a moment later: wait for the vertical line, then read the rest.
        tryVerify(function() {
            img = grabImage(win.contentItem)
            return Qt.colorEqual(img.pixel(326, 18 + 400), accent)
        }, 2000, "the vertical line")
        verify(Qt.colorEqual(img.pixel(700, 118), accent), "the horizontal line: " + img.pixel(700, 118))
        verify(Qt.colorEqual(img.pixel(326, 9), accent), "its mark on the top ruler: " + img.pixel(326, 9))
        verify(Qt.colorEqual(img.pixel(13, 118), accent), "its mark on the left ruler: " + img.pixel(13, 118))
    }

    // The one world <-> view mapping the rulers and guides read (flow_world.js): a view place is
    // the world place times the zoom plus the pan. Fails on 922f6a6d0: it had no view places;
    // on ff881a065 it took the content's start and a scroll.
    function test_world_and_view_places_map_back_with_the_content_start() {
        compare(Wld.toView(-100, 1, 400), 300)
        compare(Wld.toView(-100, 2, 750), 550)
        compare(Wld.fromView(550, 2, 750), -100)
        compare(Wld.fromView(Wld.toView(37, 1.25, -20), 1.25, -20), 37)
    }

    function test_the_grid_is_drawn_only_while_show_grid_is_on() {
        var grid = find("flowGrid")
        verify(grid !== null)
        verify(!grid.visible)
        win.canvas.gridOn = true
        verify(grid.visible)
        compare(grid.step, 16)
        win.canvas.gridSize = 1
        verify(grid.step > 1 && grid.step % 1 === 0, "at most ~80 lines")
    }
}
