// SPDX-License-Identifier: GPL-3.0-only
//
// What a zoom step costs in qml/FlowCanvas.qml (to-do 272 L20 a, 16 S102, S336): on a chart
// of 131 rows (each a control box, its Mode and Claim gates, a Map to vJoy box and a leader,
// plus a child mode's inherited chip), ten zoom steps above the chip zoom and ten below it
// make or remove no item, change no Text's font size and lay out no text again whose words
// show whole: its size, content size and line count stay. Only a chip's words already cut
// short at its edge ("…", Text.truncated) are cut again for the room the step gives them
// (16 S102 keeps them 10 px on screen in a chip that shrinks); above the chip zoom none.
// Before this fix every step culled the view again (new lists: every item made again), the
// folded "Mode · Claim" chip and the inherited chip changed their font size by 1/zoom, the
// folded chip fitted its words again (Text.Fit) and a box chip's title was wrapped again
// in a width and height that followed the zoom. Driven over a
// stand-in for the window's FlowEditor whose zoom action changes only zoomPercent, as the
// Rust editor's set_zoom now does (viewChanged: the zoom and the status bar, nothing else).
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowCanvasZoom"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1300
            height: 740
            visible: true

            property alias ed: _ed
            property alias canvas: _canvas

            function act(id, args) {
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

            FlowCanvas {
                id: _canvas
                width: parent.width
                height: parent.height
                editor: _ed
                act: function(id, args) { return _win.act(id, args) }
            }
        }
    }

    property var win: null

    function binding(m, i, top) {
        return { mode: m, tag: "", start: "s" + m + "_" + i, n: 0, placed: false,
                 control: { device: "dev", device_name: "T.16000M", control: "button " + (i + 1),
                            label: "Button " + (i + 1) },
                 place: { x: 24, y: top },
                 gates: { mode: { text: "active", state: "active" },
                          claim: { text: "claimed: T.16000M", state: "active" }, pause: false },
                 gate_places: { mode: { x: 224, y: top }, claim: { x: 424, y: top } },
                 gates_fold: true }
    }

    // 130 rows of Default and one of Combat (which inherits from Default: its inherited chip).
    function chart() {
        var bindings = []
        var boxes = []
        var leaders = []
        var top = 40
        for (var i = 0; i < 131; i++) {
            var m = i < 130 ? 0 : 1
            if (i === 130)
                top += 80
            var b = binding(m, i, top)
            bindings.push(b)
            var id = "x" + i
            boxes.push({ id: id, kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · Button " + (i + 1),
                         mode: m, binding: b.start, place: { x: 624, y: top },
                         placed: false, points: [], keeps_running_while_paused: false })
            leaders.push({ id: "c" + id, from: { box: b.start, point: "" }, to: { box: id }, loose: false,
                           order: 0, loop_back: false })
            top += 80
        }
        var modes = [{ mode: "Default", parent: "" },
                     { mode: "Combat", parent: "Default",
                       inherited: { text: "Button 1, Button 2 · inherited from Default",
                                    sub: "they run Default's paths", id: "inherited/Combat",
                                    place: { x: 24, y: 40 + 80 * 130 }, tag: "" } }]
        return JSON.stringify({ layout: layout, bounds: { x: 0, y: 0, w: 800, h: top + 40 },
                                modes: modes, bindings: bindings, central: [], boxes: boxes,
                                leaders: leaders })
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

    // Every Text under `from`.
    function texts(from, out) {
        var list = out || []
        if (from.font !== undefined && from.contentWidth !== undefined && from.lineCount !== undefined)
            list.push(from)
        for (var i = 0; i < from.children.length; i++)
            texts(from.children[i], list)
        return list
    }

    // What a Text's layout gives: a step that changes any of it laid the text out again.
    function shape(t) {
        return [t.font.pixelSize, t.width, t.height, t.contentWidth, t.contentHeight, t.lineCount,
                t.implicitWidth, t.text].join("|")
    }

    // The items made now (the delegates of flowItems' Repeaters) and their texts' shapes.
    function snapshot() {
        var items = find("flowItems")
        var made = []
        for (var i = 0; i < items.children.length; i++)
            made.push(items.children[i])
        var ts = texts(items)
        return { made: made, texts: ts, shapes: ts.map(shape),
                 fonts: ts.map(function(t) { return t.font.pixelSize }),
                 cut: ts.map(function(t) { return t.truncated }) }
    }

    // Steps the zoom `n` times by `sign` (FlowCanvas.zoomStep, View › Zoom In and Zoom Out)
    // and counts, per step, the items made or removed and the texts laid out again.
    function stepAndCount(steps) {
        var churn = 0
        var relaid = []
        var fonts = []
        var cut = 0
        var before = snapshot()
        for (var s = 0; s < steps.length; s++) {
            win.canvas.zoomStep(steps[s])
            wait(0)
            var after = snapshot()
            for (var i = 0; i < after.made.length; i++) {
                if (before.made.indexOf(after.made[i]) < 0)
                    churn++
            }
            for (var j = 0; j < before.made.length; j++) {
                if (after.made.indexOf(before.made[j]) < 0)
                    churn++
            }
            for (var k = 0; k < after.texts.length; k++) {
                var was = before.texts.indexOf(after.texts[k])
                if (was < 0 || before.shapes[was] === after.shapes[k])
                    continue
                var t = after.texts[k]
                var what = win.canvas.percent + "% " + (t.objectName || "text") + " " + before.shapes[was]
                           + " -> " + after.shapes[k]
                if (before.fonts[was] !== t.font.pixelSize)
                    fonts.push(what)
                else if (before.cut[was] || t.truncated)
                    cut++
                else
                    relaid.push(what)
            }
            before = after
        }
        return { churn: churn, relaid: relaid, fonts: fonts, cut: cut }
    }

    // Above the chip zoom: 100% in five steps to 305% and back.
    function test_zoom_steps_above_the_chip_zoom_make_nothing_again() {
        compare(win.canvas.percent, 100)
        verify(snapshot().made.length > 20)
        var r = stepAndCount([1, 1, 1, 1, 1, -1, -1, -1, -1, -1])
        compare(win.canvas.percent, 100)
        compare(r.churn, 0, "items made or removed by ten zoom steps")
        compare(r.fonts.length, 0, "font sizes changed: " + r.fonts.slice(0, 6).join("; "))
        compare(r.relaid.length, 0, "texts laid out again: " + r.relaid.slice(0, 6).join("; "))
        compare(r.cut, 0, "cut words cut again")
    }

    // Below it, from 10% (every row made, the boxes chips and each path's gates one folded
    // chip) in four steps to 24% and back, then once more in and out.
    function test_zoom_steps_below_the_chip_zoom_make_nothing_again() {
        win.act("zoom", { percent: 10 })
        wait(0)
        verify(win.canvas.chips)
        verify(find("flowGate:s0_0/folded") !== null)
        verify(find("flowInheritedText") !== null)
        var r = stepAndCount([1, 1, 1, 1, -1, -1, -1, -1, 1, -1])
        compare(win.canvas.percent, 10)
        compare(r.churn, 0, "items made or removed by ten zoom steps")
        compare(r.fonts.length, 0, "font sizes changed: " + r.fonts.slice(0, 6).join("; "))
        compare(r.relaid.length, 0, "texts laid out again: " + r.relaid.slice(0, 6).join("; "))
        console.info("ZOOM-COUNT below the chip zoom: " + r.cut + " cut chip words cut again in ten steps")
    }
}
