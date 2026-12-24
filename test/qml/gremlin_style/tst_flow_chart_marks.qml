// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor chart's marks (16 S68, S70, S71, S81), through the real
// qml/FlowCanvas.qml, FlowLane.qml, FlowGate.qml and FlowConnection.qml over a stand-in for the
// window's FlowEditor (as tst_flow_canvas.qml does). Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowChartMarks"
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

    // One lane: s1 (T.16000M · Button 3), its Mode and Claim gates, a Tempo b1 in the row with
    // two named points (short -> b2 and b3, so the point shows the order numbers 1 and 2) and b2,
    // b3 moved off the row (the first box of a binding that has a place of its own, as an
    // unknown kind in the profile file has).
    function chart() {
        return JSON.stringify({
            layout: layout,
            size: { w: 1200, h: 300 },
            lanes: [
                { mode: "Default", title: "Mode Default", active: true, total: 1, top: 0, height: 300,
                  rest_top: 240,
                  bindings: [{ start: "s1", n: 0, placed: false,
                               control: { device: "dev", device_name: "T.16000M", control: "button 3",
                                          label: "Button 3" },
                               place: { x: 24, y: 40 }, origin: { x: 0, y: 0 },
                               gates: { mode: { text: "active", state: "active" },
                                        claim: { text: "claimed: T.16000M", state: "active" }, pause: false },
                               gate_places: { mode: { x: 224, y: 40 }, claim: { x: 424, y: 40 } } }] }
            ],
            boxes: [
                { id: "b1", kind: "tempo", name: "Tempo", line: "300 ms", lane: 0, binding: "s1",
                  place: { x: 624, y: 40 }, origin: { x: 0, y: 0 }, placed: false,
                  keeps_running_while_paused: false,
                  points: [{ name: "short", label: "short", number_shown: true },
                           { name: "long", label: "long", number_shown: false }] },
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "", lane: 0,
                  place: { x: 824, y: 40 }, origin: { x: 0, y: 0 }, placed: false,
                  keeps_running_while_paused: false, points: [] },
                { id: "b3", kind: "map-to-vjoy", name: "Map to vJoy", line: "", lane: 0,
                  place: { x: 824, y: 140 }, origin: { x: 0, y: 0 }, placed: false,
                  keeps_running_while_paused: false, points: [] }
            ],
            connections: [
                { id: "c1", from: "s1", point: "", to: "b1", order: 0, loop_back: false },
                { id: "c2", from: "b1", point: "short", to: "b2", order: 0, number: 1, loop_back: false },
                { id: "c3", from: "b1", point: "short", to: "b3", order: 1, number: 2, loop_back: false }
            ]
        })
    }

    // A chart whose first box was moved off the row: its connection from the control's box.
    function movedChart() {
        var c = JSON.parse(chart())
        c.boxes[0].place = { x: 624, y: 140 }
        return JSON.stringify(c)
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

    // An item's rectangle in chart units (zoom 100%): measured in the chart's own view, not the
    // window, whose left ruler moves everything 26 to the right.
    function rectOf(item) {
        var p = item.mapToItem(find("flowCanvasView").contentItem, 0, 0)
        return { x: p.x, y: p.y, w: item.width, h: item.height }
    }

    // 16 S68, S81 (check CP-8): a point's order number sits past the point's name, not over it.
    // Fails on the old code: the number's left edge was 6 units right of the point, inside the
    // name, which starts 8 units right of the point and is about 26 wide.
    function test_the_order_number_is_clear_of_the_point_name() {
        var label = find("flowPointLabel:short", find("flowBox:b1"))
        verify(label.visible)
        var name = rectOf(label)
        var numbers = ["c2", "c3"]
        for (var i = 0; i < numbers.length; i++) {
            var badge = find("flowConnectionNumber", find("flowConnection:" + numbers[i]))
            verify(badge.visible)
            verify(rectOf(badge).x >= name.x + label.contentWidth,
                   numbers[i] + ": the number starts at " + rectOf(badge).x + ", the name ends at "
                   + (name.x + label.contentWidth))
        }
    }

    // 16 S68, S70, S71 (check CP-11): each gate is on a line: one into the Mode gate from the
    // control's box and one into the Claim gate from the Mode gate. Fails on the old code: no
    // such line was drawn, a gate sat on a line only where the first box's connection ran under it.
    function test_each_gate_has_a_line_into_it() {
        var mode = find("flowGateLeg", find("flowGate:s1/mode"))
        var claim = find("flowGateLeg", find("flowGate:s1/claim"))
        verify(mode.visible)
        verify(claim.visible)
        compare(rectOf(mode).x, 24 + layout.box.w)
        compare(rectOf(mode).x + mode.width, 224)
        compare(rectOf(claim).x, 224 + layout.box.w)
        compare(rectOf(claim).x + claim.width, 424)
    }

    // The first box's connection leaves the last gate, so a box placed off the row is joined to
    // the Claim gate too. Fails on the old code: the line left the control's box, and with the
    // box off the row it bent at the Mode gate and the Claim gate had no line out.
    function test_the_connection_from_a_control_leaves_the_last_gate() {
        win.ed.chartJson = movedChart()
        wait(50)
        var line = find("flowConnection:c1")
        compare(line.pts[0].x, 424 + layout.box.w)
        compare(line.pts[0].y, 40 + layout.box.h / 2)
        compare(line.pts[line.pts.length - 1].x, 624)
    }

    // 16 S20, S68 (FIX-LIST 62): a point's name sits clear of every connection line, which leaves
    // each point level. Fails on the old code: the name was centred on its own point, so the
    // line ran through the word (the word looked struck through).
    function test_the_point_names_sit_clear_of_the_lines() {
        var box = find("flowBox:b1")
        var lines = ["short", "long"].map(function(n) {
            var dot = rectOf(find("flowPoint:" + n, box))
            return dot.y + dot.h / 2
        });
        ["short", "long"].forEach(function(n) {
            var label = find("flowPointLabel:" + n, box)
            verify(label.visible)
            var r = rectOf(label)
            for (var i = 0; i < lines.length; i++)
                verify(!(r.y < lines[i] + 1 && r.y + r.h > lines[i] - 1),
                       n + " spans " + r.y + ".." + (r.y + r.h) + ", a line runs at " + lines[i])
        })
    }
}
