// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor's labelled frames (16 S341, S342; D-16-FRAMES), through the real
// qml/FlowCanvas.qml, FlowFrames.qml and FlowFrame.qml over a stand-in for the window's
// FlowEditor (as tst_flow_chart_marks.qml does): a frame is drawn first in the chart's world,
// under every box, gate and connection, with its label on a tab at its top left; selected, it
// shows eight handles; a double-click on the label starts its rename and Enter runs
// flowEditor.frame.rename; Ctrl+drag on the tab runs one frame.move with `alone`; Insert ›
// Frame's drag runs frame.add, from anywhere on the view (below the lowest item too); while a
// frame is dragged every item it carries is drawn moved (the boxes too, not only the gates, and
// a frame inside it); Delete takes a selection of frames alone while the profile is running. Any
// QML warning fails the case. Every case fails on the old code: FlowFrames.qml and FlowFrame.qml
// did not exist and the canvas drew no frame (each later case names its own old fault).
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_actions.js" as FlowActions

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

            // What FlowMenuBar.qml reads of the window (the real one is WindowBindingFlowEditor).
            property var editor: _ed
            property var setupSide: ({ open: false })
            property var librarySide: ({ open: false })
            // The grid rows FlowMenuBar.qml's View menu reads of the window (D-16-NO-BANDS, 16 S59;
            // the real window's defaults).
            property bool gridOn: true
            property int gridSize: 8
            property bool snapOn: true
            property bool snapEntOn: true
            property bool guidesOn: true
            function pickedControl() { return null }
            function offeredKinds() { return { quick: [], groups: [] } }
            function act(id, args, how) { return undefined }

            property alias bar: _bar
            FlowMenuBar {
                id: _bar
                x: 0
                y: 0
                width: 600
                z: 5
            }

            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"leaders\":[],\"frames\":[]}"
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: ""
                property string statusJson: ""
                property int zoomPercent: 100
                property bool running: false
                property bool paused: false
                property string undoText: ""
                property string redoText: ""
                property bool canUndo: false
                property bool canRedo: false
                // Options › Switch the Map to the Control You Move reads it.
                property bool followPresses: false
                // Options › Auto-Adjust Items While Resizing reads it (LG8).
                property bool autoAdjust: true
                // What FlowMenuBar.qml reads since the split menus (Save as Flow…, Fade Highlights).
                property string saveFlowReason: ""
                property bool fadeHighlights: false
                signal found()
                function checkConnection(from, point, to) { return "" }
                function checkInsert(name, onto) { return "" }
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
            modes: [{ mode: "Default", parent: "" }],
            bindings: [],
            central: [],
            boxes: [],
            leaders: [],
            frames: [{ id: "f1", label: "Throttle", rect: { x: 100, y: 80, w: 600, h: 300 },
                       inside: ["s1", "b1"] }]
        })
    }

    // No bands (D-16-NO-BANDS; the box's nobands-json.md): s1 (T.16000M · Button 3) with its
    // Mode and Claim gates and a Tempo b1, all inside the frame "Throttle", and b2 below it,
    // outside; every place a world point, from the world's (0, 0) as the frames' rects are.
    function carriedChart() {
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1200, h: 300 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: false,
                         control: { device: "dev", device_name: "T.16000M", control: "button 3",
                                    label: "Button 3" },
                         place: { x: 24, y: 40 },
                         gates: { mode: { text: "active", state: "active" },
                                  claim: { text: "claimed: T.16000M", state: "active" }, pause: false },
                         gate_places: { mode: { x: 224, y: 40 }, claim: { x: 424, y: 40 } } }],
            central: [],
            boxes: [
                { id: "b1", kind: "tempo", name: "Tempo", line: "300 ms", mode: 0, binding: "s1",
                  place: { x: 624, y: 40 }, placed: false,
                  keeps_running_while_paused: false,
                  points: [{ name: "short", label: "short", number_shown: true },
                           { name: "long", label: "long", number_shown: false }] },
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "", mode: 0,
                  place: { x: 824, y: 160 }, placed: false,
                  keeps_running_while_paused: false, points: [] }
            ],
            leaders: [{ id: "c1", from: { box: "s1", point: "" }, to: { box: "b1" }, loose: false, order: 0, loop_back: false }],
            frames: [{ id: "f1", label: "Throttle", rect: { x: 10, y: 20, w: 790, h: 100 },
                       inside: ["b1", "s1", "s1/claim", "s1/mode"] }]
        })
    }

    // carriedChart() with a frame "Inner" round b1, fully inside "Throttle", so Throttle's
    // `inside` lists it (Rust's chart_frames: what a drag carries, frames too).
    function nestedChart() {
        var c = JSON.parse(carriedChart())
        c.frames[0].inside = c.frames[0].inside.concat(["f2"]).sort()
        c.frames.push({ id: "f2", label: "Inner", rect: { x: 600, y: 30, w: 190, h: 80 }, inside: ["b1"] })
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

    function count(name, from) {
        var n = from.objectName === name ? 1 : 0
        for (var i = 0; i < from.children.length; i++)
            n += count(name, from.children[i])
        return n
    }

    // The FlowFrame drawing frame `id`.
    function frameOf(id, from) {
        var start = from || win.contentItem
        if (start.objectName === "flowFrame" && start.frameId === id)
            return start
        for (var i = 0; i < start.children.length; i++) {
            var found = frameOf(id, start.children[i])
            if (found)
                return found
        }
        return null
    }

    function callsOf(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    // 16 S341: the frames are the world's second child, over the grid (its first, the
    // background) and under every box, gate and connection; the frame sits at its world
    // rectangle with its label on a tab that sits on its top edge at the left.
    function test_a_frame_draws_behind_the_boxes_with_its_label_tab() {
        var world = find("flowCanvasWorld")
        verify(world !== null)
        compare(world.children[0].objectName, "flowGrid")
        compare(world.children[1].objectName, "flowFrames")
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

    // 16 S342: a selected frame shows its eight resize handles.
    function test_a_selected_frame_shows_eight_handles() {
        win.ed.selectionJson = "{\"boxes\":[],\"leaders\":[],\"frames\":[\"f1\"]}"
        var frame = find("flowFrame")
        tryCompare(frame, "selected", true)
        compare(count("flowFrameHandle", frame), 8)
    }

    // 16 S342: a double-click on the label starts its rename, the label selected for typing;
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

    // 16 S342: a drag on the tab runs one frame.move when let go, at the frame's new top left;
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

    // 16 S341: Insert › Frame (the canvas's startFrame) makes the next drag on the chart draw a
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

    // 16 S341 with S338 (the whole visible area takes clicks): Insert › Frame's drag may start
    // below the lowest item, where the world (it ends at the chart's bounds) does not reach; it
    // draws the frame there, not a selection band. Old code: the drawing filled the world only,
    // so the press went to the chart's own mouse area, which started a selection band, ran no
    // frame.add and left the drawing armed.
    function test_insert_frame_draws_below_the_lowest_item() {
        win.ed.chartJson = carriedChart()
        var world = find("flowCanvasWorld")
        var view = find("flowCanvasView")
        tryCompare(world, "height", 300)
        win.canvas.startFrame()
        var draw = find("flowFrameDraw")
        tryVerify(function() { return draw.visible })
        var at = { x: 100, y: view.height - 120 }
        var p = view.mapToItem(world, at.x, at.y)
        verify(p.y > world.height + 50, "the press is well below the lowest item")
        mouseDrag(view, at.x, at.y, 200, 80)
        var adds = callsOf("frame.add")
        compare(adds.length, 1)
        verify(Math.abs(adds[0].args.x - p.x) <= 1 && Math.abs(adds[0].args.y - p.y) <= 1)
        verify(adds[0].args.width >= 200 && adds[0].args.height >= 80)
        verify(!draw.visible, "one frame per Insert › Frame")
        compare(find("flowFrames").renaming, "f9")
        verify(!find("flowBand").visible, "no selection band")
    }

    // 16 S341 with S104, S338 (the view pans anywhere on the world): with a box left of and above
    // the origin and the view at the bounds' top left, Insert › Frame's drag may start there;
    // frame.add gets the press's world point, left of and above the origin. Old code (pf9/t9c with box/gaps merged): the drawing started at the
    // world's (0, 0), so a press in the content's top-left strip went to the chart's own mouse
    // area, which started a selection band and ran no frame.add.
    function test_insert_frame_draws_left_of_and_above_the_origin() {
        var c = JSON.parse(carriedChart())
        c.boxes[1].place = { x: -360, y: -260 }
        c.bounds = { x: -400, y: -300, w: 1600, h: 600 }
        win.ed.chartJson = JSON.stringify(c)
        var world = find("flowCanvasWorld")
        var view = find("flowCanvasView")
        win.canvas.panX = 400
        win.canvas.panY = 300
        tryCompare(world, "x", 400)
        tryCompare(world, "y", 300)
        win.canvas.startFrame()
        var draw = find("flowFrameDraw")
        tryVerify(function() { return draw.visible })
        var at = { x: 20, y: 20 }
        var p = view.mapToItem(world, at.x, at.y)
        verify(p.x < -300 && p.y < -200, "the press is left of and above the origin")
        mouseDrag(view, at.x, at.y, 200, 80)
        var adds = callsOf("frame.add")
        compare(adds.length, 1)
        verify(Math.abs(adds[0].args.x - p.x) <= 1 && Math.abs(adds[0].args.y - p.y) <= 1)
        verify(adds[0].args.width >= 200 && adds[0].args.height >= 80)
        verify(!draw.visible, "one frame per Insert › Frame")
        verify(!find("flowBand").visible, "no selection band")
    }

    // ---- a frame left of and above the origin (16 S104, S342; box/originfix) ------------------

    // One frame "Throttle" at (-350, -250), left of and above the origin, on an empty chart whose
    // bounds hold it; the view panned to the bounds' top left (-400, -300).
    function leftOfOriginChartBox() {
        win.ed.chartJson = JSON.stringify({
            layout: layout,
            bounds: { x: -400, y: -300, w: 1600, h: 800 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [], central: [], boxes: [], leaders: [],
            frames: [{ id: "f1", label: "Throttle", rect: { x: -350, y: -250, w: 300, h: 200 }, inside: [] }]
        })
        win.canvas.panX = 400
        win.canvas.panY = 300
        wait(50)
    }

    // A frame left of and above the origin is in view and is dragged by its tab to its new world
    // place. Passes on 922f6a6d0 (box/gaps put it inside the content; no frame code clamps);
    // fails on 820fbc777, where the content started at the origin and the frame was out of reach.
    function test_a_frame_above_and_left_of_the_origin_moves_by_its_tab_box() {
        leftOfOriginChartBox()
        var tab = find("flowFrameTab")
        var world = find("flowCanvasWorld")
        var view = find("flowCanvasView")
        var seen = tab.mapToItem(view, 10, tab.height / 2)
        verify(seen.x >= 0 && seen.y >= 0, "the tab is in view: " + JSON.stringify(seen))
        var p = tab.mapToItem(world, 10, tab.height / 2)
        mousePress(tab, 10, tab.height / 2)
        mouseMove(world, p.x + 20, p.y + 10, -1, Qt.LeftButton)
        mouseMove(world, p.x + 120, p.y + 60, -1, Qt.LeftButton)
        mouseRelease(world, p.x + 120, p.y + 60, Qt.LeftButton)
        var moves = callsOf("frame.move")
        compare(moves.length, 1)
        compare(moves[0].args.frame, "f1")
        compare(moves[0].args.x, -230)
        compare(moves[0].args.y, -190)
    }

    // 16 S342 (the approved picture: dragging the frame carries the boxes): while a frame is
    // dragged, every item it carries is drawn moved with it before anything runs, the control
    // box and the box inside as well as the gate; a box outside it stays. Old code: the lane
    // (now FlowItems.qml) drew its boxes through flow_drag.js directly, so they stayed put while
    // the frame and the gates moved, and jumped on release.
    function test_a_drag_draws_what_the_frame_carries_moved() {
        win.ed.chartJson = carriedChart()
        tryVerify(function() { return find("flowBox:b1") !== null && find("flowGate:s1/mode") !== null })
        var items = ["flowBox:s1", "flowBox:b1", "flowGate:s1/mode", "flowBox:b2"].map(function(n) { return find(n) })
        items.forEach(function(item) { verify(item !== null) })
        var before = items.map(function(item) { return item.x })
        var tab = find("flowFrameTab")
        var world = find("flowCanvasWorld")
        var p = tab.mapToItem(world, 10, tab.height / 2)
        mousePress(tab, 10, tab.height / 2)
        mouseMove(world, p.x + 20, p.y + 10, -1, Qt.LeftButton)
        mouseMove(world, p.x + 100, p.y + 50, -1, Qt.LeftButton)
        compare(items[0].x, before[0] + 100, "the control box is carried")
        compare(items[1].x, before[1] + 100, "the box inside is carried")
        compare(items[2].x, before[2] + 100, "its gate is carried")
        compare(items[3].x, before[3], "the box outside stays")
        mouseRelease(world, p.x + 100, p.y + 50, Qt.LeftButton)
        var moves = callsOf("frame.move")
        compare(moves.length, 1)
        compare(moves[0].args.alone, false)
        compare(moves[0].args.x, 110)
        compare(moves[0].args.y, 70)
    }

    // 16 S342: a frame fully inside the dragged one (in its `inside`) is drawn moved with it
    // during the drag, as its boxes are, not left behind to jump on release. Old code:
    // flow_frames.js shownRect moved the dragged frame only.
    function test_a_drag_draws_an_inner_frame_moved() {
        win.ed.chartJson = nestedChart()
        tryVerify(function() { return frameOf("f2") !== null && find("flowBox:b1") !== null })
        var outer = frameOf("f1")
        var inner = frameOf("f2")
        var box = find("flowBox:b1")
        var boxX = box.x
        compare(inner.x, 600)
        compare(inner.y, 30)
        var tab = find("flowFrameTab", outer)
        var world = find("flowCanvasWorld")
        var p = tab.mapToItem(world, 10, tab.height / 2)
        mousePress(tab, 10, tab.height / 2)
        mouseMove(world, p.x + 20, p.y + 10, -1, Qt.LeftButton)
        mouseMove(world, p.x + 100, p.y + 50, -1, Qt.LeftButton)
        compare(outer.x, 110)
        compare(inner.x, 700, "the inner frame is carried")
        compare(inner.y, 80)
        compare(box.x, boxX + 100, "with the box inside it")
        mouseRelease(world, p.x + 100, p.y + 50, Qt.LeftButton)
        var moves = callsOf("frame.move")
        compare(moves.length, 1)
        compare(moves[0].args.frame, "f1")
        compare(moves[0].args.alone, false)
    }

    // 16 S60, S92, S343 (question 31 a): the Insert menu stays on while the profile is running for
    // its Frame row; Action… is greyed then. FlowMenuBar.qml's Insert menu used to be off whole.
    function test_insert_frame_is_enabled_while_the_profile_runs() {
        var bar = win.bar
        var insert = null
        for (var i = 0; i < bar.count; i++)
            if (bar.menuAt(i).title === "Insert")
                insert = bar.menuAt(i)
        verify(insert !== null, "the Insert menu")
        function row(name) {
            for (var i = 0; i < insert.count; i++) {
                var item = insert.itemAt(i)
                if (item && item.objectName === name)
                    return item
            }
            return null
        }
        win.ed.running = false
        verify(insert.enabled, "Insert on while stopped")
        verify(row("flowMenuInsertFrame").enabled, "Frame on while stopped")
        verify(insert.menuAt(0).enabled, "Action... on while stopped")
        win.ed.running = true
        verify(insert.enabled, "the Insert menu stays on while running")
        verify(row("flowMenuInsertFrame").enabled, "Frame on while running")
        verify(!insert.menuAt(0).enabled, "Action... greyed while running")
    }

    // 16 S343: a frame is layout, so Delete takes a selection of frames alone while the profile
    // is running, as a move works then (16 S93); a selection of boxes stays greyed (16 S82, S92).
    // flow_actions.js canDelete is the one rule the Edit menu's row and the declared
    // flowEditor.delete read. Old code: canDelete refused anything while running.
    function test_delete_takes_a_selected_frame_while_the_profile_runs() {
        function w(running, selection) {
            return { editor: { running: running, selectionJson: JSON.stringify(selection) } }
        }
        var frame = { boxes: [], leaders: [], frames: ["f1"] }
        var box = { boxes: ["b1"], leaders: [], frames: [] }
        verify(FlowActions.canDelete(w(true, frame)), "a frame while running")
        verify(FlowActions.canDelete(w(false, frame)), "a frame while stopped")
        verify(!FlowActions.canDelete(w(true, box)), "a box while running stays greyed")
        verify(FlowActions.canDelete(w(false, box)), "a box while stopped")
        verify(!FlowActions.canDelete(w(true, { boxes: [], leaders: [], frames: [] })), "nothing selected")
    }
}
