// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor's labelled frames (16 S336, S337; D-16-FRAMES), through the real
// qml/FlowCanvas.qml, FlowFrames.qml and FlowFrame.qml over a stand-in for the window's
// FlowEditor (as tst_flow_chart_marks.qml does): a frame is drawn first in the chart's world,
// under every lane, box and connection, with its label on a tab at its top left; selected, it
// shows eight handles; a double-click on the label starts its rename and Enter runs
// flowEditor.frame.rename; Ctrl+drag on the tab runs one frame.move with `alone`; Insert ›
// Frame's drag runs frame.add. Any QML warning fails the case. Every case fails on the old code:
// FlowFrames.qml and FlowFrame.qml did not exist and the canvas drew no frame.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowFrames"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1300
            height: 600
            visible: true

            property alias ed: _ed
            property alias canvas: _canvas
            property var calls: []

            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"connections\":[],\"frames\":[]}"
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
                id: _canvas
                anchors.fill: parent
                editor: _ed
                act: function(id, args) {
                    var next = _win.calls.slice()
                    next.push({ id: id, args: args })
                    _win.calls = next
                    return id === "frame.add" ? { frame: "f9" } : undefined
                }
            }
        }
    }

    property var win: null

    // One frame "Throttle" over an empty chart.
    function chart() {
        return JSON.stringify({
            layout: layout,
            size: { w: 1200, h: 500 },
            bounds: { x: 0, y: 0, w: 1200, h: 500 },
            lanes: [],
            boxes: [],
            connections: [],
            frames: [{ id: "f1", label: "Throttle", rect: { x: 100, y: 80, w: 600, h: 300 },
                       inside: ["s1", "b1"] }]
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

    function count(name, from) {
        var n = from.objectName === name ? 1 : 0
        for (var i = 0; i < from.children.length; i++)
            n += count(name, from.children[i])
        return n
    }

    function callsOf(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    // 16 S336: the frames are the world's first child, so every lane, box and connection is
    // drawn over them; the frame sits at its world rectangle with its label on a tab that sits
    // on its top edge at the left.
    function test_a_frame_draws_behind_the_boxes_with_its_label_tab() {
        var world = find("flowCanvasWorld")
        verify(world !== null)
        compare(world.children[0].objectName, "flowFrames")
        var frame = find("flowFrame", world)
        verify(frame !== null)
        compare(frame.x, 100)
        compare(frame.y, 80)
        compare(frame.width, 600)
        compare(frame.height, 300)
        var tab = find("flowFrameTab", frame)
        var label = find("flowFrameLabel", tab)
        verify(tab.visible && label.visible)
        compare(label.text, "Throttle")
        verify(tab.y < 0 && tab.y + tab.height > 0, "the tab sits on the top edge")
        verify(tab.x > 0 && tab.x < 40, "at the left")
        compare(count("flowFrameHandle", frame), 0, "not selected: no handles")
    }

    // 16 S337: a selected frame shows its eight resize handles.
    function test_a_selected_frame_shows_eight_handles() {
        win.ed.selectionJson = "{\"boxes\":[],\"connections\":[],\"frames\":[\"f1\"]}"
        var frame = find("flowFrame")
        tryCompare(frame, "selected", true)
        compare(count("flowFrameHandle", frame), 8)
    }

    // 16 S337: a double-click on the label starts its rename, the label selected for typing;
    // Enter runs flowEditor.frame.rename with the typed label.
    function test_a_double_click_on_the_label_starts_its_rename() {
        var tab = find("flowFrameTab")
        mouseDoubleClickSequence(tab, 10, tab.height / 2)
        var edit = find("flowFrameRename")
        tryVerify(function() { return edit.visible && edit.activeFocus })
        compare(edit.selectedText, "Throttle")
        keyClick(Qt.Key_G)
        keyClick(Qt.Key_O)
        keyClick(Qt.Key_Return)
        var renames = callsOf("frame.rename")
        compare(renames.length, 1)
        compare(renames[0].args.frame, "f1")
        compare(renames[0].args.label, "go")
        verify(!edit.visible)
    }

    // 16 S337: a drag on the tab runs one frame.move when let go, at the frame's new top left;
    // with Ctrl the frame moves alone. The press selects the frame.
    function test_a_ctrl_drag_on_the_tab_moves_the_frame_alone() {
        var tab = find("flowFrameTab")
        var world = find("flowCanvasWorld")
        // The pointer's moves are given on the world, which stays put (the tab follows them).
        var p = tab.mapToItem(world, 10, tab.height / 2)
        mousePress(tab, 10, tab.height / 2, Qt.LeftButton, Qt.ControlModifier)
        mouseMove(world, p.x + 20, p.y + 10, -1, Qt.LeftButton, Qt.ControlModifier)
        mouseMove(world, p.x + 120, p.y + 60, -1, Qt.LeftButton, Qt.ControlModifier)
        compare(callsOf("frame.move").length, 0, "nothing runs before it is let go")
        mouseRelease(world, p.x + 120, p.y + 60, Qt.LeftButton, Qt.ControlModifier)
        compare(callsOf("frame.select").length, 1)
        var moves = callsOf("frame.move")
        compare(moves.length, 1)
        compare(moves[0].args.frame, "f1")
        compare(moves[0].args.alone, true)
        compare(moves[0].args.x, 220)
        compare(moves[0].args.y, 140)
    }

    // 16 S336: Insert › Frame (the canvas's startFrame) makes the next drag on the chart draw a
    // frame: letting go runs frame.add with the dragged rectangle, and the new frame's label is
    // then typed in place.
    function test_insert_frame_draws_a_frame_with_a_drag() {
        win.canvas.startFrame()
        var draw = find("flowFrameDraw")
        tryVerify(function() { return draw.visible })
        mouseDrag(draw, 800, 100, 200, 150)
        var adds = callsOf("frame.add")
        compare(adds.length, 1)
        verify(Math.abs(adds[0].args.x - 800) <= 1 && Math.abs(adds[0].args.y - 100) <= 1)
        verify(adds[0].args.width >= 200 && adds[0].args.height >= 150)
        verify(!draw.visible, "one frame per Insert › Frame")
        compare(find("flowFrames").renaming, "f9")
    }
}
