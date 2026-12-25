// SPDX-License-Identifier: GPL-3.0-only
//
// The live view's words on the chart that the trials found hard to read: a child
// mode's inherited chip at 35% (PF7 F4, 16 S74, S102), and (PF8 live-fix) a
// found frame's edges, the live words of a box or gate, a Pause gate and a
// loop's line, uprights and caption drawn over one another (16 S75, S79, S105,
// S108, S109), or cut at the chart's right edge. The charts are as the program
// sends them: chart_json's bounds end at its last box's right edge (chart.rs
// bounds_of), a binding's "not run: ..." words are its Mode gate's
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

    // `tag`: the mode tag chart_json gives with two or more modes ("" for one).
    function binding(start, control, top, mode, tag) {
        return { mode: mode || 0, tag: tag || "", start: start, n: 0, placed: false,
                 control: { device: "dev", device_name: "T.16000M", control: control,
                            label: control.charAt(0).toUpperCase() + control.slice(1) },
                 place: { x: 24, y: top },
                 gates: { mode: { text: "active", state: "active" },
                          claim: { text: "claimed: T.16000M", state: "active" } },
                 gate_places: { mode: { x: 224, y: top }, claim: { x: 424, y: top } },
                 gates_fold: true }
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
            layout: layout, bounds: { x: 0, y: 0, w: 1000, h: 200 },
            modes: [{ mode: "Default", parent: "" }], bindings: [pausedBinding("sP", "button 5", 40)], central: [],
            boxes: [], leaders: []
        })
    }

    function box(id, kind, name, start, x, y, points) {
        return { id: id, kind: kind, name: name, line: "", mode: 0, binding: start,
                 place: { x: x, y: y }, placed: false,
                 keeps_running_while_paused: false, points: points }
    }

    // flow_layout's row pitch (ROW: the box height and the band under a row).
    readonly property int row: layout.box.h + Cull.UNDER_ROW

    // chart_json's width as chart.rs bounds_of gives it: the right edge of the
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

    // Two rows of one mode, as flow_layout places them (LEFT 24, COLUMN 200,
    // ROW): Button 1 -> Map to Keyboard -> Wait, the Wait box looping back
    // under the row (16 S79), and below it Button 3 -> Map to vJoy, whose
    // found frame runs where that loop's note runs (the trial's picture). With
    // `farBox`, Button 3 goes on to a second box at x 824, under the loop's
    // caption, so its found frame's top runs under it (CHECK-LIVEFIX). `tag`:
    // each control box's mode tag, as with two or more modes (16 S69).
    function loopUnderFound(withLoop, farBox, tag) {
        var top2 = 40 + row
        var connections = [
            { id: "cb1", from: { box: "sB", point: "" }, to: { box: "k" }, loose: false, order: 0, loop_back: false },
            { id: "cb2", from: { box: "k", point: "out" }, to: { box: "w" }, loose: false, order: 0, loop_back: false },
            { id: "ca1", from: { box: "sA", point: "" }, to: { box: "m" }, loose: false, order: 0, loop_back: false }
        ]
        if (withLoop)
            connections.push({ id: "loop", from: { box: "w", point: "out" }, to: { box: "k" }, loose: false, order: 0, loop_back: true })
        var out = [{ name: "out", label: "", number_shown: false }]
        var boxes = [box("k", "map-to-keyboard", "Map to Keyboard", "sB", 624, 40, out),
                     box("w", "wait", "Wait", "sB", 824, 40, out),
                     box("m", "map-to-vjoy", "Map to vJoy", "sA", 624, top2, farBox ? out : [])]
        if (farBox) {
            boxes.push(box("m2", "map-to-vjoy", "Map to vJoy", "sA", 824, top2, []))
            connections.push({ id: "ca2", from: { box: "m", point: "out" }, to: { box: "m2" }, loose: false, order: 0, loop_back: false })
        }
        var bindings = [binding("sB", "button 1", 40, 0, tag), binding("sA", "button 3", top2, 0, tag)]
        return JSON.stringify({
            layout: layout, bounds: { x: 0, y: 0, w: widthOf(bindings, boxes), h: top2 + row + 16 },
            modes: [{ mode: "Default", parent: "" }], bindings: bindings, central: [],
            boxes: boxes,
            leaders: connections
        })
    }

    // The check's case (CHECK-LIVEFIX-2 blocker 1): Button 3 -> Mode -> Claim ->
    // Condition (624) -> Map to vJoy (824), one row, as flow_layout places it,
    // 984 across; `paused` gives the binding its own Pause gate in the column
    // after Claim (624) and draws every action box one column on, as
    // chart_json does while paused (16 S75; D-8; flow_layout/central.rs).
    function conditionRow(paused) {
        var b = paused ? pausedBinding("sA", "button 3", 40) : binding("sA", "button 3", 40)
        var on = paused ? 200 : 0
        var out = [{ name: "true", label: "true", number_shown: false },
                   { name: "false", label: "false", number_shown: false }]
        var boxes = [box("c", "condition", "Condition", "sA", 624 + on, 40, out),
                     box("m", "map-to-vjoy", "Map to vJoy", "sA", 824 + on, 40, [])]
        return JSON.stringify({
            layout: layout, bounds: { x: 0, y: 0, w: widthOf([b], boxes), h: 40 + row + 16 },
            modes: [{ mode: "Default", parent: "" }], bindings: [b], central: [],
            boxes: boxes,
            leaders: [{ id: "c1", from: { box: "sA", point: "" }, to: { box: "c" }, loose: false, order: 0, loop_back: false },
                          { id: "c2", from: { box: "c", point: "true" }, to: { box: "m" }, loose: false, order: 0, loop_back: false }]
        })
    }

    // Mode Default with Button 1; Mode Combat (inherits from Default) with the
    // inherited chip first in its rows and its own Button 40 on the next, below
    // Default's (no bands, D-16-NO-BANDS), rows 80 apart: the chip's cases need no
    // more room under a row than that.
    function inheritedChart() {
        return JSON.stringify({
            layout: layout, bounds: { x: 0, y: 0, w: 784, h: 376 },
            modes: [{ mode: "Default", parent: "" },
                    { mode: "Combat", parent: "Default",
                      inherited: { text: "Button 1, Button 2, X Axis · inherited from Default",
                                   sub: "they run Default's paths",
                                   id: "inherited/Combat", place: { x: 24, y: 200 }, tag: "" } }],
            bindings: [binding("s0", "button 1", 40), binding("s1", "button 40", 280, 1)],
            central: [], boxes: [], leaders: []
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

    // Sets the live words' size: a box's and a gate's words and a loop's note at
    // `px` through the chart's own note size (Options › Text Size › Small Notes,
    // `layout.text`, G10: the words are bound to it), the loop's mark a fifth
    // larger, as drawn; 0 puts today's sizes back.
    function growWords(px) {
        var chart = JSON.parse(win.ed.chartJson)
        var had = chart.layout.text !== undefined
        if (px)
            chart.layout.text = { title: 13, detail: 11, label: 10, note: px }
        else
            delete chart.layout.text
        if (px || had)
            win.ed.chartJson = JSON.stringify(chart)
        if (!px)
            return
        walkAll(win.contentItem, function(item) {
            if (item.objectName === "flowLoopMark")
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

    // Every part the live view draws lies inside the chart's reach (the canvas's
    // chartWidth by stackHeight, chart units, what the pan keeps in view), so the
    // view pans to all of it and nothing is cut at the chart's edge (16 S105,
    // S109): the live words as painted, a stop's frame, a Pause gate, the found
    // frame and a loop's uprights.
    function insideTheChart(where) {
        var world = find("flowCanvasWorld")
        var area = { x: 0, y: 0, w: win.canvas.chartWidth, h: win.canvas.stackHeight }
        var frames = ["flowBoxNoteFrame", "flowGatePause", "flowFoundOutline"]
        var seen = 0
        walkAll(win.contentItem, function(item) {
            var name = item.objectName
            if (!item.visible)
                return
            var parts = []
            if (liveTexts.indexOf(name) >= 0 && item.text !== "")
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
    // and a connection's run down to another row,
    // which crosses the band between two columns. Words count as far as their
    // item or their painted words reach. Rectangles in window pixels, with a
    // name for the message and, for a loop's parts, the loop.
    function labels() {
        var out = []
        var frames = ["flowBoxNoteFrame", "flowGatePause"]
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

    // Each mode tag drawn (FlowModeTag.qml, 16 S69) is over no label: it sits
    // in the foot of the band, over its control's column.
    function tagsOverNoLabel(where) {
        var all = labels()
        var seen = 0
        walkAll(win.contentItem, function(item) {
            if (item.objectName !== "flowModeTag" || !item.visible)
                return
            seen++
            for (var i = 0; i < all.length; i++)
                compare(overlap(rectOf(item), all[i].r), 0, where + ": the mode tag " + JSON.stringify(rectOf(item))
                        + " is over " + all[i].name + " " + JSON.stringify(all[i].r))
        })
        verify(seen >= 2, where + ": mode tags found: " + seen)
    }

    // Whether `a` is drawn over `b`, two items of one layer: a higher z, or
    // the same z and later in its parent's children.
    function drawnOver(a, b) {
        verify(a.parent === b.parent, "not one layer")
        if (a.z !== b.z)
            return a.z > b.z
        var kids = a.parent.children
        var ia = -1, ib = -1
        for (var i = 0; i < kids.length; i++) {
            if (kids[i] === a)
                ia = i
            if (kids[i] === b)
                ib = i
        }
        return ia > ib
    }

    function showFound(control) {
        win.ed.foundJson = JSON.stringify({ device: "dev", control: control })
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
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: "k", stop: words }] })
        showFound("button 1")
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

    // Button 3 found, under Button 1's loop: the loop's line,
    // mark and note and the row's frame keep apart (trial 3, P05b-d). Fails on
    // f241b77f9: the loop's line runs through Button 1's stop words at every
    // zoom (the found words' backing, since removed, sat over the loop's note on b4eef1928).
    function test_the_loops_note_and_the_found_frame_keep_apart() {
        win.ed.chartJson = loopUnderFound(true, false)
        win.ed.running = true
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1,
                                             boxes: [{ id: "k", stop: "stopped here: Button 1 isn't held (nothing on false)" },
                                                     { id: "m", count: "×3" }] })
        showFound("button 3")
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
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: "m2", count: "×2" }] })
        showFound("button 3")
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

    // The two cases above with two modes: each control box carries its mode
    // tag above it (16 S69, D-16-NO-BANDS), in the foot of the band between the
    // rows, and Button 3 is found. The frame's top keeps to its room, so the
    // loop's line, mark and note stay off its edges, and no tag is over a
    // label. Fails on 950923b5c: the frame went round the tag, its top 18
    // higher, and the loop's mark is on its top edge at 100% (trial 3, P05b).
    function test_with_mode_tags_the_loops_note_and_the_found_frame_keep_apart() {
        win.ed.chartJson = loopUnderFound(true, false, "Default")
        win.ed.running = true
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1,
                                             boxes: [{ id: "k", stop: "stopped here: Button 1 isn't held (nothing on false)" },
                                                     { id: "m", count: "×3" }] })
        showFound("button 3")
        verify(find("flowModeTag", find("flowBox:sA")).visible)
        atEveryZoomAndFont(function(where) {
            noLabelOnTheEdges(find("flowFoundOutline", find("flowFoundPath:sA")), where)
            noOverlappingLabels(where)
            tagsOverNoLabel(where)
        })
    }

    // Fails on 950923b5c: as above, Button 3's box under the loop's caption.
    function test_with_mode_tags_a_loops_caption_keeps_clear_of_the_next_rows_found_frame() {
        win.ed.chartJson = loopUnderFound(true, true, "Default")
        win.ed.running = true
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: "m2", count: "×2" }] })
        showFound("button 3")
        verify(find("flowModeTag", find("flowBox:sA")).visible)
        atEveryZoomAndFont(function(where) {
            noLabelOnTheEdges(find("flowFoundOutline", find("flowFoundPath:sA")), where)
            noOverlappingLabels(where)
            tagsOverNoLabel(where)
        })
    }

    // A found control's mode tag sits on its frame's top edge and is drawn over
    // it: the frame is drawn under the boxes (FlowItems.qml), so its line runs
    // behind the tag, never through its words. Fails on 950923b5c: the frame
    // went round the tag (its top edge 18 higher, off the tag) and was drawn
    // over everything (z 1).
    function test_a_mode_tag_is_drawn_over_its_found_frames_top_edge() {
        win.ed.chartJson = loopUnderFound(true, false, "Default")
        showFound("button 3")
        atEveryZoomAndFont(function(where) {
            var tag = find("flowModeTag", find("flowBox:sA"))
            var outline = find("flowFoundOutline", find("flowFoundPath:sA"))
            verify(tag.visible, where)
            verify(overlap(rectOf(tag), edgesOf(outline)[0]) > 0, where + ": the frame's top edge "
                   + JSON.stringify(edgesOf(outline)[0]) + " does not run across the tag " + JSON.stringify(rectOf(tag)))
            verify(drawnOver(find("flowBox:sA"), find("flowFoundPath:sA")),
                   where + ": the found frame is drawn over the control box and its tag")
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
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: "c", stop: longStop }] })
        showFound("button 3")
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
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: "w", stop: longStop }] })
        wait(50)
        atEveryZoomAndFont(function(where) {
            verify(find("flowBoxNoteFrame", find("flowBox:w")).visible, where)
            var loop = find("flowConnection:loop")
            // Past the stop words' right edge (chart units; below the chip zoom the loop leaves the
            // chip's edge, LG6, so it is no longer always past the full box).
            var box = find("flowBox:w")
            var note = find("flowBoxNoteFrame", box)
            var wordsRight = box.x + box.mapFromItem(note, note.width, 0).x
            verify(loop.pts[1].x > wordsRight, where + ": the upright at "
                   + loop.pts[1].x + " is not past the stop words (" + wordsRight + ")")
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

    // Nothing is cut at the chart's right edge (16 S105, S109; CHECK-LIVEFIX-3
    // should-fix 2), in a view narrower than the chart: the check's case, the
    // Condition's long stop words, the found frame grown round them, past Map to vJoy, the chart's last box (984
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
            win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: one.box, stop: longStop }] })
            showFound(one.found)
            verify(find("flowCanvasView").width < JSON.parse(one.json).bounds.w, "the view is narrower than the chart")
            atEveryZoomAndFont(function(where) {
                where = "chart " + c + ", " + where
                var view = find("flowCanvasView")
                var note = find("flowBoxNote", find("flowBox:" + one.box))
                var words = paintedOf(note, find("flowCanvasWorld"))
                verify(words.x + words.w > JSON.parse(one.json).bounds.w, where + ": the case is the check's: the words "
                       + JSON.stringify(words) + " end inside the chart's last box")
                insideTheChart(where)
                // Panned to its right end, the view shows the words whole.
                win.canvas.panX = Math.min(0, view.width - win.canvas.chartWidth * win.canvas.zoom)
                wait(20)
                var v = rectOf(view)
                var shown = [paintedOf(find("flowBoxNote", find("flowBox:" + one.box))),
                             rectOf(find("flowFoundOutline", find("flowFoundPath:" + one.start)))]
                for (var i = 0; i < shown.length; i++)
                    verify(shown[i].x + shown[i].w <= v.x + v.w + 0.5, where + ": scrolled to the right end, "
                           + JSON.stringify(shown[i]) + " runs past the view " + JSON.stringify(v))
                win.canvas.panX = 0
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
    // the chart's right edge at 100%. While paused the reason is the Pause
    // gate's own note (16 S109; D-8), so that chart has two live words: the
    // box's and the Pause gate's.
    function test_every_live_word_fits_its_place_whatever_the_font() {
        var charts = [{ json: loopUnderFound(true, true), found: "button 3", start: "sA", words: 3,
                        lights: { event: "press", at_ms: 1,
                                  boxes: [{ id: "k", stop: "stopped here: Button 1 isn't held (nothing on false)" },
                                          { id: "m2", count: "×2" }],
                                  gates: [{ start: "sB", gate: "mode", text: "not run: another mode" }] } },
                      { json: conditionRow(true), found: "button 3", start: "sA", paused: true, words: 2,
                        lights: { event: "press", at_ms: 1, boxes: [{ id: "c", count: "×3", stop: longStop }],
                                  gates: [{ start: "sA", gate: "pause", text: "not run: paused" }] } }]
        var sizes = [0, 13, 20]
        // A view narrower than the charts (984 across), as the editor often is.
        win.width = 900
        for (var c = 0; c < charts.length; c++) {
            win.ed.chartJson = charts[c].json
            win.ed.running = true
            win.ed.paused = !!charts[c].paused
            win.ed.lightsJson = oneControl(charts[c].lights)
            showFound(charts[c].found)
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
                    verify(seen >= charts[c].words, where + ": live words found: " + seen)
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
        var chip = find("flowInheritedChip")
        verify(chip.visible)
        var text = find("flowInheritedText", chip)
        verify(text.visible)
        compare(text.text, "Button 1, Button 2, X Axis · inherited from Default")
        // L20: laid out at one size, drawn by its own scale.
        var px = text.contentHeight * text.scale * 0.35
        verify(px >= 8, "the inherited chip's words are " + px + " px on screen")
        verify(!text.truncated, "the whole of the inherited chip's words show")
        verify(!find("flowInheritedSub", chip).visible)
        // It stays on its own row, above the mode's own first binding.
        verify(chip.y + chip.height <= find("flowBox:s1").y,
               "chip bottom " + (chip.y + chip.height) + ", next row " + find("flowBox:s1").y)
    }

    // A guard on the fix: at every chip zoom the chip keeps one box's height on
    // its row, its words inside it and the chip inside the world; at 60% and
    // above it is as before (12 px, three boxes wide, the second line shown).
    function test_the_inherited_chip_keeps_its_row_at_every_zoom() {
        win.ed.chartJson = inheritedChart()
        var zooms = [10, 20, 35, 59]
        for (var i = 0; i < zooms.length; i++) {
            win.ed.zoomPercent = zooms[i]
            var chip = find("flowInheritedChip")
            var text = find("flowInheritedText", chip)
            verify(chip.y + chip.height <= find("flowBox:s1").y, zooms[i] + "%: the chip reaches the next row")
            verify(text.contentHeight <= text.height + 0.5
                   && text.mapToItem(chip, 0, 0).y + text.height * text.scale <= chip.height + 0.5,
                   zooms[i] + "%: words " + text.contentHeight + " high in a chip " + chip.height + " high")
            verify(chip.x + chip.width <= win.canvas.chartWidth + 0.5,
                   zooms[i] + "%: the chip runs past the chart's reach")
        }
        win.ed.zoomPercent = 100
        chip = find("flowInheritedChip")
        compare(find("flowInheritedText", chip).font.pixelSize, 12)
        compare(chip.width, layout.box.w * 3)
        verify(find("flowInheritedSub", chip).visible)
        compare(find("flowInheritedSub", chip).text, "they run Default's paths")
    }

    // ---- the Pause gate (16 S75, S109; D-8) ------------------------------------

    // One path while paused draws its Pause gate as a gate of its own in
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
        win.ed.lightsJson = oneControl({ event: "press", at_ms: 1, boxes: [{ id: "sP" }],
                                         gates: [{ start: "sP", gate: "pause", text: "not run: paused" }] })
        compare(find("flowGateNote", find("flowGate:sP/pause")).text, "not run: paused")
        compare(find("flowGateNote", find("flowGate:sP/mode")).text, "")
        verify(find("flowGateNote", find("flowGate:sP/pause")).visible)
        win.ed.lightsJson = ""
    }

    // At 35% the path's gates fold into one chip over the three columns.
    function test_the_folded_chip_names_the_pause_gate_while_paused() {
        win.ed.paused = true
        win.ed.chartJson = pausedChart()
        win.ed.zoomPercent = 35
        var chip = find("flowGate:sP/folded")
        verify(chip !== null)
        compare(find("flowGateText", chip).text, "Mode · Claim · Pause")
        // It keeps its first gate's left edge and is just wide enough for its words (47 a).
        compare(chip.x, 224)
        // The canvas's width (LG6: its lines end at its edges), within a pixel on screen of its
        // words as laid out and the padding.
        compare(chip.width, win.canvas.gateChipWidthOf(chip.gate))
        verify(Math.abs(chip.width - (find("flowGateText", chip).implicitWidth / 0.35 + 2 * 8 / 0.35)) <= 1 / 0.35 + 1e-6)
    }
}
