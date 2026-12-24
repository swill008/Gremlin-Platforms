// SPDX-License-Identifier: GPL-3.0-only
//
// The live view's words on the chart that the trials found hard to read: the
// found words over another binding's loop note (PF7 F3a, 16 S105), a child
// mode's inherited chip at 35% (PF7 F4, 16 S74, S102), and (PF8 live-fix) a
// found frame's edge, a box's live words and a loop's line and caption drawn
// over one another (16 S79, S105, S108, S109). The live-view cases run at
// 100%, 60% and 35% zoom, with the runner's font and with a larger one, as
// Segoe UI's lines are taller. Each case names, above it, how it fails on the
// code before its fix. Driven over a stand-in for the window's FlowEditor, as
// tst_flow_canvas.qml. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_cull.js" as Cull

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
                          claim: { text: "claimed: T.16000M", state: "active" }, pause: false },
                 gate_places: { mode: { x: 224, y: top }, claim: { x: 424, y: top } } }
    }

    function box(id, kind, name, start, x, y, points) {
        return { id: id, kind: kind, name: name, line: "", lane: 0, binding: start,
                 place: { x: x, y: y }, origin: { x: 0, y: 0 }, placed: false,
                 keeps_running_while_paused: false, points: points }
    }

    // flow_layout's row pitch (ROW: the box height and the band under a row).
    readonly property int row: layout.box.h + Cull.UNDER_ROW

    // Two rows of one lane, as flow_layout places them (LEFT 24, COLUMN 200,
    // ROW): Button 1 -> Map to Keyboard -> Wait, the Wait box looping back
    // under the row (16 S79), and below it Button 3 -> Map to vJoy, whose
    // found words sat where that loop's note runs (the trial's picture). With
    // `farBox`, Button 3 goes on to a second box at x 824, under the loop's
    // caption, so its found frame's top runs under it (CHECK-LIVEFIX).
    function loopUnderFound(withLoop, farBox) {
        var top2 = 40 + row
        var connections = [
            { id: "cb1", from: "sB", point: "", to: "k", order: 0, loop_back: false },
            { id: "cb2", from: "k", point: "out", to: "w", order: 0, loop_back: false },
            { id: "ca1", from: "sA", point: "", to: "m", order: 0, loop_back: false }
        ]
        if (withLoop)
            connections.push({ id: "loop", from: "w", point: "out", to: "k", order: 0, loop_back: true })
        var out = [{ name: "out", label: "", number_shown: false }]
        var boxes = [box("k", "map-to-keyboard", "Map to Keyboard", "sB", 624, 40, out),
                     box("w", "wait", "Wait", "sB", 824, 40, out),
                     box("m", "map-to-vjoy", "Map to vJoy", "sA", 624, top2, farBox ? out : [])]
        if (farBox) {
            boxes.push(box("m2", "map-to-vjoy", "Map to vJoy", "sA", 824, top2, []))
            connections.push({ id: "ca2", from: "m", point: "out", to: "m2", order: 0, loop_back: false })
        }
        return JSON.stringify({
            layout: layout, size: { w: 1200, h: top2 + row + 16 },
            lanes: [{ mode: "Default", title: "Mode Default", active: true, total: 2, top: 0,
                      height: top2 + row + 16, rest_top: top2 + row,
                      bindings: [binding("sB", "button 1", 40), binding("sA", "button 3", top2)] }],
            boxes: boxes,
            connections: connections
        })
    }

    // Mode Default with Button 1; Mode Combat (inherits from Default) with the
    // inherited chip on its first row and its own Button 40 on the next, as
    // flow_layout places them (LANE_HEAD 40, LANE_GAP 24), rows 80 apart: the
    // chip's cases need no more room under a row than that.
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
    // The words sit on their own backing level with the row's boxes, where no
    // other label is (PF8 live-fix); they look the same whatever runs near them.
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
        compare(under, 0, "the loop's note runs under the found words: "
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

    // ---- PF8: no live-view label over another label or a frame edge ------------

    // The zooms and fonts every live-view case runs at: 0 is the runner's own
    // font; 13 px words are taller than Segoe UI's 10 px lines, as the
    // program draws them.
    readonly property var zooms: [100, 60, 35]
    readonly property var fonts: [0, 13]

    function walkAll(item, fn) {
        fn(item)
        for (var i = 0; i < item.children.length; i++)
            walkAll(item.children[i], fn)
    }

    // Sets the live words' font (a box's words and a loop's note at `px`, the
    // loop's mark a fifth larger, as drawn); 0 leaves the runner's font.
    function growWords(px) {
        if (!px)
            return
        walkAll(win.contentItem, function(item) {
            if (item.objectName === "flowBoxNote" || item.objectName === "flowLoopNote")
                item.font.pixelSize = px
            else if (item.objectName === "flowLoopMark")
                item.font.pixelSize = Math.round(px * 1.2)
        })
    }

    // Runs `check(where)` at every zoom and font, the live view drawn afresh at
    // each zoom and the font set after it.
    function atEveryZoomAndFont(check) {
        for (var z = 0; z < zooms.length; z++) {
            for (var f = 0; f < fonts.length; f++) {
                win.ed.zoomPercent = zooms[z]
                wait(50)
                growWords(fonts[f])
                wait(50)
                var where = zooms[z] + "%, " + (fonts[f] ? fonts[f] + " px words" : "the runner's font")
                walkAll(win.contentItem, function(item) {
                    if (fonts[f] && item.objectName === "flowBoxNote" && item.visible)
                        compare(item.font.pixelSize, fonts[f], where + ": the larger font was not set")
                })
                check(where)
            }
        }
        win.ed.zoomPercent = 100
    }

    // A loop's line under its row (16 S79): the run under the boxes, from the
    // connection's points, as a strip as wide as the line, in window pixels.
    function loopLineOf(c) {
        var p = c.pts
        var a = c.mapToItem(win.contentItem, Math.min(p[2].x, p[3].x), p[2].y - 1)
        var b = c.mapToItem(win.contentItem, Math.max(p[2].x, p[3].x), p[2].y + 1)
        return { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }
    }

    // Every label the live view draws (16 S79, S105, S108, S109): a loop's line
    // under its row, its mark and its note, a box's live words (framed where a
    // press stopped, else plain) and the found words' backing. Rectangles in
    // window pixels, with a name for the message.
    function labels() {
        var out = []
        var names = ["flowLoopNote", "flowLoopMark", "flowBoxNoteFrame", "flowBoxFoundBacking"]
        walkAll(win.contentItem, function(item) {
            if (names.indexOf(item.objectName) >= 0 && item.visible && item.width > 0)
                out.push({ name: item.objectName, r: rectOf(item) })
            // A box's plain note (a count) has no frame; a stop's note sits in its frame.
            if (item.objectName === "flowBoxNote" && item.visible && item.text !== ""
                    && !item.parent.children.some(function(c) {
                        return c.objectName === "flowBoxNoteFrame" && c.visible }))
                out.push({ name: "flowBoxNote", r: rectOf(item) })
            if (item.objectName.indexOf("flowConnection:") === 0 && item.loopBack && item.pts.length >= 4)
                out.push({ name: "flowLoopLine", r: loopLineOf(item) })
        })
        return out
    }

    // A loop's mark and note sit side by side under its line: one label.
    function oneLabel(a, b) {
        var pair = [a.name, b.name].sort().join(" ")
        return pair === "flowLoopMark flowLoopNote"
    }

    function noOverlappingLabels(where) {
        var all = labels()
        verify(all.length >= 3, where + ": labels found: " + all.length)
        for (var i = 0; i < all.length; i++) {
            for (var j = i + 1; j < all.length; j++) {
                if (oneLabel(all[i], all[j]))
                    continue
                compare(overlap(all[i].r, all[j].r), 0, where + ": " + all[i].name + " " + JSON.stringify(all[i].r)
                        + " is over " + all[j].name + " " + JSON.stringify(all[j].r))
            }
        }
    }

    // The found frame's border, as four strips in window pixels: a label may sit
    // inside the frame or outside it, never on its edge.
    function edgesOf(outline) {
        var r = rectOf(outline)
        var t = Math.max(2, outline.border.width * win.canvas.zoom)
        return [{ x: r.x, y: r.y, w: r.w, h: t }, { x: r.x, y: r.y + r.h - t, w: r.w, h: t },
                { x: r.x, y: r.y, w: t, h: r.h }, { x: r.x + r.w - t, y: r.y, w: t, h: r.h }]
    }

    function noLabelOnTheEdges(outline, where) {
        var all = labels()
        var edges = edgesOf(outline)
        for (var i = 0; i < all.length; i++) {
            for (var e = 0; e < edges.length; e++)
                compare(overlap(all[i].r, edges[e]), 0, where + ": " + all[i].name + " " + JSON.stringify(all[i].r)
                        + " is on the found frame's edge " + JSON.stringify(edges[e]))
        }
    }

    function showFound(control, text) {
        win.ed.foundJson = JSON.stringify({ device: "dev", control: control, text: text })
        win.ed.found()
        tryVerify(function() { return find("flowFoundPath:" + (control === "button 1" ? "sB" : "sA")) !== null })
        wait(50)
    }

    // Button 1's Map to Keyboard stopped the press ("current mode isn't Combat"),
    // Button 1 found: the frame round the row's path used to end at the stop
    // words, its green line drawn through them (trial 3, P05b), and the row's
    // loop ran through them too. Fails on f241b77f9: at 60% and 35%, and with
    // the larger font at 100%, the frame's bottom edge crosses the stop words'
    // frame; the loop's line crosses it at every zoom.
    function test_the_found_frame_does_not_cross_the_stop_words() {
        win.ed.chartJson = loopUnderFound(true, false)
        win.ed.running = true
        var words = "stopped here: current mode isn't Combat (nothing on false)"
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1, boxes: [{ id: "k", stop: words }] })
        showFound("button 1", "found: you pressed it")
        atEveryZoomAndFont(function(where) {
            var frame = find("flowBoxNoteFrame", find("flowBox:k"))
            verify(frame.visible, where)
            var outline = find("flowFoundOutline", find("flowFoundPath:sB"))
            var inside = rectOf(frame)
            var edges = edgesOf(outline)
            for (var e = 0; e < edges.length; e++)
                compare(overlap(inside, edges[e]), 0, where + ": the stop words' frame " + JSON.stringify(inside)
                        + " is on the found frame's edge " + JSON.stringify(edges[e]))
            // Inside the frame, not merely clear of its edges.
            var out = rectOf(outline)
            verify(inside.y + inside.h < out.y + out.h, where + ": the stop words end below the found frame")
            noLabelOnTheEdges(outline, where)
            noOverlappingLabels(where)
        })
    }

    // Button 3 found, under Button 1's loop: the found words, the loop's line,
    // mark and note and the row's frame keep apart (trial 3, P05b-d). Fails on
    // f241b77f9: the loop's line runs through Button 1's stop words at every
    // zoom (the found words' backing sat over the loop's note on b4eef1928).
    function test_the_found_words_and_the_loops_note_keep_apart() {
        win.ed.chartJson = loopUnderFound(true, false)
        win.ed.running = true
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1,
                                             boxes: [{ id: "k", stop: "stopped here: Button 1 isn't held (nothing on false)" },
                                                     { id: "m", count: "×3" }] })
        showFound("button 3", "found: you pressed it")
        verify(find("flowLoopNote", find("flowConnection:loop")).visible)
        atEveryZoomAndFont(function(where) {
            noLabelOnTheEdges(find("flowFoundOutline", find("flowFoundPath:sA")), where)
            noOverlappingLabels(where)
        })
    }

    // The check's case (CHECK-LIVEFIX should-fix 2): Button 3 goes on to a box
    // at x 824, under Button 1's loop caption, and is found: its frame's top
    // runs under "loops through the Wait box". Fails on f241b77f9: the caption
    // hangs 15 to 30 below Button 1's row, the frame's top is 20 below it.
    function test_a_loops_caption_keeps_clear_of_the_next_rows_found_frame() {
        win.ed.chartJson = loopUnderFound(true, true)
        win.ed.running = true
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1, boxes: [{ id: "m2", count: "×2" }] })
        showFound("button 3", "found: you pressed it")
        var outline = find("flowFoundOutline", find("flowFoundPath:sA"))
        var note = find("flowLoopNote", find("flowConnection:loop"))
        verify(note.visible)
        // The case is the one the check drew: the caption is over the frame's width.
        var r = rectOf(note), o = rectOf(outline)
        verify(r.x < o.x + o.w && r.x + r.w > o.x, "the loop's note " + JSON.stringify(r)
               + " is not over Button 3's frame " + JSON.stringify(o))
        atEveryZoomAndFont(function(where) {
            noLabelOnTheEdges(find("flowFoundOutline", find("flowFoundPath:sA")), where)
            noOverlappingLabels(where)
        })
    }

    // The guard (16 S108, S109): a box's live words end at most NOTE_BAND below
    // it, whatever the font, so flow_cull.js's band is where they are. Fails on
    // f241b77f9 with the larger font: the frame grows with its words.
    function test_a_boxs_words_stay_in_their_band_whatever_the_font() {
        win.ed.chartJson = loopUnderFound(true, true)
        win.ed.running = true
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1,
                                             boxes: [{ id: "k", stop: "stopped here: Button 1 isn't held (nothing on false)" },
                                                     { id: "m2", count: "×2" }] })
        wait(50)
        var sizes = [0, 13, 20]
        for (var z = 0; z < zooms.length; z++) {
            for (var f = 0; f < sizes.length; f++) {
                win.ed.zoomPercent = zooms[z]
                wait(50)
                growWords(sizes[f])
                wait(50)
                var where = zooms[z] + "%, " + (sizes[f] ? sizes[f] + " px" : "the runner's font")
                var ids = ["k", "m2"]
                for (var i = 0; i < ids.length; i++) {
                    var b = find("flowBox:" + ids[i])
                    var words = ids[i] === "k" ? find("flowBoxNoteFrame", b) : find("flowBoxNote", b)
                    verify(words.visible, where + ": " + ids[i])
                    var bottom = words.mapToItem(b, 0, words.height).y - b.height
                    verify(bottom <= Cull.NOTE_BAND + 0.01, where + ": " + ids[i] + "'s words end " + bottom
                           + " below it, past the band of " + Cull.NOTE_BAND)
                }
            }
        }
        win.ed.zoomPercent = 100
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
}
