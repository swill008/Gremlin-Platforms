// SPDX-License-Identifier: GPL-3.0-only
//
// A lit axis connection's value on the Binding Flow Editor's chart (16 S110, picture 05), drawn
// by qml/FlowConnection.qml through the real qml/FlowCanvas.qml and qml/FlowLane.qml over a
// stand-in for the window's FlowEditor (as tst_flow_canvas.qml does). The chart is the live
// view's axis path: T.16000M · X Axis, its Mode and Claim gates, a Response Curve and Map to
// vJoy. Each case fails on the code before PF7 (live view F2): the value was plain text at the
// middle of the line, which for a control's line is between its Mode and Claim gates, so 0.42
// read as being on Mode -> Claim and nothing showed on Claim -> Response Curve.
// Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowConnectionValue"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1300
            height: 400
            visible: true

            property alias ed: _ed

            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"connections\":[]}"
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
                function laneTitle(mode, shown) { return "Mode " + mode }
                function insertMenu(box, point) { return "{\"quick\":[],\"groups\":[]}" }
                function pressFound(device, control) {}
            }

            FlowCanvas {
                anchors.fill: parent
                editor: _ed
                act: function(id, args) { return "" }
            }
        }
    }

    property var win: null

    // lights_json of one control's record (each control has its own lights,
    // D-16-LIGHTS-PER-CONTROL): its key and a new `n` each time, so it counts as a new event.
    property int _lightsN: 0
    function oneControl(record) {
        _lightsN++
        var entry = Object.assign({ key: "dev/button 3", n: _lightsN }, record)
        return JSON.stringify({ status: record.status || "", controls: [entry] })
    }

    // One lane: s1 (T.16000M · X Axis) at column 0, its Mode and Claim gates in columns 1 and 2,
    // Response Curve b1 in column 3 and Map to vJoy b2 in column 4 (flow_layout.rs: LEFT 24,
    // COLUMN 200, BOX 160 x 56). c1 runs s1 -> b1 under both gates; c2 runs b1 -> b2.
    function axisChart() {
        return JSON.stringify({
            layout: layout,
            size: { w: 1200, h: 200 },
            lanes: [
                { mode: "Default", title: "Mode Default", active: true, total: 1, top: 0, height: 200,
                  rest_top: 140,
                  bindings: [{ start: "s1", n: 0, placed: false,
                               control: { device: "dev", device_name: "T.16000M", control: "axis 1",
                                          label: "X Axis" },
                               place: { x: 24, y: 40 }, origin: { x: 0, y: 0 },
                               gates: { mode: { text: "active", state: "active" },
                                        claim: { text: "claimed: T.16000M", state: "active" }, pause: false },
                               gate_places: { mode: { x: 224, y: 40 }, claim: { x: 424, y: 40 } } }] }
            ],
            boxes: [
                { id: "b1", kind: "response-curve", name: "Response Curve", line: "", lane: 0, binding: "s1",
                  place: { x: 624, y: 40 }, origin: { x: 0, y: 0 }, placed: false,
                  keeps_running_while_paused: false,
                  points: [{ name: "out", label: "", number_shown: false }] },
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 1 · X Axis", lane: 0,
                  place: { x: 824, y: 40 }, origin: { x: 0, y: 0 }, placed: false,
                  keeps_running_while_paused: false, points: [] }
            ],
            connections: [
                { id: "c1", from: "s1", point: "", to: "b1", order: 0, loop_back: false },
                { id: "c2", from: "b1", point: "out", to: "b2", order: 0, loop_back: false }
            ]
        })
    }

    // The record lights_json sends for an axis move (lights.rs): each box's way in carries
    // the value that came into it.
    function lights(into, outOf) {
        return oneControl({
            event: "move", at_ms: 1,
            boxes: [{ id: "b1" }, { id: "b2" }],
            connections: [{ id: "c1", tip: "X Axis → Response Curve · 0.01 ms", value: into },
                          { id: "c2", tip: "Response Curve → Map to vJoy · 0.01 ms", value: outOf }],
            gates: [{ start: "s1", gate: "mode" }, { start: "s1", gate: "claim" }]
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.ed.chartJson = axisChart()
        win.requestActivate()
        tryVerify(function() { return win.active })
        wait(50)
        win.ed.running = true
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

    // An item's rectangle in the window's content units.
    function rectOf(item) {
        var p = item.mapToItem(win.contentItem, 0, 0)
        return { x: p.x, y: p.y, w: item.width, h: item.height }
    }

    // A box's in point (flow_hit.js inPoint(): the middle of its left edge) in content units.
    function inPointOf(id) {
        var r = rectOf(find("flowBox:" + id))
        return { x: r.x, y: r.y + r.h / 2 }
    }

    function valueOf(connection) {
        return find("flowConnectionValue", find("flowConnection:" + connection))
    }

    // 16 S110 (live view F2): the value into the Response Curve sits on Claim -> Response
    // Curve, just left of the curve's in point and centred on the line; the value out of it
    // the same at Map to vJoy. Fails on the old code: 0.42 was at the middle of c1, between
    // the Mode and Claim gates, above the line.
    function test_the_value_sits_at_the_in_point_of_the_box_it_goes_into() {
        win.ed.lightsJson = lights("0.42", "0.31")
        var cases = [["c1", "b1", "0.42"], ["c2", "b2", "0.31"]]
        for (var i = 0; i < cases.length; i++) {
            var chip = valueOf(cases[i][0])
            verify(chip !== null && chip.visible, cases[i][0] + " shows its value")
            compare(chip.text, cases[i][2])
            var r = rectOf(chip)
            var q = inPointOf(cases[i][1])
            verify(r.x + r.w <= q.x - 4, cases[i][0] + ": clear of the in point's dot, right edge "
                   + (r.x + r.w) + ", in point " + q.x)
            verify(r.x + r.w >= q.x - 8, cases[i][0] + ": at the in point, right edge "
                   + (r.x + r.w) + ", in point " + q.x)
            fuzzyCompare(r.y + r.h / 2, q.y, 1, cases[i][0] + ": centred on the line")
        }
    }

    // 16 S110 (live view F2): the gates are drawn over a control's line, so the value must sit
    // clear of the Claim gate, even the widest value lights.rs writes for an axis ("-1.00").
    // Fails on the old code: its left edge was at the middle of c1, left of the Claim gate.
    function test_the_value_is_clear_of_the_claim_gate_drawn_over_the_line() {
        var values = ["0.42", "-1.00"]
        var gate = rectOf(find("flowGate:s1/claim"))
        var box = inPointOf("b1")
        for (var i = 0; i < values.length; i++) {
            win.ed.lightsJson = lights(values[i], "0.31")
            var chip = valueOf("c1")
            verify(chip.visible)
            var r = rectOf(chip)
            verify(r.x >= gate.x + gate.w, values[i] + ": left edge " + r.x + " is under the Claim gate (to "
                   + (gate.x + gate.w) + ")")
            verify(r.x + r.w <= box.x, values[i] + ": right edge " + (r.x + r.w) + " is past the box")
        }
    }

    // 16 S110, picture 05: the value is a framed chip, lit green, filled so the line does not
    // run through its figures. Fails on the old code: plain text, no frame.
    function test_the_value_is_a_framed_chip() {
        win.ed.lightsJson = lights("0.42", "0.31")
        var chip = valueOf("c1")
        verify(chip.visible)
        verify(chip.border !== undefined, "the value has a frame")
        verify(chip.border.width >= 1)
        verify(Qt.colorEqual(chip.border.color, Style.okBright), "lit green frame")
        verify(Qt.colorEqual(chip.color, Style.okFillDeep), "filled")
        compare(chip.color.a, 1)
        verify(chip.height / 2 - chip.radius < 0.01, "fully rounded")
        compare(find("flowConnectionValueText", chip).text, "0.42")
        // A connection the event did not take shows no value (16 S107).
        win.ed.lightsJson = oneControl({ event: "move", at_ms: 2, boxes: [{ id: "b2" }],
                                             connections: [{ id: "c2", tip: "", value: "0.31" }] })
        verify(!valueOf("c1").visible)
        verify(valueOf("c2").visible)
    }
}
