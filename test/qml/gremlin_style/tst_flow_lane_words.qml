// SPDX-License-Identifier: GPL-3.0-only
//
// The live view's words on the chart that the trials found hard to read: the
// found words over another binding's loop note (PF7 F3a, 16 S105), a child
// mode's inherited chip at 35% (PF7 F4, 16 S74, S102), and (PF8 live-fix) a
// found frame's edges, the live words of a box or gate, a Pause gate and a
// loop's line, uprights and caption drawn over one another (16 S75, S79, S105,
// S108, S109), or cut at the chart's right edge. The charts are as the program
// sends them: chart_json's size is its last box's right edge (chart.rs
// size_json), a binding's "not run: ..." words are its Mode gate's
// (lights.rs). The live-view cases run at 100%, 60% and 35% zoom, with the
// runner's font and with a larger one, as Segoe UI's lines are taller; words
// are measured as painted (contentWidth, contentHeight), not by their items.
// Each case names, above it, how it fails on the code before its fix. Driven
// over a stand-in for the window's FlowEditor, as tst_flow_canvas.qml. Any QML
// warning fails the case.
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

    // chart_json's width as chart.rs size_json gives it: the right edge of the
    // rightmost control's box, gate or box.
    function widthOf(bindings, boxes) {
        var w = 0
        for (var i = 0; i < bindings.length; i++) {
            w = Math.max(w, bindings[i].place.x + layout.box.w)
            for (var g in bindings[i].gate_places)
                w = Math.max(w, bindings[i].gate_places[g].x + layout.box.w)
        }
        for (var k = 0; k < boxes.length; k++)
            w = Math.max(w, boxes[k].place.x + layout.box.w)
        return w
    }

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
        var bindings = [binding("sB", "button 1", 40), binding("sA", "button 3", top2)]
        return JSON.stringify({
            layout: layout, size: { w: widthOf(bindings, boxes), h: top2 + row + 16 },
            lanes: [{ mode: "Default", title: "Mode Default", active: true, total: 2, top: 0,
                      height: top2 + row + 16, rest_top: top2 + row, bindings: bindings }],
            boxes: boxes,
            connections: connections
        })
    }

    // The check's case (CHECK-LIVEFIX-2 blocker 1): Button 3 -> Mode -> Claim ->
    // Condition (624) -> Map to vJoy (824), one row, as flow_layout places it,
    // 984 across; `paused` draws the Pause gate under the Claim gate (16 S75,
    // flow_cull.js gatesOf()).
    function conditionRow(paused) {
        var b = binding("sA", "button 3", 40)
        b.gates.pause = !!paused
        var out = [{ name: "true", label: "true", number_shown: false },
                   { name: "false", label: "false", number_shown: false }]
        var boxes = [box("c", "condition", "Condition", "sA", 624, 40, out),
                     box("m", "map-to-vjoy", "Map to vJoy", "sA", 824, 40, [])]
        return JSON.stringify({
            layout: layout, size: { w: widthOf([b], boxes), h: 40 + row + 16 },
            lanes: [{ mode: "Default", title: "Mode Default", active: true, total: 1, top: 0,
                      height: 40 + row + 16, rest_top: 40 + row, bindings: [b] }],
            boxes: boxes,
            connections: [{ id: "c1", from: "sA", point: "", to: "c", order: 0, loop_back: false },
                          { id: "c2", from: "c", point: "true", to: "m", order: 0, loop_back: false }]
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
                               sub: "they run Default's paths above",
                               id: "inherited/Combat", place: { x: 24, y: 200 }, origin: { x: 0, y: 200 } },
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

    // An item's rectangle in `to`'s units.
    function rectIn(item, to) {
        var a = item.mapToItem(to, 0, 0)
        var b = item.mapToItem(to, item.width, item.height)
        return { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }
    }

    // An item's rectangle in the window's pixels.
    function rectOf(item) {
        return rectIn(item, win.contentItem)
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

    // The live words drawn in fixed places (16 S79, S108, S109, S75).
    readonly property var liveTexts: ["flowBoxNote", "flowLoopMark", "flowLoopNote", "flowGateNote",
                                      "flowGatePauseText"]

    // Sets the live words' font (a box's and a gate's words, the Pause gate's
    // and a loop's note at `px`, the loop's mark a fifth larger, as drawn); 0
    // leaves the runner's font.
    function growWords(px) {
        if (!px)
            return
        walkAll(win.contentItem, function(item) {
            if (["flowBoxNote", "flowLoopNote", "flowGateNote", "flowGatePauseText"].indexOf(item.objectName) >= 0)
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

    // A strip of a connection's line (16 S79) between two of its points, as
    // wide as the widest line, in `to`'s units (the window's pixels if none).
    function stripOf(c, a, b, to) {
        var h = Cull.LINE_W / 2
        var p = c.mapToItem(to || win.contentItem, Math.min(a.x, b.x) - h, Math.min(a.y, b.y) - h)
        var q = c.mapToItem(to || win.contentItem, Math.max(a.x, b.x) + h, Math.max(a.y, b.y) + h)
        return { x: p.x, y: p.y, w: q.x - p.x, h: q.y - p.y }
    }

    // A text's words as painted (its contentWidth and contentHeight where its
    // alignment puts them), in `to`'s units (the window's pixels if none).
    function paintedOf(t, to) {
        var dx = t.horizontalAlignment === Text.AlignHCenter ? (t.width - t.contentWidth) / 2 : 0
        var dy = t.verticalAlignment === Text.AlignVCenter ? (t.height - t.contentHeight) / 2 : 0
        var a = t.mapToItem(to || win.contentItem, dx, dy)
        var b = t.mapToItem(to || win.contentItem, dx + t.contentWidth, dy + t.contentHeight)
        return { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }
    }

    // Every part the live view draws lies inside the chart's scroll area (the
    // canvas's world, chartWidth by stackHeight, chart units), so the view
    // scrolls to all of it and nothing is cut at the chart's edge (16 S105,
    // S109): the live words as painted, a stop's frame, a Pause gate, the found
    // frame, its words and their backing, and a loop's uprights.
    function insideTheChart(where) {
        var world = find("flowCanvasWorld")
        var area = { x: 0, y: 0, w: win.canvas.chartWidth, h: win.canvas.stackHeight }
        compare(find("flowCanvasView").contentWidth, area.w * win.canvas.zoom,
                where + ": the view scrolls as far as the chart")
        var frames = ["flowBoxNoteFrame", "flowGatePause", "flowFoundOutline", "flowBoxFoundBacking"]
        var seen = 0
        walkAll(win.contentItem, function(item) {
            var name = item.objectName
            if (!item.visible)
                return
            var parts = []
            if ((liveTexts.indexOf(name) >= 0 || name === "flowBoxFound") && item.text !== "")
                parts.push(paintedOf(item, world))
            else if (frames.indexOf(name) >= 0)
                parts.push(rectIn(item, world))
            else if (name.indexOf("flowConnection:") === 0 && item.loopBack && item.pts.length === 6)
                parts.push(stripOf(item, item.pts[1], item.pts[2], world), stripOf(item, item.pts[3], item.pts[4], world))
            for (var i = 0; i < parts.length; i++) {
                seen++
                verify(within(parts[i], area), where + ": " + name + " " + JSON.stringify(parts[i])
                       + " is outside the chart's scroll area " + JSON.stringify(area))
            }
        })
        verify(seen >= 3, where + ": parts found: " + seen)
    }

    function union(a, b) {
        var x = Math.min(a.x, b.x), y = Math.min(a.y, b.y)
        return { x: x, y: y, w: Math.max(a.x + a.w, b.x + b.w) - x, h: Math.max(a.y + a.h, b.y + b.h) - y }
    }

    // Every label the live view draws (16 S75, S79, S105, S108, S109): a loop's
    // run under its row, its uprights, its mark and its note; the live words of
    // a box (framed where a press stopped, else plain) or a gate; a Pause gate;
    // the found words' backing; and a connection's run down to another row,
    // which crosses the band between two columns. Words count as far as their
    // item or their painted words reach. Rectangles in window pixels, with a
    // name for the message and, for a loop's parts, the loop.
    function labels() {
        var out = []
        var frames = ["flowBoxNoteFrame", "flowBoxFoundBacking", "flowGatePause"]
        walkAll(win.contentItem, function(item) {
            var name = item.objectName
            if (!item.visible || (item.width <= 0 && name.indexOf("flowConnection:") !== 0))
                return
            if (frames.indexOf(name) >= 0)
                out.push({ name: name, r: rectOf(item) })
            if ((name === "flowLoopNote" || name === "flowLoopMark") && item.text !== "")
                out.push({ name: name, r: union(rectOf(item), paintedOf(item)), loop: item.parent.connectionId })
            if (name === "flowGateNote" && item.text !== "")
                out.push({ name: name, r: union(rectOf(item), paintedOf(item)) })
            // A box's plain note (a count) has no frame; a stop's note sits in its frame.
            if (name === "flowBoxNote" && item.text !== ""
                    && !item.parent.children.some(function(c) {
                        return c.objectName === "flowBoxNoteFrame" && c.visible }))
                out.push({ name: name, r: union(rectOf(item), paintedOf(item)) })
            if (name.indexOf("flowConnection:") === 0 && item.loopBack && item.pts.length === 6) {
                var p = item.pts
                out.push({ name: "flowLoopLine", r: stripOf(item, p[2], p[3]), loop: item.connectionId })
                out.push({ name: "flowLoopUpright", r: stripOf(item, p[1], p[2]), loop: item.connectionId })
                out.push({ name: "flowLoopUpright", r: stripOf(item, p[3], p[4]), loop: item.connectionId })
            }
            if (name.indexOf("flowConnection:") === 0 && !item.loopBack && item.pts.length === 4)
                out.push({ name: "flowLineDown", r: stripOf(item, item.pts[1], item.pts[2]) })
        })
        return out
    }

    // A loop's run, uprights, mark and note are drawn together: one label.
    function oneLabel(a, b) {
        return !!a.loop && a.loop === b.loop
    }

    // `least`: how many labels the case draws at least (3 if not given).
    function noOverlappingLabels(where, least) {
        var all = labels()
        verify(all.length >= (least || 3), where + ": labels found: " + all.length)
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

    // A loop's uprights run from its boxes, inside a found frame, to its run
    // under the row, outside it: lines that cross the frame's bottom edge
    // (PF8-LF-2), not labels on it.
    function noLabelOnTheEdges(outline, where) {
        var all = labels().filter(function(l) { return l.name !== "flowLoopUpright" })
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

    // The found frame's inside, in window pixels.
    function insideOf(outline) {
        var r = rectOf(outline)
        var t = outline.border.width * win.canvas.zoom
        return { x: r.x + t, y: r.y + t, w: r.w - 2 * t, h: r.h - 2 * t }
    }

    function within(a, b) {
        return a.x >= b.x - 0.5 && a.y >= b.y - 0.5 && a.x + a.w <= b.x + b.w + 0.5 && a.y + a.h <= b.y + b.h + 0.5
    }

    // A Condition's stop words for three held buttons (about 600 units in
    // Segoe UI, 400 in the runner's font): longer than two columns, as the
    // check's case needs.
    readonly property string longStop: "stopped here: TWCS Throttle Button 3, TWCS Throttle Button 4 and T.16000M Button 12 aren't all held (nothing on false)"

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

    // The check's case (CHECK-LIVEFIX-2 blocker 1): the Condition at 624 stops
    // with long words, which run on under Map to vJoy and past it (never cut,
    // 16 S109); Button 3 found. The frame's right side reaches past the words.
    // Fails on 9087b1275: the frame's right edge is 16 past Map to vJoy, and
    // runs through the stop words at every zoom and font; on 2d399b35d the
    // words run past the chart's right edge at 100%.
    function test_long_stop_words_stay_inside_the_found_frame() {
        // A view narrower than the chart (984 across), as the editor often is.
        win.width = 900
        win.ed.chartJson = conditionRow(false)
        win.ed.running = true
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1, boxes: [{ id: "c", stop: longStop }] })
        showFound("button 3", "found: you pressed it")
        atEveryZoomAndFont(function(where) {
            var frame = find("flowBoxNoteFrame", find("flowBox:c"))
            var note = find("flowBoxNote", find("flowBox:c"))
            compare(note.text, longStop)
            insideTheChart(where)
            var box = find("flowBox:m")
            verify(rectOf(frame).x + rectOf(frame).w > rectOf(box).x + rectOf(box).w,
                   where + ": the case is the check's: the words " + JSON.stringify(rectOf(frame))
                   + " run past Map to vJoy " + JSON.stringify(rectOf(box)))
            var outline = find("flowFoundOutline", find("flowFoundPath:sA"))
            verify(within(rectOf(frame), insideOf(outline)), where + ": the stop words " + JSON.stringify(rectOf(frame))
                   + " are not inside the found frame " + JSON.stringify(insideOf(outline)))
            noLabelOnTheEdges(outline, where)
            noOverlappingLabels(where, 2)
        })
    }

    // A Wait box's loop (16 S79) whose Wait box stops with long words: the
    // loop's right upright moves out past them, and the chart reaches past
    // it, in a view narrower than the chart (984 across). Fails on
    // 9087b1275: the upright runs 14 past the Wait box, through its stop
    // words; on 2d399b35d the moved upright is past the chart's right edge.
    function test_a_loops_uprights_keep_clear_of_the_live_words() {
        win.width = 900
        win.ed.chartJson = loopUnderFound(true, false)
        win.ed.running = true
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1, boxes: [{ id: "w", stop: longStop }] })
        wait(50)
        atEveryZoomAndFont(function(where) {
            verify(find("flowBoxNoteFrame", find("flowBox:w")).visible, where)
            var loop = find("flowConnection:loop")
            verify(loop.pts[1].x > JSON.parse(win.ed.chartJson).size.w, where + ": the upright at "
                   + loop.pts[1].x + " is not past the chart's last box")
            insideTheChart(where)
            noOverlappingLabels(where)
        })
        // When the words go, the loop runs beside its boxes again.
        win.ed.lightsJson = ""
        win.ed.running = false
        wait(50)
        var loop = find("flowConnection:loop")
        compare(loop.pts[1].x, 824 + layout.box.w + Cull.loopSide(layout))
    }

    // While paused (16 S75, S109), Button 3's binding didn't run: lights_json
    // gives "not run: paused" to its Mode gate (lights.rs), the Pause gate is
    // under its Claim gate (gatesOf()), and the words follow the Pause gate,
    // one line in the band, as long as the words; Button 3 found. Fails on
    // 9087b1275: the Pause gate hangs 16 to 34 below the row, across the found
    // frame's bottom edge; on 2d399b35d the words stay on the Mode gate.
    function test_the_gate_words_and_the_pause_gate_keep_to_the_band() {
        win.ed.chartJson = conditionRow(true)
        win.ed.running = true
        win.ed.paused = true
        var words = "not run: paused"
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1,
                                             gates: [{ start: "sA", gate: "mode", text: words }] })
        showFound("button 3", "found: you pressed it")
        verify(find("flowGatePause", find("flowGate:sA/claim")).visible)
        compare(find("flowGateNote", find("flowGate:sA/claim")).text, words)
        verify(!find("flowGateNote", find("flowGate:sA/mode")).visible, "the Mode gate keeps the words too")
        atEveryZoomAndFont(function(where) {
            var outline = find("flowFoundOutline", find("flowFoundPath:sA"))
            var gate = win.canvas.chips ? find("flowGate:sA/folded") : find("flowGate:sA/claim")
            var note = find("flowGateNote", gate)
            verify(note.visible, where)
            var pause = paintedOf(find("flowGatePauseText", gate))
            verify(paintedOf(note).x > pause.x + pause.w, where + ": the words do not follow the Pause gate")
            verify(within(paintedOf(note), insideOf(outline)), where + ": the gate's words "
                   + JSON.stringify(paintedOf(note)) + " are not inside the found frame " + JSON.stringify(insideOf(outline)))
            insideTheChart(where)
            noLabelOnTheEdges(outline, where)
            noOverlappingLabels(where, 2)
        })
    }

    // Long gate words while paused (CHECK-LIVEFIX-3 should-fix 1): words longer
    // than the Mode gate's room before the Claim gate, where the Pause gate is.
    // They follow the Pause gate, so the two never meet. Fails on 2d399b35d: at
    // 100% and 60% the Mode gate's words run under the Pause gate.
    readonly property string longNotRun: "not run: left out (Map to Keyboard, Wait, Map to vJoy, Response Curve)"

    function test_long_mode_gate_words_keep_clear_of_the_pause_gate() {
        win.ed.chartJson = conditionRow(true)
        win.ed.running = true
        win.ed.paused = true
        win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1,
                                             gates: [{ start: "sA", gate: "mode", text: longNotRun }] })
        wait(50)
        atEveryZoomAndFont(function(where) {
            var note = null
            walkAll(win.contentItem, function(item) {
                if (item.objectName === "flowGateNote" && item.visible && item.text !== "")
                    note = item
            })
            verify(note !== null, where + ": no gate words drawn")
            compare(note.text, longNotRun)
            // The case is the check's: the words are longer than the Mode gate's
            // room before the Claim gate.
            verify(note.contentWidth > 200, where + ": the words are " + note.contentWidth + " across")
            var gate = win.canvas.chips ? find("flowGate:sA/folded") : find("flowGate:sA/claim")
            verify(find("flowGatePause", gate).visible, where + ": no Pause gate")
            noOverlappingLabels(where, 2)
            verify(note.parent === gate, where + ": the words are not on the gate that carries the Pause gate")
            insideTheChart(where)
        })
    }

    // Nothing is cut at the chart's right edge (16 S105, S109; CHECK-LIVEFIX-3
    // should-fix 2), in a view narrower than the chart: the check's case, the
    // Condition's long stop words, the found frame grown round them and the
    // found words beside it, past Map to vJoy, the chart's last box (984
    // across); and a Wait box's long stop words with its loop's upright moved
    // past them. The chart scrolls far enough to show them whole. Fails on
    // 2d399b35d: at 100% the chart is 984 across and the words end past it.
    function test_nothing_is_cut_at_the_charts_right_edge() {
        win.width = 900
        var cases = [{ json: conditionRow(false), box: "c", found: "button 3", start: "sA" },
                     { json: loopUnderFound(true, false), box: "w", found: "button 1", start: "sB" }]
        for (var c = 0; c < cases.length; c++) {
            var one = cases[c]
            win.ed.chartJson = one.json
            win.ed.running = true
            win.ed.lightsJson = JSON.stringify({ event: "press", at_ms: 1, boxes: [{ id: one.box, stop: longStop }] })
            showFound(one.found, "found: you pressed it")
            verify(find("flowCanvasView").width < JSON.parse(one.json).size.w, "the view is narrower than the chart")
            atEveryZoomAndFont(function(where) {
                where = "chart " + c + ", " + where
                var view = find("flowCanvasView")
                var note = find("flowBoxNote", find("flowBox:" + one.box))
                var words = paintedOf(note, find("flowCanvasWorld"))
                verify(words.x + words.w > JSON.parse(one.json).size.w, where + ": the case is the check's: the words "
                       + JSON.stringify(words) + " end inside the chart's last box")
                insideTheChart(where)
                // Scrolled to its right end, the view shows the words whole.
                view.contentX = Math.max(0, view.contentWidth - view.width)
                wait(20)
                var v = rectOf(view)
                var shown = [paintedOf(find("flowBoxNote", find("flowBox:" + one.box))),
                             rectOf(find("flowBoxFoundBacking", find("flowFoundPath:" + one.start)))]
                for (var i = 0; i < shown.length; i++)
                    verify(shown[i].x + shown[i].w <= v.x + v.w + 0.5, where + ": scrolled to the right end, "
                           + JSON.stringify(shown[i]) + " runs past the view " + JSON.stringify(v))
                view.contentX = 0
                wait(20)
            })
        }
    }

    // The guard (16 S75, S79, S108, S109): every live word fits its fixed
    // place as painted (contentHeight within its item's height, its item in
    // the band), lies inside the chart's scroll area, and a found binding's
    // words are painted inside its frame, whatever the font and zoom, so
    // flow_cull.js's band is where they are. Fails on 9087b1275: a gate's
    // words have no fixed place (they wrap and hang below the band), and long
    // stop words run past the frame; on 2d399b35d the stop words run past
    // the chart's right edge at 100%.
    function test_every_live_word_fits_its_place_whatever_the_font() {
        var charts = [{ json: loopUnderFound(true, true), found: "button 3", start: "sA",
                        lights: { event: "press", at_ms: 1,
                                  boxes: [{ id: "k", stop: "stopped here: Button 1 isn't held (nothing on false)" },
                                          { id: "m2", count: "×2" }],
                                  gates: [{ start: "sB", gate: "mode", text: "not run: another mode" }] } },
                      { json: conditionRow(true), found: "button 3", start: "sA", paused: true,
                        lights: { event: "press", at_ms: 1, boxes: [{ id: "c", count: "×3", stop: longStop }],
                                  gates: [{ start: "sA", gate: "mode", text: "not run: paused" }] } }]
        var sizes = [0, 13, 20]
        // A view narrower than the charts (984 across), as the editor often is.
        win.width = 900
        for (var c = 0; c < charts.length; c++) {
            win.ed.chartJson = charts[c].json
            win.ed.running = true
            win.ed.paused = !!charts[c].paused
            win.ed.lightsJson = JSON.stringify(charts[c].lights)
            showFound(charts[c].found, "found: you pressed it")
            for (var z = 0; z < zooms.length; z++) {
                for (var f = 0; f < sizes.length; f++) {
                    win.ed.zoomPercent = zooms[z]
                    wait(50)
                    growWords(sizes[f])
                    wait(50)
                    var where = "chart " + c + ", " + zooms[z] + "%, " + (sizes[f] ? sizes[f] + " px" : "the runner's font")
                    var outline = find("flowFoundOutline", find("flowFoundPath:" + charts[c].start))
                    var seen = 0
                    walkAll(win.contentItem, function(item) {
                        if (liveTexts.indexOf(item.objectName) < 0 || !item.visible || item.text === "")
                            return
                        seen++
                        var name = where + ": " + item.objectName + " \"" + item.text + "\""
                        verify(item.contentHeight <= item.height + 0.5, name + " is " + item.contentHeight
                               + " high in a place " + item.height + " high")
                        if (item.objectName === "flowLoopMark" || item.objectName === "flowLoopNote")
                            return
                        // Box and gate words: inside the band under their row (a
                        // folded gate chip is drawn lower in its row).
                        var owner = item.objectName === "flowGatePauseText" ? item.parent.parent : item.parent
                        var band = owner.rowOffset !== undefined ? owner.layout.box.h - owner.rowOffset : owner.height
                        var bottom = item.mapToItem(owner, 0, item.height).y - band
                        verify(bottom <= Cull.NOTE_BAND + 0.01, name + " ends " + bottom + " below its row, past the band of "
                               + Cull.NOTE_BAND)
                        // The found binding's words: painted inside its frame.
                        var key = owner.objectName
                        if (key.indexOf(":" + charts[c].start + "/") >= 0 || key === "flowBox:" + charts[c].start
                                || (owner.node && owner.node.box && owner.node.box.binding === charts[c].start))
                            verify(within(paintedOf(item), insideOf(outline)), name + " " + JSON.stringify(paintedOf(item))
                                   + " is not painted inside the found frame " + JSON.stringify(insideOf(outline)))
                    })
                    verify(seen >= 3, where + ": live words found: " + seen)
                    // Nothing cut: every word inside the chart's scroll area.
                    insideTheChart(where)
                }
            }
            win.ed.zoomPercent = 100
        }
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
