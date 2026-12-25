// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowCanvas.qml's drawing (16 S67, S70, S71, S79, S102, S105), the parts
// the Stage 1 picture compare found missing or wrong (faults 1, 3, 11, 12, N2,
// N3): the gates' titles, the loop's note, the control box's line, readable
// chips at 35%, a found path brought into view and outlined at 35%, a zoom
// from outside that keeps the view, and nothing drawn outside the view (the
// software scene graph the off-screen runs use paints a Shape wholly outside
// its clip with no clip at all). Driven over a stand-in for the window's
// FlowEditor, as tst_flow_canvas.qml. Every case fails on the code before
// these fixes. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_cull.js" as Cull
import "../../../qml/flow_world.js" as Wld

TestCase {
    id: testCase
    name: "FlowCanvasView"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })
    readonly property color topBand: "#ff00ff"
    readonly property color bottomBand: "#00ffff"

    // The canvas between two bands, as the editor's menu and status bars.
    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1300
            height: 740
            visible: true

            property alias ed: _ed
            property alias canvas: _canvas
            property var calls: []

            function act(id, args) {
                calls.push({ id: id, args: args })
                if (id === "zoom")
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
                signal found()
                function checkConnection(from, point, to) { return "" }
                function checkInsert(name, onto) { return "" }
                function insertMenu(box, point) { return "{\"quick\":[],\"groups\":[]}" }
                function pressFound(device, control) {}
            }

            Rectangle {
                objectName: "topBand"
                width: parent.width
                height: 40
                color: testCase.topBand
            }
            FlowCanvas {
                id: _canvas
                y: 40
                width: parent.width
                height: parent.height - 80
                editor: _ed
                act: function(id, args) { return _win.act(id, args) }
            }
            Rectangle {
                objectName: "bottomBand"
                y: parent.height - 40
                width: parent.width
                height: 40
                color: testCase.bottomBand
            }
        }
    }

    property var win: null

    function binding(m, i, top, control) {
        return { mode: m, tag: "", start: "s" + m + "_" + i, n: 0, placed: false,
                 control: { device: "dev", device_name: "T.16000M", control: control,
                            label: control.charAt(0).toUpperCase() + control.slice(1) },
                 place: { x: 24, y: top },
                 gates: { mode: { text: m === 0 ? "active" : "not active",
                                  state: m === 0 ? "active" : "not active" },
                          claim: { text: "claimed: T.16000M", state: "active" }, pause: false },
                 gate_places: { mode: { x: 224, y: top }, claim: { x: 424, y: top } },
                 // Both gates at home and both gate leaders whole: they fold below 60% (39 a).
                 gates_fold: true }
    }

    // Mode Default with `n0` bindings (Button 1..n0), each a control, two gates
    // and Map to vJoy; Mode Combat (inherits from Default) with an inherited
    // chip and `n1` bindings of its own (Button 40, then Button 101...), below
    // Default's (no bands, D-16-NO-BANDS). Box places from LEFT 24, COLUMN 200,
    // rows 80 apart from y 40: the view's cases need no more room under a row
    // than that.
    function chart(n0, n1, wide) {
        var bindings = []
        var boxes = []
        var connections = []
        var add = function(m, i, top, control) {
            var b = binding(m, i, top, control)
            var id = "x" + m + "_" + i
            boxes.push({ id: id, kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button " + (i + 1),
                         mode: m, binding: b.start, place: { x: 624, y: top },
                         placed: false, points: [], keeps_running_while_paused: false })
            connections.push({ id: "c" + id, from: { box: b.start, point: "" }, to: { box: id }, loose: false, order: 0, loop_back: false })
            return b
        }
        for (var i = 0; i < n0; i++)
            bindings.push(add(0, i, 40 + 80 * i, "button " + (i + 1)))
        var h0 = 40 + 80 * n0 + 16
        var w = wide ? 3160 : 784
        var top1 = h0 + 24
        for (var j = 0; j < n1; j++)
            bindings.push(add(1, j, top1 + 120 + 80 * j, j === 0 ? "button 40" : "button " + (101 + j)))
        var h1 = 120 + 80 * n1 + 16
        var modes = [{ mode: "Default", parent: "" },
                     { mode: "Combat", parent: "Default",
                       inherited: { text: "Button 1, Button 2 · inherited from Default",
                                    sub: "they run Default's paths", id: "inherited/Combat",
                                    place: { x: 24, y: top1 + 40 }, tag: "" } }]
        if (wide)
            boxes.push({ id: "far", kind: "wait", name: "Wait", line: "200 ms · Hold", mode: 0,
                         place: { x: 3000, y: 40 }, placed: false,
                         points: [{ name: "out", label: "", number_shown: false }],
                         keeps_running_while_paused: false })
        return JSON.stringify({ layout: layout, bounds: { x: 0, y: 0, w: w, h: top1 + h1 },
                                modes: modes, bindings: bindings, central: [], boxes: boxes,
                                leaders: connections })
    }

    // One binding: Tempo, its long point -> Map to Keyboard -> Wait, and the
    // Wait box's loop back to Map to Keyboard (16 S79).
    function loopChart() {
        var b = binding(0, 0, 40, "button 3")
        return JSON.stringify({
            layout: layout, bounds: { x: 0, y: 0, w: 1200, h: 400 },
            modes: [{ mode: "Default", parent: "" }], bindings: [b], central: [],
            boxes: [
                { id: "t", kind: "tempo", name: "Tempo", line: "", mode: 0, binding: "s0_0",
                  place: { x: 624, y: 40 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "short", label: "short", number_shown: false },
                           { name: "long", label: "long", number_shown: false }] },
                { id: "k", kind: "map-to-keyboard", name: "Map to Keyboard", line: "F24", mode: 0, binding: "s0_0",
                  place: { x: 824, y: 120 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] },
                { id: "w", kind: "wait", name: "Wait", line: "200 ms · Hold", mode: 0, binding: "s0_0",
                  place: { x: 1024, y: 120 }, placed: false, keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] }
            ],
            leaders: [
                { id: "c1", from: { box: "s0_0", point: "" }, to: { box: "t" }, loose: false, order: 0, loop_back: false },
                { id: "c2", from: { box: "t", point: "long" }, to: { box: "k" }, loose: false, order: 0, loop_back: false },
                { id: "c3", from: { box: "k", point: "out" }, to: { box: "w" }, loose: false, order: 0, loop_back: false },
                { id: "c4", from: { box: "w", point: "out" }, to: { box: "k" }, loose: false, order: 0, loop_back: true }
            ]
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = chart(3, 1, false)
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

    function all(prefix, from, out) {
        var start = from || win.contentItem
        var list = out || []
        if ((start.objectName || "").indexOf(prefix) === 0)
            list.push(start)
        for (var i = 0; i < start.children.length; i++)
            all(prefix, start.children[i], list)
        return list
    }

    function view() { return find("flowCanvasView") }

    // The view's top left edge at world place (x, y) times the zoom (the world's (0, 0) at the
    // view's (-x, -y)): the old scroll place, for a chart that starts at the origin.
    function scrollTo(x, y) {
        win.canvas.panX = -x
        win.canvas.panY = -y
    }

    // An item's rectangle in the view's pixels.
    function inView(item) {
        var a = item.mapToItem(view(), 0, 0)
        var b = item.mapToItem(view(), item.width, item.height)
        return { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }
    }

    function wholeInView(item) {
        var r = inView(item)
        return r.x >= -0.5 && r.y >= -0.5 && r.x + r.w <= view().width + 0.5 && r.y + r.h <= view().height + 0.5
    }

    // ---- fault 1: the gates are titled (16 S70, S71; contract 3.14) -------------

    function test_the_gates_are_titled_mode_and_claim() {
        var mode = find("flowGate:s0_0/mode")
        compare(find("flowGateTitle", mode).text, "Mode: Default")
        verify(find("flowGateTitle", mode).visible)
        compare(find("flowGateText", mode).text, "active")
        var claim = find("flowGate:s0_0/claim")
        compare(find("flowGateTitle", claim).text, "Claim")
        compare(find("flowGateText", claim).text, "claimed: T.16000M")
        // A path of Combat is titled by its own mode.
        compare(find("flowGateTitle", find("flowGate:s1_0/mode")).text, "Mode: Combat")
        compare(find("flowGateText", find("flowGate:s1_0/mode")).text, "not active")
        // Below 60% the two fold into one chip with no title (16 S102).
        win.ed.zoomPercent = 50
        var folded = find("flowGate:s0_0/folded")
        verify(!find("flowGateTitle", folded).visible)
        compare(find("flowGateText", folded).text, "Mode · Claim")
    }

    // ---- fault 12: the control box's line (16 S67; picture 03) ------------------

    function test_a_control_box_says_whose_it_is() {
        var line = function(id) { return find("flowBoxLine", find("flowBox:" + id)) }
        // L21, L22 (2026-12-25): the control's device is on its line; a top-level mode's has no
        // "your control".
        verify(line("s0_0").visible)
        var device = find("flowBox:s0_0").control.device_name
        compare(line("s0_0").text, device)
        // In a child mode (it has a parent), its own are the mode's own, after its device.
        verify(String(line("s1_0").text).endsWith(" · Combat's own"), line("s1_0").text)
        // An action box keeps its settings line; a control's "as" tag wins.
        compare(line("x0_0").text, "vJoy 1 · Button 1")
        var c = JSON.parse(win.ed.chartJson)
        c.bindings[1].control.treat_as = "axis as button"
        win.ed.chartJson = JSON.stringify(c)
        verify(String(line("s0_1").text).endsWith(" · axis as button"), line("s0_1").text)
        // A child mode's own control stays its own when it shows no inherited chip (every
        // parent binding overridden): the line keys on the mode's parent (PF2-CC).
        delete c.modes[1].inherited
        win.ed.chartJson = JSON.stringify(c)
        verify(String(line("s1_0").text).endsWith(" · Combat's own"), line("s1_0").text)
        compare(line("s0_0").text, device)
        win.ed.zoomPercent = 50
        verify(!line("s0_0").visible)
    }

    // ---- fault 3: the loop's note (16 S79; contract 3.14) ---------------------

    function test_the_wait_loop_carries_its_note() {
        win.ed.chartJson = loopChart()
        var loop = find("flowConnection:c4")
        verify(loop.loopBack)
        var note = find("flowLoopNote", loop)
        verify(note !== null)
        verify(note.visible)
        compare(note.text, "loops through the Wait box")
        verify(!find("flowLoopNote", find("flowConnection:c3")).visible)
        // Beside the loop mark, not over it.
        var mark = find("flowLoopMark", loop)
        verify(note.x >= mark.x + mark.width)
        win.ed.zoomPercent = 50
        verify(!find("flowLoopNote", find("flowConnection:c4")).visible)
        verify(find("flowLoopMark", find("flowConnection:c4")).visible)
    }

    // ---- N3: chips readable at 35% (16 S102) ----------------------------------

    function test_chip_titles_are_readable_at_35_percent() {
        win.ed.zoomPercent = 35
        verify(win.canvas.chips)
        var z = 0.35
        var title = find("flowBoxChipTitle", find("flowBox:s0_2"))
        verify(title.visible)
        verify(!find("flowBoxTitle", find("flowBox:s0_2")).visible)
        // L21: a control box's title is the control's name.
        compare(title.text, "Button 3")
        verify(!title.truncated, "the whole title shows")
        verify(title.lineCount <= 2)
        // L20: the chip's title keeps its font size and its own scale undoes the zoom.
        var line = title.contentHeight / title.lineCount * title.scale * z
        verify(line >= 8, "a line of the chip's title is " + line + " px on screen")
        var gate = find("flowGateText", find("flowGate:s0_2/folded"))
        compare(gate.text, "Mode · Claim")
        verify(!gate.truncated)
        // L20: laid out at one size, drawn by its own scale.
        verify(gate.contentHeight * gate.scale * z >= 8,
               "the gate chip's words are " + gate.contentHeight * gate.scale * z + " px")
        // At 100% the sizes are as before.
        win.ed.zoomPercent = 100
        compare(find("flowBoxTitle", find("flowBox:s0_2")).font.pixelSize, 13)
    }

    // ---- fault 11: found at 35% (16 S105; picture 07 legend 4) ----------------

    function test_a_found_path_comes_into_view_outlined_at_35_percent() {
        win.ed.chartJson = chart(60, 4, false)
        win.ed.zoomPercent = 35
        scrollTo(0, 100000)
        verify(find("flowBox:s0_2") === null, "Button 3 starts out of view")
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 3" })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:s0_2") !== null })
        wait(50)
        var path = find("flowFoundPath:s0_2")
        verify(wholeInView(path), JSON.stringify(inView(path)))
        // The outline goes round the whole path: control, gates and Map to vJoy.
        verify(path.width >= 760 && path.height >= 56)
        verify(find("flowFoundOutline", path).visible)
    }

    // 16 S105 (D-16-WORLD-CANVAS): paths of two modes farther apart than the view
    // zoom out just enough to show both, and stay there. Fails on the old code:
    // the zoom stayed 35 and the second path was below the view.
    function test_paths_farther_apart_than_the_view_zoom_out_to_show_both() {
        win.ed.chartJson = chart(60, 4, false)
        win.ed.zoomPercent = 35
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 40" })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:s0_39") !== null && find("flowFoundPath:s1_0") !== null })
        wait(50)
        verify(win.ed.zoomPercent < 35 && win.ed.zoomPercent >= 10, "zoom " + win.ed.zoomPercent)
        verify(wholeInView(find("flowFoundPath:s0_39")), JSON.stringify(inView(find("flowFoundPath:s0_39"))))
        verify(wholeInView(find("flowFoundPath:s1_0")), JSON.stringify(inView(find("flowFoundPath:s1_0"))))
    }

    // Paths that already fit change no zoom.
    function test_paths_that_fit_the_view_do_not_change_the_zoom() {
        win.ed.chartJson = chart(60, 4, false)
        win.ed.zoomPercent = 30
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 40" })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:s0_39") !== null })
        wait(50)
        compare(win.ed.zoomPercent, 30)
    }

    // 16 S106 (G7, question 68 a): a moved control the map switched to is outlined on the
    // chart it switched to. The editor sends `found` before `changed`, so the new chart
    // arrives after the found control. Fails on the old code: the canvas looked for the
    // found control's boxes at `found`, in the old chart, found none and outlined nothing.
    function test_a_control_the_map_switched_to_is_outlined_on_the_new_chart() {
        win.ed.chartJson = chart(3, 0, false)
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 40", switched: true })
        win.ed.found()
        win.ed.chartJson = chart(0, 1, false)
        tryVerify(function() { return find("flowFoundPath:s1_0") !== null })
        wait(50)
        verify(wholeInView(find("flowFoundPath:s1_0")), JSON.stringify(inView(find("flowFoundPath:s1_0"))))
    }

    // 16 S105: "in every mode that has one".
    function test_a_control_found_in_two_modes_shows_both_paths() {
        win.ed.chartJson = chart(60, 4, false)
        win.ed.zoomPercent = 30
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 40" })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:s0_39") !== null && find("flowFoundPath:s1_0") !== null })
        wait(50)
        verify(wholeInView(find("flowFoundPath:s0_39")), JSON.stringify(inView(find("flowFoundPath:s0_39"))))
        verify(wholeInView(find("flowFoundPath:s1_0")), JSON.stringify(inView(find("flowFoundPath:s1_0"))))
    }

    // A new view of everything starts at the top left (2.3, D-16-NO-BANDS), and a
    // zoom from outside (the menu, another program) at the chart's foot keeps the
    // view's middle and the chart in view (16 S101, S338).
    function test_a_new_view_and_a_zoom_from_outside_keep_the_top_left_in_view() {
        win.ed.chartJson = chart(60, 10, false)
        scrollTo(0, 900)
        win.ed.statusJson = JSON.stringify({ shown: "Showing: everything (1 device, 2 modes, 70 bindings)" })
        wait(50)
        compare(win.canvas.panX, 0)
        compare(win.canvas.panY, 0)
        verify(wholeInView(find("flowBox:s0_0")))
        // The chart's foot at the view's foot, then 35% from outside.
        win.canvas.panY = view().height - win.canvas.stackHeight
        var middle = win.canvas._toWorld(view().width / 2, view().height / 2)
        win.ed.zoomPercent = 35
        fuzzyCompare(win.canvas._toWorld(view().width / 2, view().height / 2).y, middle.y, 0.5)
        var foot = win.canvas.stackHeight * win.canvas.zoom + win.canvas.panY
        verify(foot >= view().height / 5 && foot <= view().height, "the chart's foot at " + foot)
    }

    function test_a_zoom_from_outside_keeps_the_middle_of_the_view() {
        win.ed.chartJson = chart(3, 1, true)
        scrollTo(500, 0)
        var middle = (500 + view().width / 2) / 1
        win.ed.zoomPercent = 200
        fuzzyCompare((-win.canvas.panX + view().width / 2) / 2, middle, 1)
        // The keys' own zoom keeps the view's middle too.
        win.canvas.zoomStep(-1)
        compare(win.ed.zoomPercent, 160)
        fuzzyCompare((-win.canvas.panX + view().width / 2) / 1.6, middle, 1)
    }

    // ---- N2: nothing is drawn outside the view (16 S103) ----------------------

    // Every sampled pixel of both bands keeps its colour.
    function bandsClean(img) {
        var bad = []
        for (var x = 0; x < win.width && bad.length < 5; x += 3) {
            for (var y = 0; y < 40; y += 2) {
                if (!Qt.colorEqual(img.pixel(x, y), topBand))
                    bad.push("top " + x + "," + y + " " + img.pixel(x, y))
                var yb = win.height - 40 + y
                if (!Qt.colorEqual(img.pixel(x, yb), bottomBand))
                    bad.push("bottom " + x + "," + yb + " " + img.pixel(x, yb))
            }
        }
        return bad
    }

    function test_nothing_is_drawn_outside_the_view() {
        win.ed.chartJson = chart(60, 10, false)
        scrollTo(0, 2000)
        wait(50)
        // Made but out of view: rows above and below the view.
        verify(find("flowGate:s0_20/mode") !== null)
        verify(!wholeInView(find("flowGate:s0_20/mode")))
        var bad = bandsClean(grabImage(win.contentItem))
        compare(bad, [], "drawn over the bands at 100%")
        win.ed.zoomPercent = 35
        // The view's foot at the chart's foot.
        scrollTo(0, Math.max(0, win.canvas.stackHeight * win.canvas.zoom - view().height))
        wait(50)
        bad = bandsClean(grabImage(win.contentItem))
        compare(bad, [], "drawn over the bands at 35%")
        // What is in view is still drawn.
        var shown = all("flowGateFrame").filter(function(f) { return f.visible })
        verify(shown.length > 10, shown.length + " gate frames shown")
    }

    // ---- the found path and the panels over the chart (16 S105, FIX-LIST 58) ---------------

    // A press found a control, then a side panel opened over the chart's left edge: the path
    // comes out from under it. Fails on the old code: nothing read the panel opening, and the
    // view could not go left of the world's start, so the control box stayed under the panel.
    function test_a_found_path_comes_out_from_under_a_panel_that_opens() {
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 3" })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:s0_2") !== null })
        wait(50)
        var path = find("flowFoundPath:s0_2")
        verify(inView(path).x < 300, "the path starts at " + inView(path).x)
        win.canvas.coveredLeft = 300
        tryVerify(function() { return inView(path).x >= 299.5 }, 2000, "the path starts at " + inView(path).x)
        verify(inView(path).x + inView(path).w <= view().width + 0.5)
        // The panel folding leaves the path where it is, in view.
        win.canvas.coveredLeft = 0
        wait(50)
        verify(wholeInView(path), JSON.stringify(inView(path)))
    }

    // A panel over the left edge counts for the fifth of the view the chart keeps (16 S105,
    // S338): panned far off to the left, a scroll brings the chart's right edge back only to a
    // fifth of the part not under the panel. Fails on ff881a065: there was no pan.
    function test_the_fifth_the_chart_keeps_is_of_the_part_not_under_a_left_panel() {
        win.canvas.coveredLeft = 260
        win.canvas.panX = -100000
        win.canvas._wheel({ modifiers: Qt.ShiftModifier, angleDelta: { x: 0, y: -120 }, x: 300, y: 200 })
        var right = win.canvas.chartWidth * win.canvas.zoom + win.canvas.panX
        fuzzyCompare(right, 260 + (view().width - 260) / 5, 0.5)
    }

    // ---- the canvas grows up and left too (16 S104; WORLD-ABOVE-ORIGIN) ---------------------

    // chart(3, 1) with Button 1's path (its control box, Mode and Claim gates and Map to vJoy)
    // moved 400 left and 300 up: left of and above the origin, its bounds' top left (-376, -260).
    function negativeChart() {
        var c = JSON.parse(chart(3, 1, false))
        c.bindings[0].place = { x: -376, y: -260 }
        c.bindings[0].gate_places = { mode: { x: -176, y: -260 }, claim: { x: 24, y: -260 } }
        c.boxes[0].place = { x: 224, y: -260 }
        c.bounds = { x: -376, y: -260, w: c.bounds.w + 376, h: c.bounds.h + 260 }
        return JSON.stringify(c)
    }

    // chart(n0, n1) with each control box's mode tag (two modes, D-16-NO-BANDS).
    function taggedChart(n0, n1) {
        var c = JSON.parse(chart(n0, n1, false))
        for (var i = 0; i < c.bindings.length; i++)
            c.bindings[i].tag = c.modes[c.bindings[i].mode].mode
        return JSON.stringify(c)
    }

    // The view's top left at the negative chart's top left (-376, -260), at 100%.
    function showNegativeTopLeft() {
        win.canvas.panX = 376 * win.canvas.zoom
        win.canvas.panY = 260 * win.canvas.zoom
    }

    // An item left of and above the origin is drawn at its place: the view's top left reaches
    // it, a bring-into-view reaches it, and the rulers read its world places. Fails on
    // 4107ded5a: the content started at the origin, so the view stopped at world (0, 0).
    function test_an_item_left_of_and_above_the_origin_is_in_the_scroll_content() {
        win.ed.chartJson = negativeChart()
        showNegativeTopLeft()
        wait(50)
        var box = find("flowBox:s0_0")
        verify(box !== null)
        verify(wholeInView(box), JSON.stringify(inView(box)))
        fuzzyCompare(inView(box).x, 0, 0.5)
        fuzzyCompare(inView(box).y, 0, 0.5)
        compare(find("flowRulerTop").offset, -376)
        compare(find("flowRulerLeft").offset, -260)
        // From the far end, a bring-into-view comes back to it.
        scrollTo(100000, 100000)
        wait(50)
        var far = find("flowBox:s0_0")
        verify(far === null || !wholeInView(far))
        win.canvas.bringIntoView(["s0_0"])
        wait(50)
        verify(wholeInView(find("flowBox:s0_0")), JSON.stringify(inView(find("flowBox:s0_0"))))
    }

    // A drag of that item and a control dropped left of the origin send the world points under
    // the pointer. Fails on 4107ded5a: the pointer at the view's top left was world (0, 0), so
    // the press missed the box and the drop went 376 right and 260 down.
    function test_a_drag_and_a_drop_left_of_the_origin_send_their_world_points() {
        win.ed.chartJson = negativeChart()
        win.ed.selectionJson = JSON.stringify({ boxes: ["s0_0"], leaders: [] })
        showNegativeTopLeft()
        wait(50)
        var m = find("flowCanvasMouse")
        mousePress(m, 80, 28)
        for (var i = 1; i <= 5; i++)
            mouseMove(m, 80 + 6 * i, 28 + 4 * i, 0, Qt.LeftButton)
        mouseRelease(m, 110, 48)
        var moves = win.calls.filter(function(c) { return c.id === "box.move" })
        compare(moves.length, 1)
        compare(moves[0].args, { box: "s0_0", x: -346, y: -240 })
        // A Setup control let go at view point (300, 300): its middle under the pointer.
        verify(win.canvas.controlDropAt("dev/button 8", 300, 300))
        var placed = win.calls.filter(function(c) { return c.id === "control.place" })
        compare(placed.length, 1)
        compare(placed[0].args, { device: "dev", control: "button 8", x: -156, y: 12 })
    }

    // NOBANDS-NEG-DROP (13 S174; user 2026-12-24 19:50: "A box dropped above or left of the map's
    // start goes to the next free row instead of where you dropped it. Everything else lands where
    // you drop it."): a library row let go left of and above the origin sends its negative world
    // point, not a clamp at 0 and not "no point". Fails on 0013c4124: finishDrop clamped both to 0.
    function test_a_library_drop_left_of_and_above_the_origin_sends_its_negative_point() {
        win.ed.chartJson = negativeChart()
        showNegativeTopLeft()
        wait(50)
        verify(win.canvas.dropAt("Map to vJoy", 300, 200))
        var ins = win.calls.filter(function(c) { return c.id === "flow.insert" })
        compare(ins.length, 1)
        compare(ins[0].args, { item: "Map to vJoy", x: -156, y: -88, onto: "" })
    }

    // The wheel zooms at the pointer left of the origin: the world point under it stays under
    // it. Fails on 4107ded5a: the box was not under the pointer to begin with.
    function test_the_wheel_keeps_the_point_under_the_pointer_left_of_the_origin() {
        win.ed.chartJson = negativeChart()
        showNegativeTopLeft()
        wait(50)
        var box = find("flowBox:s0_0")
        var before = box.mapToItem(view(), 80, 28)
        fuzzyCompare(before.x, 80, 0.5)
        fuzzyCompare(before.y, 28, 0.5)
        win.canvas._wheel({ modifiers: Qt.NoModifier, angleDelta: { x: 0, y: 120 }, x: 80, y: 28 })
        compare(win.ed.zoomPercent, 115)
        wait(50)
        var after = find("flowBox:s0_0").mapToItem(view(), 80, 28)
        fuzzyCompare(after.x, 80, 1)
        fuzzyCompare(after.y, 28, 1)
        fuzzyCompare(win.canvas._toWorld(80, 28).x, -296, 1e-6)
    }

    // When a move grows the chart left and up, the view keeps showing the same part of the
    // world: nothing moves it (the world's (0, 0) stays at the pan). Fails on ff881a065: there
    // was no pan (the scroll was moved by the content's new start to the same effect).
    function test_the_view_stays_on_the_world_when_the_content_grows_left() {
        win.ed.zoomPercent = 200
        scrollTo(200, 100)
        wait(50)
        var was = inView(find("flowBox:s0_2"))
        win.ed.chartJson = negativeChart()
        wait(50)
        compare(win.canvas.panX, -200)
        compare(win.canvas.panY, -100)
        var now = inView(find("flowBox:s0_2"))
        fuzzyCompare(now.x, was.x, 0.5)
        fuzzyCompare(now.y, was.y, 0.5)
    }

    // The one world <-> view mapping (flow_world.js; the rulers, guides and grid read it), and
    // the fifth the chart keeps. Fails on ff881a065: toView took the content's start and a
    // scroll, and there was no clampPan.
    function test_world_and_view_places_map_back_and_the_pan_keeps_a_fifth() {
        compare(Wld.toView(-296, 2, 752), 160)
        compare(Wld.fromView(160, 2, 752), -296)
        fuzzyCompare(Wld.fromView(Wld.toView(-12.5, 0.35, 91), 0.35, 91), -12.5, 1e-9)
        // A 1000-unit chart from 0 at 100% in a 1000-pixel view: its edges stay a fifth (200)
        // inside the view's far edges; between them the pan is left as it is.
        compare(Wld.clampPan(-900, 0, 1000, 1, 0, 1000), -800)
        compare(Wld.clampPan(900, 0, 1000, 1, 0, 1000), 800)
        compare(Wld.clampPan(123, 0, 1000, 1, 0, 1000), 123)
        compare(Wld.clampPan(-123, 0, 1000, 1, 0, 1000), -123)
        // A panel over the first 300 pixels: the fifth is of the 700 seen.
        compare(Wld.clampPan(-5000, 0, 1000, 1, 300, 700), 300 + 140 - 1000)
        compare(Wld.clampPan(5000, 0, 1000, 1, 300, 700), 300 + 700 - 140)
    }

    // ---- a control box's mode tag in view (16 S69, S105) ----------------------------------

    // A found path whose frame already sits at the view's top is brought into view again with
    // its control's mode tag (here centred, as it fits), so the tag shows. Fails on 4107ded5a: the frame was in view, the view stayed, and the tag
    // (above the frame) was cut off at the view's top edge.
    function test_a_found_path_at_the_top_keeps_its_mode_tag_in_view() {
        win.ed.chartJson = taggedChart(60, 4)
        wait(50)
        var tag = find("flowModeTag", find("flowBox:s0_2"))
        verify(tag.visible)
        // The frame's top (Button 3's row at 200, foundTop() above it) at the view's top.
        scrollTo(0, 200 - Cull.foundTop(1))
        wait(50)
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 3" })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:s0_2") !== null })
        wait(50)
        verify(wholeInView(find("flowFoundPath:s0_2")), JSON.stringify(inView(find("flowFoundPath:s0_2"))))
        tag = find("flowModeTag", find("flowBox:s0_2"))
        verify(wholeInView(tag), JSON.stringify(inView(tag)))
    }

    // A control box whose only part in the view is its mode tag is made, so the tag is drawn;
    // a box with no tag there is still culled. Fails on 4107ded5a: visible() counted the box's
    // body only.
    function test_a_box_whose_only_part_in_view_is_its_tag_is_made() {
        var c = Cull.parse(taggedChart(3, 1))
        var all = Cull.nodes(c)
        // Button 3's box is at y 200; its tag from 200 - TAG_ROOM to 200 - TAG_GAP.
        var rect = { x: 0, y: 0, w: 1200, h: 200 - Cull.TAG_ROOM + 4 }
        var made = Cull.visible(c, all, rect, c.layout, false)
        var ids = made.nodes.map(function(n) { return n.id })
        verify(ids.indexOf("s0_2") >= 0, JSON.stringify(ids))
        // Its Map to vJoy box (no tag) on the same row is not.
        verify(ids.indexOf("x0_2") < 0, JSON.stringify(ids))
        var plain = Cull.parse(chart(3, 1, false))
        var none = Cull.visible(plain, Cull.nodes(plain), rect, plain.layout, false)
        verify(none.nodes.map(function(n) { return n.id }).indexOf("s0_2") < 0)
    }
}
