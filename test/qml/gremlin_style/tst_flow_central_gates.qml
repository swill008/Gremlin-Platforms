// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowCentralGate.qml, qml/flow_central.js and the parts of qml/FlowGate.qml
// and qml/flow_cull.js that draw a gate several paths pass ONCE (16 S70-S73,
// S75, S102, S107, S109: the central box, D-6; contract 6.4). The chart is
// chart_json in its no-bands shape (one top-level `central` with a `mode` on each
// gate, binding `through`, 3.3; D-16-NO-BANDS), made by flow_cull.js visible()
// and drawn by a small host that repeats what FlowItems.qml does with it (the merge-only lines of the contract's 4.3), so no other file's
// code is needed. The platform is asserted offscreen by the runner; any QML
// warning fails the case. Every case fails on the code before this change: no
// FlowCentralGate, flow_cull.js makes nothing from `central`.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_cull.js" as Cull
import "../../../qml/flow_leaders.js" as Leaders
import "../../../qml/flow_central.js" as Central

TestCase {
    id: testCase
    name: "FlowCentralGates"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    // The y of path k's points on every gate: the Mode gate's top 132 + 74 +
    // 20 (k - 1) (contract 2.3).
    function py(k) { return 206 + 20 * (k - 1) }

    function row(k, kind, x, label) {
        return { start: "s" + k, number: k, left: { x: x, y: py(k) }, right: { x: x + 160, y: py(k) },
                 state: label ? "not active" : "active", label: label || "", tip: "path " + k + " " + kind }
    }

    function gateOf(kind, index, x, numbers, state, count, labels) {
        var rows = []
        for (var i = 0; i < numbers.length; i++)
            rows.push(row(numbers[i], kind, x, (labels || {})[numbers[i]]))
        var first = numbers[0]
        var last = numbers[numbers.length - 1]
        return { kind: kind, device: kind === "mode" ? null : "dev", gate: index, mode: 0,
                 place: { x: x, y: 132 }, size: { w: 160, h: 72 + 20 * (last - first + 1) },
                 title: kind === "mode" ? "Mode: Default" : kind === "claim" ? "Claim" : "Pause",
                 state: { text: state, state: "active" }, count: count, tip: "", rows: rows }
    }

    // Six paths of one mode. Mode holds all six (path 4 says "4 · not active"),
    // Claim paths 1, 2, 4, 5, 6 (path 3 is Xbox only: no point there); while
    // paused a Pause gate after Claim holds all six and every box is one column
    // further right (D-8).
    function chartOf(paused) {
        var shift = paused ? 200 : 0
        var central = [gateOf("mode", 0, 224, [1, 2, 3, 4, 5, 6], "active", "5 paths", { 4: "4 · not active" }),
                       gateOf("claim", 1, 424, [1, 2, 4, 5, 6], "claimed: T.16000M", "5 paths", {})]
        if (paused)
            central.push(gateOf("pause", 2, 624, [1, 2, 3, 4, 5, 6], "paused", "6 paths", {}))
        var bindings = []
        var boxes = []
        var connections = []
        for (var k = 1; k <= 6; k++) {
            var through = [{ kind: "mode", gate: 0, number: k, left: { x: 224, y: py(k) }, right: { x: 384, y: py(k) } }]
            if (k !== 3)
                through.push({ kind: "claim", gate: 1, number: k, left: { x: 424, y: py(k) }, right: { x: 584, y: py(k) } })
            if (paused)
                through.push({ kind: "pause", gate: 2, number: k, left: { x: 624, y: py(k) }, right: { x: 784, y: py(k) } })
            bindings.push({ mode: 0, tag: "", start: "s" + k, n: 0, placed: false,
                            control: { device: "dev", device_name: "T.16000M", control: "button " + k, label: "Button " + k },
                            place: { x: 24, y: 40 + 80 * (k - 1) },
                            gates: { mode: { text: "active", state: "active" } }, gate_places: {}, through: through })
            // While paused a box's place is its drawn point, one column right (16 S75; no
            // `origin`, 13 S125 answer 3a).
            boxes.push({ id: "m" + k, kind: "map-to-vjoy", name: "Map to vJoy", line: "", mode: 0, binding: "s" + k,
                         place: { x: 624 + shift, y: 40 + 80 * (k - 1) }, placed: false,
                         keeps_running_while_paused: false, points: [] })
            connections.push({ id: "c" + k, from: { box: "s" + k, point: "" }, to: { box: "m" + k }, loose: false, order: 0, loop_back: false })
        }
        return { layout: layout, bounds: { x: 0, y: 0, w: 1300, h: 540 },
                 modes: [{ mode: "Default", parent: "" }], bindings: bindings, central: central,
                 boxes: boxes, leaders: connections }
    }

    // One path while paused (D-8): its own Mode, Claim and Pause gates.
    function onePathChart(withClaim) {
        var places = { mode: { x: 224, y: 40 }, pause: { x: withClaim ? 624 : 424, y: 40 } }
        var gates = { mode: { text: "active", state: "active" },
                      pause: { text: "paused", state: "not active" } }
        if (withClaim) {
            places.claim = { x: 424, y: 40 }
            gates.claim = { text: "claimed: T.16000M", state: "active" }
        }
        return { layout: layout, bounds: { x: 0, y: 0, w: 900, h: 200 },
                 modes: [{ mode: "Default", parent: "" }], central: [],
                 bindings: [{ mode: 0, tag: "", start: "s9", n: 0, placed: false,
                              control: { device: "dev", device_name: "T.16000M", control: "button 9", label: "Button 9" },
                              place: { x: 24, y: 40 }, gates: gates, gate_places: places,
                              gates_fold: true }],
                 boxes: [], leaders: [] }
    }

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 1100
            height: 620
            visible: true

            property var chart: ({ modes: [], bindings: [], central: [], boxes: [], leaders: [],
                                   bounds: { x: 0, y: 0, w: 0, h: 0 } })
            property bool chips: false
            property real zoom: 1
            property string hoverStart: ""
            // "<start>/<kind>" -> true: the path was lit up to and on this gate.
            property var litKeys: ({})
            // "<start>/<kind>" -> "not run: …".
            property var notes: ({})
            property var boxLit: ({})
            readonly property var nodes: Cull.nodes(chart)
            readonly property var made: Cull.visible(chart, nodes, { x: 0, y: 0, w: 3000, h: 3000 }, testCase.layout, chips)
            // The leaders as the canvas draws them (flow_leaders.js lines()).
            readonly property var lines: Leaders.lines(made.leaders, nodes, testCase.layout,
                                                       Leaders.rounder(chart, testCase.layout, chips), null, null)
            property alias content: _content

            Item {
                id: _content
                Repeater {
                    model: _win.made.pieces
                    delegate: FlowConnection {
                        required property var modelData
                        objectName: "flowRowLine:" + modelData.start + ":" + modelData.index
                        pts: modelData.pts
                        selected: _win.hoverStart === modelData.start
                        lit: modelData.prev === "" ? !!_win.boxLit[modelData.start] : !!_win.litKeys[modelData.start + "/" + modelData.prev]
                        chip: _win.chips
                    }
                }
                Repeater {
                    model: _win.lines
                    delegate: FlowConnection {
                        required property var modelData
                        connectionId: modelData.id
                        pts: modelData.pts
                        selected: _win.hoverStart === modelData.l.from.box
                        chip: _win.chips
                    }
                }
                Repeater {
                    model: _win.made.central
                    delegate: FlowCentralGate {
                        required property var modelData
                        gate: modelData
                        chip: _win.chips
                        zoom: _win.zoom
                        hoverStart: _win.hoverStart
                        lit: function(start) { return !!_win.litKeys[start + "/" + modelData.kind] }
                        note: function(start) { return _win.notes[start + "/" + modelData.kind] || "" }
                    }
                }
                Repeater {
                    model: _win.made.gates
                    delegate: FlowGate {
                        required property var modelData
                        gate: modelData
                        layout: testCase.layout
                        zoom: _win.zoom
                        x: modelData.x
                        y: modelData.y + (modelData.gate === "folded" ? layout.box.h * 0.2 : 0)
                    }
                }
            }
        }
    }

    property var win: null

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

    function same(a, b, what) {
        verify(Qt.colorEqual(a, b), (what || "colour") + ": " + a + " is not " + b)
    }

    // Whether the axis-aligned segment a-b runs through the inside of gate g.
    function enters(a, b, g) {
        return Math.max(a.x, b.x) > g.x && Math.min(a.x, b.x) < g.x + g.w
            && Math.max(a.y, b.y) > g.y && Math.min(a.y, b.y) < g.y + g.h
    }

    function linesEntering(made) {
        var bad = []
        var lines = []
        for (var p = 0; p < made.pieces.length; p++)
            lines.push({ what: "piece " + made.pieces[p].start + ":" + made.pieces[p].index, pts: made.pieces[p].pts })
        for (var c = 0; c < win.lines.length; c++)
            lines.push({ what: "leader " + win.lines[c].id, pts: win.lines[c].pts })
        for (var l = 0; l < lines.length; l++) {
            for (var g = 0; g < made.central.length; g++) {
                for (var i = 1; i < lines[l].pts.length; i++) {
                    if (enters(lines[l].pts[i - 1], lines[l].pts[i], made.central[g]))
                        bad.push(lines[l].what + " enters " + made.central[g].kind)
                }
            }
        }
        return bad
    }

    // ---- the box: title, state, count, numbered points -----------------------

    // Fails on the old code: no flowCentralGate object is made from `central`.
    Component {
        id: oneCentral
        FlowCentralGate {}
    }

    // LG7: a resized central box draws each path's points where chart_json's rows put them (the
    // layout spreads them along its new height and puts the right ones on its new edge), the
    // ones its lines start and end at, and a move drag carries them with the box. Fails on the
    // old code: a point's height was counted from where the box is drawn, so while a drag moved
    // the box its points stayed behind.
    function test_a_resized_central_box_draws_its_points_from_the_chart() {
        var g = Central.gatesOf([gateOf("mode", 0, 224, [1, 2], "active", "2 paths", {})], layout, false)[0]
        g.w = 240
        g.h = 300
        g.rows = [{ start: "s1", number: 1, left: { x: 224, y: 232 }, right: { x: 464, y: 232 }, state: "active", label: "" },
                  { start: "s2", number: 2, left: { x: 224, y: 332 }, right: { x: 464, y: 332 }, state: "active", label: "" }]
        var item = createTemporaryObject(oneCentral, testCase, { gate: g, layout: layout })
        verify(item !== null)
        var at = function(name) {
            var p = find(name, item)
            return { x: item.x + p.parent.x + p.x + p.width / 2, y: item.y + p.parent.y + p.y + p.height / 2 }
        }
        compare(at("flowCentralPoint:s1:mode:left"), { x: 224, y: 232 })
        compare(at("flowCentralPoint:s1:mode:right"), { x: 464, y: 232 })
        compare(at("flowCentralPoint:s2:mode:right"), { x: 464, y: 332 })
        // Moved by a drag (FlowItems draws it at the canvas's movedPlace): its points go with it.
        item.x = 264
        item.y = 172
        compare(at("flowCentralPoint:s1:mode:left"), { x: 264, y: 272 })
        compare(at("flowCentralPoint:s2:mode:right"), { x: 504, y: 372 })
    }

    function test_one_central_box_holds_every_path_as_numbered_points() {
        win.chart = chartOf(false)
        var mode = find("flowCentralGate:0:mode:")
        verify(mode !== null && mode.visible)
        compare(mode.width, 160)
        compare(mode.height, 192)
        compare(find("flowCentralTitle", mode).text, "Mode: Default")
        compare(find("flowCentralState", mode).text, "active")
        compare(find("flowCentralCount", mode).text, "5 paths")
        for (var k = 1; k <= 6; k++) {
            var left = find("flowCentralPoint:s" + k + ":mode:left", mode)
            var right = find("flowCentralPoint:s" + k + ":mode:right", mode)
            verify(left !== null && right !== null, "path " + k + " has a point on each side")
            // On the edges, at the path's own height.
            compare(mode.x + left.x + left.width / 2, 224)
            compare(mode.x + right.x + right.width / 2, 384)
            compare(mode.y + left.parent.y, py(k))
            compare(left.parent.y, right.parent.y)
            // Its number on both sides (the path 4 differs: its words are on the left).
            compare(find("flowCentralNumber:s" + k + ":mode:right", mode).text, String(k))
            if (k !== 4)
                compare(find("flowCentralNumber:s" + k + ":mode:left", mode).text, String(k))
        }
        var claim = find("flowCentralGate:0:claim:dev")
        verify(claim !== null)
        compare(find("flowCentralTitle", claim).text, "Claim")
        // Path 3 passes no Claim point; the box keeps its place empty.
        verify(find("flowCentralPoint:s3:claim:left", claim) === null)
        compare(claim.height, 192)
        verify(find("flowCentralPoint:s6:claim:right", claim) !== null)
        // A path that passes every gate once draws no gate of its own.
        verify(find("flowGate:s1/mode") === null)
        compare(find("flowCentralGate:0:pause:dev"), null)
    }

    // A path that differs says so beside its point, in place of its number
    // (answer 3). Fails on the old code: no box.
    function test_a_path_that_differs_shows_its_words_in_place_of_its_number() {
        win.chart = chartOf(false)
        var mode = find("flowCentralGate:0:mode:")
        var words = find("flowCentralWords:s4:mode", mode)
        verify(words.visible)
        compare(words.text, "4 · not active")
        verify(!find("flowCentralNumber:s4:mode:left", mode).visible)
        // The others show their numbers and no words.
        verify(!find("flowCentralWords:s2:mode", mode).visible)
        compare(find("flowCentralWords:s2:mode", mode).text, "")
        verify(find("flowCentralNumber:s2:mode:left", mode).visible)
    }

    // ---- the lines (answer 1) -------------------------------------------------

    // No line passes through a central box: every piece and connection stays
    // outside the three gates' rectangles. Fails on the old code: a connection
    // starts at its control box's out point and runs through where the gates
    // are, and there are no pieces.
    function test_no_line_enters_a_central_box() {
        win.chart = chartOf(true)
        compare(win.made.central.length, 3)
        compare(win.made.pieces.length, 17)    // five paths of three pieces, path 3 of two
        compare(linesEntering(win.made), [])
        // Every path has a piece into its first gate and one between each two gates.
        var s1 = win.made.pieces.filter(function(p) { return p.start === "s1" })
        compare(s1.map(function(p) { return p.prev + ">" + p.next }), [">mode", "mode>claim", "claim>pause"])
        var s3 = win.made.pieces.filter(function(p) { return p.start === "s3" })
        compare(s3.map(function(p) { return p.prev + ">" + p.next }), [">mode", "mode>pause"])
        // A piece ends exactly at the points.
        compare(s1[0].pts[s1[0].pts.length - 1], { x: 224, y: py(1) })
        compare(s1[1].pts[0], { x: 384, y: py(1) })
        compare(s1[1].pts[s1[1].pts.length - 1], { x: 424, y: py(1) })
        verify(find("flowRowLine:s1:0") !== null)
        verify(find("flowRowLine:s3:1") !== null)
    }

    // A connection of a path that passes once begins at its last right point
    // (2.4 piece 3). Fails on the old code: it begins at the control's out point.
    function test_a_connection_begins_at_the_last_gate_it_passes() {
        win.chart = chartOf(false)
        var byId = {}
        for (var i = 0; i < win.lines.length; i++)
            byId[win.lines[i].id] = win.lines[i]
        compare(byId.c1.pts[0], { x: 584, y: py(1) })
        compare(byId.c3.pts[0], { x: 384, y: py(3) })
        // Paused: after the Pause gate.
        win.chart = chartOf(true)
        byId = {}
        for (var j = 0; j < win.lines.length; j++)
            byId[win.lines[j].id] = win.lines[j]
        compare(byId.c1.pts[0], { x: 784, y: py(1) })
        compare(byId.c3.pts[0], { x: 784, y: py(3) })
        compare(byId.c1.pts[byId.c1.pts.length - 1], { x: 824, y: 68 })
    }

    // An Xbox-only path (path 3) has no point on the Claim gate: its line goes
    // round it, under it as its row is below the gate's middle (2.4, L5). Fails
    // on the old code: the line ran straight through the Claim gate's place.
    function test_an_xbox_only_path_goes_round_the_claim_box() {
        win.chart = chartOf(false)
        var c3 = win.lines.filter(function(c) { return c.id === "c3" })[0]
        var claim = win.made.central.filter(function(g) { return g.kind === "claim" })[0]
        for (var i = 1; i < c3.pts.length; i++)
            verify(!enters(c3.pts[i - 1], c3.pts[i], claim), "segment " + i + " enters the Claim box")
        var low = c3.pts.reduce(function(m, p) { return Math.max(m, p.y) }, 0)
        verify(low >= claim.y + claim.h, "the line passes under the Claim box, lowest y " + low)
        compare(c3.pts[0], { x: 384, y: py(3) })
        // A row above the middle goes over it.
        var over = Central.routeRound([{ x: 384, y: 150 }, { x: 504, y: 150 }, { x: 504, y: 60 }, { x: 624, y: 60 }], [claim])
        verify(over.reduce(function(m, p) { return Math.min(m, p.y) }, 999) < claim.y)
        // A line clear of every gate is returned as it is.
        var clear = [{ x: 584, y: 60 }, { x: 624, y: 60 }]
        compare(Central.routeRound(clear, [claim]), clear)
    }

    // ---- hits (2.8) -------------------------------------------------------------

    // Fails on the old code: hitAt knows no point, piece or central box.
    function test_hits_name_the_point_the_piece_and_the_gate() {
        win.chart = chartOf(false)
        function hit(x, y) { return Leaders.hitOver(Cull.hitAt(win.made, layout, 1, x, y), win.lines, null, 1, x, y) }
        var p = hit(224, py(3))
        compare(p.kind, "centralPoint")
        compare(p.start, "s3")
        compare(p.side, "left")
        compare(p.gate.kind, "mode")
        var q = hit(584, py(1) + 2)
        compare(q.kind, "centralPoint")
        compare(q.side, "right")
        compare(q.gate.kind, "claim")
        // The gate away from every point: the whole box, whose Claim box opens
        // that device's Module Setup on a double-click (the first row's start).
        var g = hit(500, 140)
        compare(g.kind, "central")
        compare(g.gate.kind, "claim")
        compare(g.gate.rows[0].start, "s1")
        compare(hit(300, 140).gate.kind, "mode")
        // A piece: the stretch from the control into the Mode gate.
        var piece = win.made.pieces.filter(function(pc) { return pc.start === "s2" && pc.index === 0 })[0]
        var mid = { x: piece.pts[1].x, y: (piece.pts[1].y + piece.pts[2].y) / 2 }
        var onPiece = hit(mid.x, mid.y)
        compare(onPiece.kind, "row")
        compare(onPiece.start, "s2")
        // A leader's stretch is still a leader (a click selects it).
        var c1 = win.lines.filter(function(c) { return c.id === "c1" })[0]
        var seg = c1.pts[c1.pts.length - 1]
        compare(hit(seg.x - 10, seg.y).kind, "leader")
        // Nothing of this is a box: a control's box is still found first.
        compare(hit(24 + 10, 40 + 10).kind, "start")
    }

    // ---- lights (16 S107, S109; answer 4) -------------------------------------------

    // A lit path's points go green; the reason replaces the number beside the
    // left point (red) and the right point stays grey. Fails on the old code.
    function test_a_lit_path_is_green_and_one_that_did_not_run_is_red_at_the_gate() {
        win.chart = chartOf(false)
        var mode = find("flowCentralGate:0:mode:")
        same(find("flowCentralPoint:s3:mode:left", mode).color, Style.lineStrong, "unlit")
        win.litKeys = { "s1/mode": true, "s1/claim": true }
        win.boxLit = { s1: true }
        same(find("flowCentralPoint:s1:mode:left", mode).color, Style.okBright, "lit left")
        same(find("flowCentralPoint:s1:mode:right", mode).color, Style.okBright, "lit right")
        same(find("flowCentralPoint:s2:mode:left", mode).color, Style.lineStrong, "another path stays")
        verify(find("flowRowLine:s1:0").lit, "the piece into the gate is green")
        verify(find("flowRowLine:s1:1").lit, "the piece between gates is green")
        verify(!find("flowRowLine:s2:0").lit)
        // Path 3 stopped at the Mode gate: another mode.
        win.litKeys = {}
        win.boxLit = { s3: true }
        win.notes = { "s3/mode": "not run: another mode" }
        var words = find("flowCentralWords:s3:mode", mode)
        verify(words.visible)
        compare(words.text, "3 · not run: another mode")
        verify(!find("flowCentralNumber:s3:mode:left", mode).visible)
        same(find("flowCentralPoint:s3:mode:left", mode).color, Style.danger, "red left")
        same(find("flowCentralPoint:s3:mode:right", mode).color, Style.lineStrong, "grey right")
        same(words.color, Style.dangerText, "red words")
        verify(find("flowRowLine:s3:0").lit, "green up to the gate that held it")
        // The gate itself and the other paths stay as they were.
        compare(find("flowCentralState", mode).text, "active")
        compare(find("flowCentralWords:s4:mode", mode).text, "4 · not active")
        win.notes = {}
        compare(find("flowCentralWords:s3:mode", mode).text, "")
    }

    // A press that Pause stopped lights green from the control through Mode and
    // Claim and is red at Pause with "3 · not run: paused" (D-8, question 4 a).
    // Fails on the old code: no Pause box, and nothing lit before the gate.
    function test_a_press_held_by_pause_lights_up_to_the_pause_box() {
        win.chart = chartOf(true)
        win.boxLit = { s1: true }
        win.litKeys = { "s1/mode": true, "s1/claim": true }
        win.notes = { "s1/pause": "not run: paused" }
        var mode = find("flowCentralGate:0:mode:")
        var claim = find("flowCentralGate:0:claim:dev")
        var pause = find("flowCentralGate:0:pause:dev")
        verify(pause !== null)
        compare(find("flowCentralTitle", pause).text, "Pause")
        compare(find("flowCentralState", pause).text, "paused")
        same(find("flowCentralPoint:s1:mode:right", mode).color, Style.okBright)
        same(find("flowCentralPoint:s1:claim:left", claim).color, Style.okBright)
        same(find("flowCentralPoint:s1:claim:right", claim).color, Style.okBright)
        same(find("flowCentralPoint:s1:pause:left", pause).color, Style.danger, "red at Pause")
        same(find("flowCentralPoint:s1:pause:right", pause).color, Style.lineStrong, "grey out of Pause")
        compare(find("flowCentralWords:s1:pause", pause).text, "1 · not run: paused")
        verify(find("flowRowLine:s1:2").lit, "the piece into Pause is green")
        // The line out is grey: the connection did not light.
        verify(!find("flowConnection:c1").lit)
        // Pause comes after Claim, one column on, and the boxes are one column further.
        verify(pause.x > claim.x + claim.width)
        compare(pause.x, claim.x + 200)
    }

    // ---- hover (2.7) -------------------------------------------------------------

    // One path at a time in the selection colour: its points and numbers, its
    // pieces and its connection; the others stay. Fails on the old code.
    function test_hover_lights_one_path_in_the_selection_colour() {
        win.chart = chartOf(false)
        var mode = find("flowCentralGate:0:mode:")
        win.hoverStart = "s2"
        same(find("flowCentralPoint:s2:mode:left", mode).color, Style.accent, "hovered left")
        same(find("flowCentralPoint:s2:mode:right", mode).color, Style.accent, "hovered right")
        same(find("flowCentralNumber:s2:mode:left", mode).color, Style.accent, "hovered number")
        verify(find("flowRowLine:s2:0").selected)
        verify(find("flowConnection:c2").selected)
        same(find("flowCentralPoint:s5:mode:left", mode).color, Style.lineStrong, "another path")
        verify(!find("flowRowLine:s5:0").selected)
        // The light wins on its own points.
        win.litKeys = { "s2/mode": true }
        same(find("flowCentralPoint:s2:mode:left", mode).color, Style.okBright, "lit over hover")
        win.hoverStart = ""
        verify(!find("flowRowLine:s2:0").selected)
        same(find("flowCentralPoint:s2:mode:left", mode).color, Style.okBright)
        same(find("flowCentralPoint:s4:mode:left", mode).color, Style.lineStrong)
    }

    // ---- zoomed out (16 S102; question 2 a) ----------------------------------------

    // Below 60% a central box keeps its place and size and shows its title only;
    // its connection points are not drawn (68 a: only at 60% and above). Fails on the old code.
    function test_zoomed_out_a_central_box_shows_its_title_only() {
        win.chart = chartOf(false)
        win.zoom = 0.35
        win.chips = true
        var mode = find("flowCentralGate:0:mode:")
        compare(mode.x, 224)
        compare(mode.y, 132)
        compare(mode.height, 192)
        compare(find("flowCentralTitle", mode).text, "Mode")
        verify(find("flowCentralTitle", mode).visible)
        verify(!find("flowCentralState", mode).visible)
        verify(!find("flowCentralCount", mode).visible)
        verify(!find("flowCentralNumber:s2:mode:left", mode).visible)
        verify(!find("flowCentralNumber:s2:mode:right", mode).visible)
        verify(!find("flowCentralWords:s4:mode", mode).visible)
        verify(!find("flowCentralPoint:s2:mode:left", mode).visible)
        compare(find("flowCentralTitle", find("flowCentralGate:0:claim:dev")).text, "Claim")
        // Lights and hover still colour the points.
        win.hoverStart = "s2"
        same(find("flowCentralPoint:s2:mode:left", mode).color, Style.accent)
        // The title keeps a readable size on screen: about 10 px at 35%.
        // L20: laid out at one size, its own scale undoing the zoom.
        var title = find("flowCentralTitle", mode)
        verify(title.font.pixelSize * title.scale * 0.35 >= 9)
    }

    // 47 a: a central box's chip title is never cut, however far out the chart is zoomed. Fails
    // on the old code: the title was cut at the box's edge ("Cl...") below about 20%.
    function test_a_central_chip_title_is_never_cut() {
        win.chart = chartOf(false)
        win.zoom = 0.12
        win.chips = true
        var title = find("flowCentralTitle", find("flowCentralGate:0:claim:dev"))
        compare(title.text, "Claim")
        verify(!title.truncated)
        compare(title.width, title.implicitWidth)
    }

    // ---- paused (2.9, D-8) ---------------------------------------------------------

    // While paused a device's two or more paths get one Pause box after their
    // Claim box. Fails on the old code.
    function test_while_paused_two_or_more_paths_get_one_pause_box_after_claim() {
        win.chart = chartOf(true)
        var names = win.made.central.map(function(g) { return g.kind + ":" + g.device })
        compare(names, ["mode:null", "claim:dev", "pause:dev"])
        var pause = find("flowCentralGate:0:pause:dev")
        compare(pause.x, 624)
        for (var k = 1; k <= 6; k++)
            verify(find("flowCentralPoint:s" + k + ":pause:left", pause) !== null)
        compare(find("flowCentralCount", pause).text, "6 paths")
        // The boxes moved one column.
        compare(find("flowConnection:c1").pts[find("flowConnection:c1").pts.length - 1].x, 824)
        // Not paused: no Pause box.
        win.chart = chartOf(false)
        compare(find("flowCentralGate:0:pause:dev"), null)
    }

    // A device's one path draws a Pause gate of its own in its own column and no
    // chip under the last gate; folded it reads "Mode · Claim · Pause" ("Mode ·
    // Pause" for an Xbox-only path) (L22). Fails on the old code: the Pause chip
    // `flowGatePause` under the gate, and a one-path Pause place is ignored.
    function test_one_path_draws_its_own_pause_gate() {
        win.chart = onePathChart(true)
        var pause = find("flowGate:s9/pause")
        verify(pause !== null)
        compare(pause.x, 624)
        compare(find("flowGateTitle", pause).text, "Pause")
        compare(find("flowGateText", pause).text, "paused")
        compare(find("flowGatePause"), null)
        verify(find("flowGate:s9/claim") !== null)
        verify(find("flowGate:s9/mode") !== null)
        compare(win.made.central.length, 0)
        // Folded below 60%: one chip over the three columns.
        win.zoom = 0.35
        win.chips = true
        var chip = find("flowGate:s9/folded")
        verify(chip !== null)
        compare(find("flowGateText", chip).text, "Mode · Claim · Pause")
        // The chip keeps its first gate's left edge and is just wide enough for its words,
        // one line at 10 px drawn at 1/zoom with 8 px each side (47 a): never cut.
        compare(chip.x, 224)
        var words = find("flowGateText", chip)
        compare(words.truncated, false)
        compare(words.lineCount, 1)
        compare(chip.width, words.implicitWidth / 0.35 + 2 * 8 / 0.35)
        // An Xbox-only path: no Claim gate.
        win.zoom = 1
        win.chips = false
        win.chart = onePathChart(false)
        verify(find("flowGate:s9/claim") === null)
        compare(find("flowGate:s9/pause").x, 424)
        win.chips = true
        compare(find("flowGateText", find("flowGate:s9/folded")).text, "Mode · Pause")
        // Not paused: only the Mode and Claim gates, folded "Mode · Claim".
        var plain = onePathChart(true)
        delete plain.bindings[0].gate_places.pause
        delete plain.bindings[0].gates.pause
        win.chart = plain
        compare(find("flowGateText", find("flowGate:s9/folded")).text, "Mode · Claim")
    }

    // ---- the path's rectangle (L14) ----------------------------------------------------

    // The found path's outline holds the points of the gates it passes, not the
    // whole gates. Fails on the old code: the `through` points are not counted
    // (the rectangle ends under the control's row).
    function test_the_path_rectangle_holds_the_points_not_the_gates() {
        win.chart = chartOf(false)
        var r = Cull.pathRect(win.chart, win.nodes, "s1", layout, 0)
        verify(r !== null)
        verify(r.y + r.h >= py(1), "the rectangle reaches path 1's points, bottom " + (r.y + r.h))
        verify(r.y + r.h < 132 + 192, "not the whole gate (its bottom is 324), bottom " + (r.y + r.h))
        verify(r.x + r.w >= 584)
    }
}
