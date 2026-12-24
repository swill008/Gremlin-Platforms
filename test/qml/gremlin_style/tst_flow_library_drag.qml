// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowLibraryPanel.qml's row drag onto qml/FlowCanvas.qml (16 S200, S202, S203), driven with
// real mouse events as a hand drags: the press on the row's text, small steps, the release over
// the target. The drop lands where the pointer is. Before this the drop point was the ghost's
// fixed hot spot 12 px from the row's left edge, carried along at the press offset, so a row
// grabbed by its text dropped up to a row's width left of the pointer: onto a control's box it
// inserted nothing, onto empty chart it landed somewhere else.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowLibraryDrag"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })
    readonly property string library: JSON.stringify({
        find: "", fits: { text: "Fits: any control", on: false },
        groups: [{ title: "Plain actions (2)", open: true,
                   rows: [{ name: "Map to vJoy", heading: "Map to", what_it_does: "Maps.", enabled: true },
                          { name: "Map to Keyboard", heading: "Map to", what_it_does: "Keys.", enabled: true }] }]
    })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1500
            height: 600
            visible: true
            property alias ed: _ed
            property var editor: _ed
            property var calls: []
            function act(id, args) { calls.push({ id: id, args: args }); return "" }
            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"connections\":[]}"
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: ""
                property string statusJson: ""
                property string libraryJson: testCase.library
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
            // As WindowBindingFlowEditor.qml lays them out: the chart, then the Action Library.
            RowLayout {
                anchors.fill: parent
                spacing: 0
                FlowCanvas {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    editor: _ed
                    act: function(id, args) { return _win.act(id, args) }
                }
                FlowLibraryPanel {
                    Layout.preferredWidth: 400
                    Layout.fillHeight: true
                }
            }
        }
    }

    property var win: null

    // One lane; a control's box s1 at (24, 40), its Mode gate at (224, 40).
    function chart() {
        return JSON.stringify({
            layout: layout, size: { w: 1000, h: 400 },
            lanes: [{ mode: "Default", title: "Mode Default", active: true, total: 1, top: 0, height: 400, rest_top: 300,
                      bindings: [{ start: "s1", n: 0, placed: false,
                                   control: { device: "dev", device_name: "T.16000M", control: "button 3", label: "Button 3" },
                                   place: { x: 24, y: 40 }, origin: { x: 0, y: 0 },
                                   gates: { mode: { text: "Mode: Default · active", state: "active" }, pause: false },
                                   gate_places: { mode: { x: 224, y: 40 } } }] }],
            boxes: [], connections: []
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

    function find(name, from, text) {
        var start = from || win.contentItem
        if (start.objectName === name && (text === undefined || start.text === text))
            return start
        for (var i = 0; i < start.children.length; i++) {
            var f = find(name, start.children[i], text)
            if (f)
                return f
        }
        return null
    }

    function inserts() { return win.calls.filter(function(c) { return c.id === "flow.insert" }) }

    // Presses the row on its text (100 px in), moves 3 px a step with the event loop running
    // between (as a hand drag), and lets go with the pointer at view point (vx, vy).
    function handDrag(rowText, vx, vy) {
        var row = find("flowLibraryRow", null, rowText).parent
        var p = row.mapToItem(win.contentItem, 100, row.height / 2)
        var t = find("flowCanvasView").mapToItem(win.contentItem, vx, vy)
        mousePress(win.contentItem, p.x, p.y, Qt.LeftButton)
        var steps = Math.ceil(Math.max(Math.abs(t.x - p.x), Math.abs(t.y - p.y)) / 3)
        for (var s = 1; s <= steps; s++) {
            mouseMove(win.contentItem, p.x + (t.x - p.x) * s / steps, p.y + (t.y - p.y) * s / steps, -1, Qt.LeftButton)
            wait(1)
        }
        mouseRelease(win.contentItem, t.x, t.y, Qt.LeftButton)
        wait(20)
    }

    function test_a_row_dropped_on_a_control_box_inserts_and_connects() {
        handDrag("Map to Keyboard", 64, 68)   // the pointer on s1's box (24-184 across)
        compare(inserts().length, 1)
        compare(JSON.stringify(inserts()[0].args), JSON.stringify({ item: "Map to Keyboard", x: -1, y: -1, onto: "s1" }))
    }

    function test_a_row_dropped_on_empty_chart_lands_under_the_pointer() {
        handDrag("Map to vJoy", 600, 300)
        compare(inserts().length, 1)
        // The box is centred on the pointer: its top left half a box up and left (16 S99).
        compare(JSON.stringify(inserts()[0].args), JSON.stringify({ item: "Map to vJoy", x: 600 - 80, y: 300 - 28, onto: "" }))
    }
}
