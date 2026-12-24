// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowLane.qml's words on the chart that the live-view trial found hard to
// read (PF7 F3a, F4): "found: you pressed it" drawn over another binding's loop
// note (16 S105), and a child mode's inherited chip at 35% (16 S74, S102).
// Driven over a stand-in for the window's FlowEditor, as tst_flow_canvas.qml.
// The first two cases fail on the code before these fixes. Any QML warning
// fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowLaneWords"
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
                function laneTitle(mode, shown) { return "Mode " + mode + " · " + shown + " shown" }
                function insertMenu(box, point) { return "{\"quick\":[],\"groups\":[]}" }
                function pressFound(device, control) {}
            }

            FlowCanvas {
                id: _canvas
                anchors.fill: parent
                editor: _ed
                act: function(id, args) { return "" }
            }
        }
    }

    property var win: null

    function binding(start, control, top) {
        return { start: start, n: 0, placed: false,
                 control: { device: "dev", device_name: "T.16000M", control: control,
                            label: control.charAt(0).toUpperCase() + control.slice(1) },
                 place: { x: 24, y: top }, origin: { x: 0, y: 0 },
                 gates: { mode: { text: "active", state: "active" },
                          claim: { text: "claimed: T.16000M", state: "active" } },
                 gate_places: { mode: { x: 224, y: top }, claim: { x: 424, y: top } } }
    }

    // The same binding while the profile is paused (16 S75; D-8): its own Pause
    // gate in a third column, which chart_json gives as a place and as
    // `gates.pause` (words "paused", the state of a gate that stops the path).
    function pausedBinding(start, control, top) {
        var b = binding(start, control, top)
        b.gates.pause = { text: "paused", state: "not active" }
        b.gate_places.pause = { x: 624, y: top }
        return b
    }

    function pausedChart() {
        return JSON.stringify({
            layout: layout, size: { w: 1000, h: 200 },
            lanes: [{ mode: "Default", title: "Mode Default", active: true, total: 1, top: 0, height: 160,
                      rest_top: 140, bindings: [pausedBinding("sP", "button 5", 40)] }],
            boxes: [], connections: []
        })
    }

    function box(id, kind, name, start, x, y, points) {
        return { id: id, kind: kind, name: name, line: "", lane: 0, binding: start,
                 place: { x: x, y: y }, origin: { x: 0, y: 0 }, placed: false,
                 keeps_running_while_paused: false, points: points }
    }

    // Two rows of one lane, as flow_layout places them (LEFT 24, COLUMN 200,
    // ROW 80): Button 1 -> Map to Keyboard -> Wait, the Wait box looping back
    // under the row (16 S79), and below it Button 3 -> Map to vJoy, whose
    // found words sit where that loop's note runs (the trial's picture).
    function loopUnderFound(withLoop) {
        var connections = [
            { id: "cb1", from: "sB", point: "", to: "k", order: 0, loop_back: false },
            { id: "cb2", from: "k", point: "out", to: "w", order: 0, loop_back: false },
            { id: "ca1", from: "sA", point: "", to: "m", order: 0, loop_back: false }
        ]
        if (withLoop)
            connections.push({ id: "loop", from: "w", point: "out", to: "k", order: 0, loop_back: true })
        var out = [{ name: "out", label: "", number_shown: false }]
        return JSON.stringify({
            layout: layout, size: { w: 1200, h: 400 },
            lanes: [{ mode: "Default", title: "Mode Default", active: true, total: 2, top: 0, height: 400,
                      rest_top: 300, bindings: [binding("sB", "button 1", 40), binding("sA", "button 3", 120)] }],
            boxes: [box("k", "map-to-keyboard", "Map to Keyboard", "sB", 624, 40, out),
                    box("w", "wait", "Wait", "sB", 824, 40, out),
                    box("m", "map-to-vjoy", "Map to vJoy", "sA", 624, 120, [])],
            connections: connections
        })
    }

    // Mode Default with Button 1; Mode Combat (inherits from Default) with the
    // inherited chip on its first row and its own Button 40 on the next, as
    // flow_layout places them (LANE_HEAD 40, ROW 80, LANE_GAP 24).
    function inheritedChart() {
        return JSON.stringify({
            layout: layout, size: { w: 784, h: 376 },
            lanes: [
                { mode: "Default", parent: "", title: "Mode Default", active: true, total: 1, top: 0,
                  height: 136, rest_top: 120, bindings: [binding("s0", "button 1", 40)] },
                { mode: "Combat", parent: "Default", title: "Mode Combat · inherits from Default",
                  active: false, total: 1, top: 160, height: 216, rest_top: 360, inherited_top: 200,
                  inherited: { text: "Button 1, Button 2, X Axis · inherited from Default",
                               sub: "they run Default's paths above" },
                  bindings: [binding("s1", "button 40", 280)] }
            ],
            boxes: [], connections: []
        })
    }

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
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

    // An item's rectangle in the window's pixels.
    function rectOf(item) {
        var a = item.mapToItem(win.contentItem, 0, 0)
        var b = item.mapToItem(win.contentItem, item.width, item.height)
        return { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }
    }

    function overlap(a, b) {
        var w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)
        var h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)
        return w > 0 && h > 0 ? w * h : 0
    }

    // The colours of the whole pixels inside `r`.
    function pixelsIn(img, r) {
        var out = []
        for (var y = Math.ceil(r.y); y < Math.floor(r.y + r.h); y++) {
            for (var x = Math.ceil(r.x); x < Math.floor(r.x + r.w); x++)
                out.push(String(img.pixel(x, y)))
        }
        return out
    }

    // ---- F3a: the found words stay readable (16 S105; picture 07) -------------

    // The trial: Button 3's "found: you pressed it" was drawn over Button 1's
    // "loops through the Wait box", both plain text, and neither could be read.
    // The words now sit on their own backing above the lane, so they look the
    // same whatever runs under them. Fails on the old code: the loop's note
    // and line showed through between the letters.
    function test_the_found_words_look_the_same_over_another_bindings_loop_note() {
        win.ed.chartJson = loopUnderFound(true)
        win.ed.foundJson = JSON.stringify({ device: "dev", control: "button 3", text: "found: you pressed it" })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:sA") !== null })
        wait(50)
        var words = find("flowBoxFound", find("flowFoundPath:sA"))
        verify(words.visible)
        compare(words.text, "found: you pressed it")
        var note = find("flowLoopNote", find("flowConnection:loop"))
        verify(note.visible)
        var under = overlap(rectOf(words), rectOf(note))
        verify(under > 40, "the loop's note runs under the found words (" + under + " px²): "
               + JSON.stringify(rectOf(words)) + " " + JSON.stringify(rectOf(note)))
        var over = pixelsIn(grabImage(win.contentItem), rectOf(words))
        verify(over.length > 0)

        // The same chart with no loop: the same found path, nothing under the words.
        win.ed.chartJson = loopUnderFound(false)
        wait(50)
        verify(find("flowConnection:loop") === null)
        words = find("flowBoxFound", find("flowFoundPath:sA"))
        verify(words.visible)
        var alone = pixelsIn(grabImage(win.contentItem), rectOf(words))
        compare(alone.length, over.length)
        var differ = 0
        for (var i = 0; i < over.length; i++) {
            if (over[i] !== alone[i])
                differ++
        }
        compare(differ, 0, differ + " of " + over.length + " pixels of the found words change with the loop's note under them")
    }

    // ---- F4: the inherited chip at chip zoom (16 S74, S102) -------------------

    // The trial: at 35% Combat's inherited chip kept 12 chart units, about 4 px
    // on screen. Its words now keep about 10 px on screen below 60%, as a box's
    // chip title does, and the chip is as wide as they need. Fails on the old
    // code: 12 x 0.35.
    function test_the_inherited_chip_is_readable_at_35_percent() {
        win.ed.chartJson = inheritedChart()
        win.ed.zoomPercent = 35
        verify(win.canvas.chips)
        var combat = find("flowLane:Combat")
        var chip = find("flowInheritedChip", combat)
        verify(chip.visible)
        var text = find("flowInheritedText", chip)
        verify(text.visible)
        compare(text.text, "Button 1, Button 2, X Axis · inherited from Default")
        var px = text.contentHeight * 0.35
        verify(px >= 8, "the inherited chip's words are " + px + " px on screen")
        verify(!text.truncated, "the whole of the inherited chip's words show")
        verify(!find("flowInheritedSub", chip).visible)
        // It stays on its own row, above the mode's own first binding.
        verify(chip.y + chip.height <= find("flowBox:s1", combat).y,
               "chip bottom " + (chip.y + chip.height) + ", next row " + find("flowBox:s1", combat).y)
    }

    // A guard on the fix: at every chip zoom the chip keeps one box's height on
    // its row, its words inside it; at 60% and above it is as before (12 px,
    // three boxes wide, the second line shown).
    function test_the_inherited_chip_keeps_its_row_at_every_zoom() {
        win.ed.chartJson = inheritedChart()
        var combat = find("flowLane:Combat")
        var zooms = [10, 20, 35, 59]
        for (var i = 0; i < zooms.length; i++) {
            win.ed.zoomPercent = zooms[i]
            var chip = find("flowInheritedChip", combat)
            var text = find("flowInheritedText", chip)
            verify(chip.y + chip.height <= find("flowBox:s1", combat).y, zooms[i] + "%: the chip reaches the next row")
            verify(text.contentHeight <= text.height + 0.5
                   && text.mapToItem(chip, 0, 0).y + text.height <= chip.height + 0.5,
                   zooms[i] + "%: words " + text.contentHeight + " high in a chip " + chip.height + " high")
            verify(chip.x + chip.width <= combat.width + 0.5, zooms[i] + "%: the chip runs past the lane")
        }
        win.ed.zoomPercent = 100
        chip = find("flowInheritedChip", combat)
        compare(find("flowInheritedText", chip).font.pixelSize, 12)
        compare(chip.width, layout.box.w * 3)
        verify(find("flowInheritedSub", chip).visible)
        compare(find("flowInheritedSub", chip).text, "they run Default's paths above")
    }

    // ---- the Pause gate (16 S75, S109; D-8) ------------------------------------

    // A one-path lane while paused draws its Pause gate as a gate of its own in
    // the column after Claim, titled "Pause", and no small chip under the last
    // gate; the reason "not run: paused" is the Pause gate's note, not the Mode
    // gate's (16 S109). Fails on the old code: `gates.pause` was a truth value
    // drawn as a chip (`flowGatePause`), and the reason sat on the Mode gate.
    function test_the_pause_gate_stands_in_its_own_column_and_holds_its_reason() {
        win.ed.paused = true
        win.ed.chartJson = pausedChart()
        var pause = find("flowGate:sP/pause")
        verify(pause !== null)
        compare(pause.x, 624)
        compare(pause.y, 40)
        compare(find("flowGateTitle", pause).text, "Pause")
        compare(find("flowGateText", pause).text, "paused")
        verify(find("flowGatePause") === null, "no chip under the last gate")
        verify(find("flowGate:sP/claim").x + find("flowGate:sP/claim").width <= pause.x)
        win.ed.running = true
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1, boxes: [{ id: "sP" }],
                                             gates: [{ start: "sP", gate: "pause", text: "not run: paused" }] })
        compare(find("flowGateNote", find("flowGate:sP/pause")).text, "not run: paused")
        compare(find("flowGateNote", find("flowGate:sP/mode")).text, "")
        verify(find("flowGateNote", find("flowGate:sP/pause")).visible)
        win.ed.lightsJson = ""
    }

    // At 35% the lane's gates fold into one chip over the three columns.
    function test_the_folded_chip_names_the_pause_gate_while_paused() {
        win.ed.paused = true
        win.ed.chartJson = pausedChart()
        win.ed.zoomPercent = 35
        var chip = find("flowGate:sP/folded")
        verify(chip !== null)
        compare(find("flowGateText", chip).text, "Mode · Claim · Pause")
        compare(chip.x, 224)
        compare(chip.width, 624 + 160 - 224)
    }
}
