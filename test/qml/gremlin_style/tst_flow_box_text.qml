// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor chart's text stays in its boxes (16 S67, S68, S324; G6), through the
// real qml/FlowCanvas.qml, FlowItems.qml and FlowBox.qml over a stand-in for the window's
// FlowEditor (as tst_flow_chart_marks.qml does). Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowBoxText"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1300
            height: 500
            visible: true

            property alias ed: _ed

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
                anchors.fill: parent
                editor: _ed
                act: function(id, args) { return "" }
            }
        }
    }

    property var win: null

    function part(text, key) {
        return key ? { text: text, key: key } : { text: text }
    }

    // A control box s1 whose chart `h` is the old 56 with three value lines (Treat as, the
    // Activate between range, a Note), and a Tempo b1 with two named points: short goes to b2 up
    // the chart, long to b3 down it.
    function chart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1200, h: 460 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: false,
                         control: { device: "dev", device_name: "T.16000M", control: "axis 1",
                                    label: "X Axis", treat_as: "Axis as Button", h: 56,
                                    lines: [[part("Treat as ", ""), part("Button", "treat_as")],
                                            [part("Activate between ", ""), part("0.20", "between_low"),
                                             part(" to ", ""), part("0.80", "between_high")],
                                            [part("gear", "note")]] },
                         place: { x: 24, y: 40 } }],
            central: [],
            boxes: [
                { id: "b1", kind: "tempo", name: "Tempo", line: "300 ms", mode: 0, binding: "s1",
                  place: { x: 424, y: 200 }, placed: true,
                  keeps_running_while_paused: false,
                  points: [{ name: "short", label: "short", number_shown: false },
                           { name: "long", label: "long", number_shown: false }] },
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "", mode: 0,
                  place: { x: 624, y: 60 }, placed: true,
                  keeps_running_while_paused: false, points: [] },
                { id: "b3", kind: "map-to-vjoy", name: "Map to vJoy", line: "", mode: 0,
                  place: { x: 624, y: 340 }, placed: true,
                  keeps_running_while_paused: false, points: [] }
            ],
            leaders: [
                { id: "c2", from: { box: "b1", point: "short" }, to: { box: "b2" }, loose: false, order: 0, loop_back: false },
                { id: "c3", from: { box: "b1", point: "long" }, to: { box: "b3" }, loose: false, order: 0, loop_back: false }
            ]
        })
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

    // An item's rectangle in chart units (zoom 100%), measured in the chart's own view.
    function rectOf(item, h) {
        var p = item.mapToItem(find("flowCanvasView").contentItem, 0, 0)
        return { x: p.x, y: p.y, w: item.width, h: h === undefined ? item.height : h }
    }

    // 16 S67, S324 (G6: "we need the text to fit in the cells"): a control box with three value
    // lines is tall enough for all three, each line's bottom inside the box, whatever `h` the
    // chart gave. Fails on ff881a065: the box was drawn at the chart's 56, the three lines (drawn
    // under the own line, 45 to 92) ran out of its bottom edge.
    function test_a_control_box_with_three_lines_holds_all_three() {
        var box = find("flowBox:s1")
        verify(box !== null)
        var body = rectOf(box)
        var keys = ["treat_as", "between_low", "between_high", "note"]
        for (var i = 0; i < keys.length; i++) {
            var text = find("flowValue:" + keys[i], box)
            verify(text !== null, keys[i])
            var r = rectOf(text, text.contentHeight)
            verify(r.y + r.h <= body.y + body.h,
                   keys[i] + " ends at " + (r.y + r.h) + ", the box ends at " + (body.y + body.h))
        }
        compare(box.height, 104)
    }

    // 16 S67 (G6): only a box that needs it grows. The boxes with no value lines keep their 56 (the
    // control box above, with its three, is 104). Passes on the old code too: it guards the change
    // from growing every box.
    function test_a_box_without_more_lines_keeps_its_height() {
        compare(find("flowBox:b2").height, 56)
        compare(find("flowBox:b3").height, 56)
    }

    // The bounds of a line's pieces (axis-aligned) meet the label's rectangle.
    function lineMeets(pts, r) {
        for (var i = 0; i + 1 < pts.length; i++) {
            var x0 = Math.min(pts[i].x, pts[i + 1].x) - 0.5
            var x1 = Math.max(pts[i].x, pts[i + 1].x) + 0.5
            var y0 = Math.min(pts[i].y, pts[i + 1].y) - 0.5
            var y1 = Math.max(pts[i].y, pts[i + 1].y) + 0.5
            if (x0 < r.x + r.w && x1 > r.x && y0 < r.y + r.h && y1 > r.y)
                return true
        }
        return false
    }

    // 16 S20, S68 (G6: Tempo's "short" was drawn over its line): a point's name overlaps no
    // connection leaving the box. Short's line turns up at the middle between the boxes and
    // long's turns down; each name is on the side the turn is not. Fails on ff881a065: both names
    // were above the first stretch, so the upward turn of short's line ran through "short".
    function test_a_point_name_does_not_overlap_the_lines() {
        var box = find("flowBox:b1")
        var names = ["short", "long"]
        var ids = ["c2", "c3"]
        for (var n = 0; n < names.length; n++) {
            var label = find("flowPointLabel:" + names[n], box)
            verify(label.visible)
            var r = rectOf(label, label.contentHeight)
            r.w = label.contentWidth
            for (var c = 0; c < ids.length; c++) {
                var line = find("flowConnection:" + ids[c])
                verify(line !== null)
                verify(!lineMeets(line.pts, r),
                       names[n] + " (" + r.x + "," + r.y + " " + r.w + "x" + r.h + ") meets " + ids[c])
            }
        }
    }
}
