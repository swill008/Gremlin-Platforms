// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_select.js" as Select
import "flow_zoom.js" as Zoom
import "flow_drag.js" as FlowDrag
import "library_drag.js" as LibraryDrag
import "flow_lights.js" as Lights
import "flow_values.js" as Values
import "flow_world.js" as Wld
import "flow_frames.js" as Frames // FRAMES hook (pf9/frames)
import "flow_leaders.js" as Leaders
import "flow_snap.js" as Snap
import "flow_hit.js" as Hit

// Copied from the Device Mapping Editor's world view (rig_coords.js,
// RigPointerArea.qml, RigGrid.qml) by the user's choice, 2026-12-24
// (D-16-WORLD-CANVAS): not shared, so the Flow Editor can change on its own.
//
// The Binding Flow Editor's canvas (16 S67-S82, S96, S99, S102-S113, S200-S203,
// S338; leaders L1-L5, L12, L15): the rulers, the boxes, gates and leaders on one blank world with
// no mode bands (FlowItems.qml; D-16-NO-BANDS), the right-click menu, the wheel, a middle-drag or Space + left-drag
// that pans, the drags, Esc and Enter; press to find and the live lights are
// FlowLive.qml's, the tips at the pointer FlowCanvasTips.qml's.
// Hosted by WindowBindingFlowEditor.qml (EDFRAME), which gives it:
//   editor   the window's FlowEditor (reads chartJson, selectionJson, lightsJson,
//            foundJson, statusJson, zoomPercent, running, paused, setupJson;
//            calls the reads checkConnection, checkInsert, insertMenu and
//            pressFound)
//   act      function(id, args): runs "flowEditor." + id (R2). Every gesture
//            here runs a declared id; nothing here changes the profile itself.
// and calls zoomFit(), zoomToSelection(), zoomStep(sign) and bringIntoView(ids).
// Every x, y sent is a place on the world in chart units (R4). Only what is in
// view is made (16 S103, flow_cull.js).
Item {
    id: _canvas
    objectName: "flowCanvas"

    property var editor: null
    property var act: null
    // Says a sentence in the status bar (the window sets it to editor.sayRefusal).
    property var say: null
    // The right-click menu (FlowCanvasMenu.qml): its rows' model by context.
    readonly property alias menu: _menu

    // The data type the Action Library rows carry (16 S202, D-Q3 a): one system drag,
    // read from its payload only (library_drag.js), never from the dragged item.
    readonly property string dragKey: LibraryDrag.MIME
    // A Setup control row's drag (16 S204, D-Q7 a): an in-window drag whose source carries
    // `setupControl` = {device, control} (FlowSetupPanel.qml); the data type is only a key.
    readonly property string setupKey: "application/x-gremlin-setup-control"
    // The selected boxes' system drag (16 S205), started when a box move leaves the chart.
    readonly property alias selectionDrag: _selectionDrag
    // GRID hook (D-16-NO-BANDS, 16 S59): View › Grid, Snap to Grid and Snap to Entities (the
    // window's, program-wide; off here until it sets them) and the snap and guides (FlowGuides).
    property bool gridOn: false
    property int gridSize: 8
    property bool snapOn: false
    property bool snapEntOn: false
    property bool guidesOn: false
    readonly property alias guides: _guides

    readonly property var chart: Cull.parse(editor ? editor.chartJson : "")
    readonly property var layout: Cull.layoutOf(chart)
    readonly property var nodes: Cull.nodes(chart)
    readonly property var selection: Select.parse(editor ? editor.selectionJson : "")
    readonly property int percent: editor ? editor.zoomPercent : 100
    readonly property real zoom: Math.max(0.01, percent / 100)
    readonly property bool chips: Zoom.isChip(percent, layout)
    // While paused a box that keeps running is marked (16 S75).
    readonly property bool paused: !!(editor && editor.paused)
    // What the editor shows ("Showing: …"): a new view brings its bindings into view (2.3).
    readonly property string shownText: {
        var s = editor && editor.statusJson ? JSON.parse(editor.statusJson) : null
        return s ? (s.shown || "") : ""
    }
    // The world's bottom edge, chart units (chart_json's `bounds`: every item).
    readonly property real stackHeight: Cull.boundsBottom(chart)
    // How far the chart reaches across, chart units: as far as anything drawn reaches
    // (flow_cull.js chartRight(): the boxes, the live words, a found frame, a loop's moved
    // uprights), so the view can be panned to all of it (16 S105, S109).
    readonly property real chartWidth: Math.max(Cull.boundsRight(chart), _setReach)
    // The view on the world, copied from the Device Mapping Editor (VkbRigFace.qml panX, panY;
    // 16 S338): the world's (0, 0) is drawn at the view's pixel (panX, panY), and a world point w
    // at w * zoom + pan (flow_world.js toView, fromView). Assigned, never bound. The view is not
    // held inside the chart: it may be panned and zoomed past every edge until only a fifth of
    // it still shows the chart (_clampPan).
    property real panX: 0
    property real panY: 0
    // A pan drag or a wheel/scroll pan has finished: the window tells the editor the pan (keepPan), so
    // Save writes it with the view (V-QML; no timer).
    signal panEnded()
    onPanXChanged: _recull(false)
    onPanYChanged: _recull(false)
    // The wheel's smooth zoom (the Device Mapping Editor's wheelBase at its default speed,
    // VkbRigFace.qml): a notch of 120 zooms by 1.0012^120, about x1.15.
    readonly property real wheelBase: 1.0012
    // The zoom the wheel asked for last, before it was rounded to a whole percent (assigned,
    // never bound): small touchpad steps add up instead of being lost to the rounding.
    property real _wheelWant: 0

    // State the gestures assign is kept in plain properties that are never
    // bound (`_set*`; a binding there would be overwritten by the first
    // assignment) and read through the readonly ones beside them.
    property var _setDrag
    // The grown view last culled for (set by _recull, in a holder no binding hears), the one
    // what is made was made for with the chart and chip state it was made for (`_madeAt`), and
    // what is made now (flow_cull.js visible()): it follows the chart, and is culled again only
    // when the view leaves the grown one (16 S103). A cull that makes the same items keeps the
    // lists (`_madeAt` stays), since a new list makes every item of it again (L20); a new chart
    // or chip state is made for the grown view last culled for.
    readonly property var _cullFor: ({ rect: null })
    property var _madeAt: null
    readonly property var made: !_madeAt ? Cull.nothingMade()
        : Cull.visible(chart, nodes, _madeAt.chart === chart && _madeAt.chips === chips ? _madeAt.rect : _cullFor.rect,
                       layout, chips)
    readonly property var drag: _setDrag || FlowDrag.idle()
    // The leaders as drawn now (flow_leaders.js lines()): each where its boxes are drawn, an end or
    // spine being dragged at the pointer. What the hits, a point's name (G6), the chart's reach and
    // a segment's middle read; FlowItems.qml draws each made leader with lineOf().
    readonly property var _leaderRound: Leaders.rounder(chart, layout, chips)
    readonly property var leaderLines: Leaders.lines(made.leaders, nodes, lineLayout, _leaderRound, movedPlace, drag)
    // The layout the leaders and the snap targets are drawn with: below the chip zoom each end on
    // a chip is at the chip's drawn edge (LG6, flow_values.js withChips()); a zoom step there
    // moves the ends only, nothing is made again.
    readonly property var lineLayout: chips && layout ? Values.withChips(layout, _chipsAt(zoom)) : layout
    // The layout a press is tested with: below the chip zoom the drawn chips (lineLayout) and each
    // gate chip's drawn width, so what is hit is the one rectangle drawn (67 a, 68 a).
    readonly property var _hitLayout: chips && lineLayout ? _withGateChips(lineLayout) : layout
    function _withGateChips(base) {
        var out = {}
        for (var k in base)
            out[k] = base[k]
        out.gateChipW = function(g) { return g.gate === "folded" || g.chip ? gateChipWidthOf(g) : g.w }
        return out
    }
    // The leader under the pointer (L15), drawn brighter; MENUS reads it too. QML-only state.
    property string hoverLeader: ""
    // The view in chart units of the world: what a Shape is clipped to
    // (flow_cull.js meets()), the grid's window and Insert › Frame's drawing area.
    readonly property var viewRect: ({ x: Wld.fromView(0, zoom, panX), y: Wld.fromView(0, zoom, panY),
                                       w: _view.width / zoom, h: _view.height / zoom })
    // Space is held: a left-drag pans (16 S338); the Keys handler below.
    property bool spaceHeld: false
    // The width of an unpinned, open side panel drawn over the chart's left or right edge
    // (16 S105: "into view" means the part of the chart you can see, not the part under a panel).
    // The window sets them from its panels; a pinned panel narrows the chart itself.
    property real coveredLeft: 0
    property real coveredRight: 0
    // A panel that opens or closes moves the part of the view that counts (_clampPan).
    onCoveredRightChanged: if (_ready) _coverChanged()
    onCoveredLeftChanged: if (_ready) _coverChanged()
    property bool _ready: false
    property bool _pressAdd: false
    // The value a press landed on, opened on release only when no drag happened (16 S83, 45 a).
    property var _pressValue: null
    property var _dropTarget: null
    property var _dropAt: null

    // The live layer's record and found control (FlowLive.qml).
    readonly property var shownLights: _live.shown
    // The controls lit now, {"<device>/<control>": true}: the Setup tree lights their rows
    // (D-16-LIGHTS-PER-CONTROL).
    readonly property var litControls: _live.litKeys
    // The live words' drawn widths, chart units, by box id or "<start>/<gate>"
    // (FlowItems.qml's boxes and gates set them, setWords()), and where they are
    // drawn (flow_cull.js wordRects(): a found frame and a loop's uprights keep
    // clear of them, 16 S79, S105, S109).
    property var _setWords
    readonly property var liveWords: _setWords || ({})
    readonly property var wordRects: Cull.wordRects(made, liveWords, layout)
    // The found control's paths (16 S105): [{start, x, y, w, h}], chart
    // places, each the outside of its frame at this zoom; flow_cull.js
    // pathRect() owns the room round the boxes and their words and the border
    // inside it.
    readonly property var foundPaths: {
        var out = []
        for (var id in _live.foundIds) {
            var r = Cull.pathRect(chart, nodes, id, layout, zoom, wordRects)
            if (r) {
                r.start = id
                out.push(r)
            }
        }
        return out
    }
    // flow_cull.js chartRight(), set a moment after what it reads changes
    // (_measureReach), never bound: a narrower chart can move the view, the
    // view remakes what is made, and the reach reads what is made.
    property real _setReach: 0
    readonly property var _reachReads: [chart, made, wordRects, foundPaths, leaderLines]
    on_ReachReadsChanged: Qt.callLater(_measureReach)
    // The zoom the view was last placed for (assigned, never bound).
    property real _zoomWas: 0

    focus: true
    activeFocusOnTab: true

    onActiveFocusChanged: if (!activeFocus) spaceHeld = false
    // A zoom from anywhere (the menu, another program) keeps the chart point in
    // the view's middle where it was; the wheel and the fits then place the view
    // themselves (16 S101). It culls as a scroll does (L20): only when the view leaves
    // the grown one, a zoom out then growing it for the next steps out too.
    onZoomChanged: {
        var was = _zoomWas
        _zoomWas = zoom
        if (_ready && was > 0)
            _panAround(was, _view.width / 2, _view.height / 2)
        _recull(false, zoom < was)
    }
    // After the chart is rebuilt (one `changed` sends both).
    onShownTextChanged: Qt.callLater(_showView)
    Component.onCompleted: {
        _zoomWas = zoom
        _ready = true
        _recull(true)
    }

    // A press found a control: its paths come into view whole (16 S105), after
    // FlowLive has brought its boxes in.
    Connections {
        target: _live
        function onFoundIdsChanged() { Qt.callLater(_canvas._showFound) }
    }

    // ---- what the window's actions call -------------------------------------

    // FRAMES hook (pf9/frames, 16 S341): Insert › Frame; the next drag on the chart draws it.
    function startFrame() {
        _frames.startDrawing()
    }

    function zoomStep(sign) {
        _zoomTo(Zoom.step(percent, sign, layout), _view.width / 2, _view.height / 2)
    }

    // The whole chart fills the part of the view not under a panel, its top left at that
    // part's top left (16 S101).
    function zoomFit() {
        var b = chart.bounds
        run("zoom", { percent: Zoom.fit(b.w, b.h, _visibleWidth(), _view.height, layout) })
        panX = coveredLeft - b.x * zoom
        panY = -b.y * zoom
    }

    function zoomToSelection() {
        var r = bringIntoView(selection.boxIds)
        if (!r)
            return
        var pad = layout.box.h
        var area = { x: r.x - pad, y: r.y - pad, w: r.w + 2 * pad, h: r.h + 2 * pad }
        var seenW = _visibleWidth()
        run("zoom", { percent: Zoom.fit(area.w, area.h, seenW, _view.height, layout) })
        // Centred in the part of the view not under a panel (16 S105).
        var c = Zoom.centreOn(area, zoom, seenW, _view.height)
        panX = coveredLeft + c.x
        panY = c.y
    }

    // The width of the view not under an open unpinned side panel: what "in view" means.
    function _visibleWidth() {
        return Math.max(1, _view.width - coveredLeft - coveredRight)
    }

    // Scrolls the chart so the boxes are in view (16 S105). Answers the
    // rectangle round them, or null.
    function bringIntoView(ids) {
        return _bring(Cull.bringIntoView(nodes, ids || [], layout))
    }

    function _showView() {
        if (_keepPlace) {
            _keepPlace = false
            return
        }
        bringIntoView(Cull.firstBindings(chart))
    }

    // A found control's paths come into view; when they don't fit the view the
    // zoom goes down just enough to show them all, and stays (16 S105,
    // D-16-WORLD-CANVAS). Paths that fit change no zoom.
    function _showFound() {
        // Each path's frame and its control's mode tag (flow_cull.js foundRoom()).
        var r = Cull.foundRoom(foundPaths, nodes, layout)
        if (r && (r.w * zoom > _visibleWidth() || r.h * zoom > _view.height)) {
            var p = Zoom.fit(r.w, r.h, _visibleWidth(), _view.height, layout)
            if (p < percent)
                run("zoom", { percent: p })
        }
        _bring(r)
    }

    // Pans the chart so the rectangle `r` is in view: each way, where it is
    // in view already the view stays; else it comes to the middle when it fits,
    // or from its start, with the gap a row leaves above it (its mode tag, a
    // found frame's edge), when it does not, and never past the chart's top left
    // (a new view of everything then starts at the top left).
    function _bring(r) {
        if (!r)
            return null
        var v = _viewRect()
        var b = chart.bounds
        // Across, only the part not under a panel counts: the world place `_along` answers goes
        // to that part's left edge.
        var seen = { x: Wld.fromView(coveredLeft, zoom, panX), w: _visibleWidth() / zoom }
        panX = coveredLeft - _along(r.x, r.w, seen.x, seen.w, b.x) * zoom
        panY = -_along(r.y, r.h, v.y, v.h, b.y) * zoom
        return r
    }

    // Where the view's edge goes on the world, one way, to show `start` for `size`; `first`
    // is the chart's own edge, which a move does not go past.
    function _along(start, size, viewStart, viewSize, first) {
        if (start >= viewStart && start + size <= viewStart + viewSize)
            return viewStart
        if (size <= viewSize)
            return Math.max(first, start + size / 2 - viewSize / 2)
        return Math.max(first, start - Cull.UNDER_ROW)
    }

    function _measureReach() {
        // The lines' layout: a loop's uprights are moved as FlowItems draws them (LG6).
        _setReach = Cull.chartRight(chart, made, wordRects, foundPaths, lineLayout, leaderLines)
    }

    // The view may go past every edge of the chart, but not so far that the chart is lost: the
    // items' rectangle (the bounds, to as far as anything drawn reaches) keeps overlapping a
    // fifth of the part of the view not under a panel, each way (the Device Mapping Editor's
    // clampPan, VkbRigFace.qml; 16 S338). Inside that the view is left where it is: nothing pulls
    // it toward the middle, a corner or the chart's start. Not while a pan drags (_pan).
    function _clampPan() {
        if (_view.width < 8 || _view.height < 8)
            return
        var b = chart.bounds
        panX = Wld.clampPan(panX, b.x, chartWidth - b.x, zoom, coveredLeft, _visibleWidth())
        panY = Wld.clampPan(panY, b.y, stackHeight - b.y, zoom, 0, _view.height)
    }

    // The pan that keeps the world point under view point (vx, vy) there after a zoom from
    // `was` to the zoom now (Zoom.around), then kept by _clampPan.
    // A view's kept place (16 S102, S391): its pan, for the zoom it is shown at. The zoom step that
    // comes with a switch then keeps this pan: onZoomChanged pans around the middle only from the
    // zoom the view was placed for, which is this one.
    // A view placed somewhere (a kept pan, not a new view's (0, 0)) is not then moved to bring
    // its first bindings into view: that is for a new view (2.3), and the shown words change with
    // every switch.
    function placeView(x, y, percent) {
        _zoomWas = Math.max(0.01, percent / 100)
        panX = x
        panY = y
        _keepPlace = x !== 0 || y !== 0
    }
    property bool _keepPlace: false

    function _panAround(was, vx, vy) {
        var p = Zoom.around(was, zoom, panX, panY, vx, vy)
        panX = p.x
        panY = p.y
        _clampPan()
    }

    // A panel opened, closed or resized over the chart: the view keeps the chart in the part
    // not under it, and a found path that has gone under the panel comes out from under it
    // (16 S105).
    function _coverChanged() {
        _clampPan()
        var r = Zoom.bounds(foundPaths)
        if (!r)
            return
        var from = Wld.toView(r.x, zoom, panX)
        var to = Wld.toView(r.x + r.w, zoom, panX)
        var under = (coveredLeft > 0 && from < coveredLeft && to > 0)
                 || (coveredRight > 0 && to > _view.width - coveredRight && from < _view.width)
        if (under)
            Qt.callLater(_showFound)
    }

    // ---- reads for the items -------------------------------------------------

    // Runs one action and answers what it answered. A refusal or an error is said once, in the
    // status bar (`say`); a disabled action answers undefined and says nothing (80, 71 a).
    function run(id, args) {
        if (!act)
            return undefined
        var answer = act(id, args)
        if (_failed(answer) && say)
            say(String(answer.error !== undefined ? answer.error : answer.reason))
        return answer
    }
    function _failed(answer) {
        return !!answer && typeof answer === "object" && (answer.error !== undefined || !!answer.actionRefused)
    }

    function isBoxSelected(id) { return Select.hasBox(selection, id) }
    // Where an item a drag moves is drawn now (a box, a gate, a chip: D-16-MOVE-ANY).
    // FRAMES hook (pf9/frames): a frame's drag carries what is inside it (16 S342).
    function movedPlace(id, x, y) { return _frames.movedPlace(id, x, y) || FlowDrag.movedPlace(drag, id, x, y) }
    // One leader of chart_json's as drawn now (flow_leaders.js lineOf()), or null.
    function lineOf(l) { return Leaders.lineOf(l, nodes, lineLayout, movedPlace, _leaderRound, drag) }
    function isLeaderSelected(id) { return Select.hasLeader(selection, id) }
    function selectedSpine(id) { return Select.spineOf(selection, id) }
    // The middle of segment `segment` of leader `id` as drawn (a world point), or null: where
    // Add Straight Spine and Add Curved Spine put the spine (contract 3, MENUS).
    function leaderMid(id, segment) {
        var mid = Leaders.midOf(leaderLines, id, segment)
        if (mid)
            return mid
        var all = Leaders.leadersOf(chart)
        for (var i = 0; i < all.length; i++) {
            if (all[i].id === id)
                return Leaders.midOf([lineOf(all[i])].filter(function(m) { return !!m }), id, segment)
        }
        return null
    }
    function boxLight(id) { return Lights.boxState(shownLights, id) }
    function boxNote(id) { return Lights.boxNote(shownLights, id) }
    function connectionLight(id) { return Lights.connection(shownLights, id) }
    function gateLit(start, gate) { return Lights.gateLit(shownLights, start, gate === "folded" ? "mode" : gate) }
    function gateNote(start, gate) {
        if (gate === "folded")
            return Lights.gateText(shownLights, start, "mode") || Lights.gateText(shownLights, start, "claim")
                   || Lights.gateText(shownLights, start, "pause")
        return Lights.gateText(shownLights, start, gate)
    }
    // ---- Edit on the chart (16 S83-S92; contract edit-on-the-chart 2.3) ----------------------
    // The value open in place now, "<box id>:<key>" (the window gives it), or "".
    property string valueOpen: ""
    FontMetrics {
        id: _valueFont
        font.pixelSize: Values.FONT
    }
    function _measureValue(text) {
        return Math.ceil(_valueFont.advanceWidth(text)) + 1
    }

    // ---- chips (16 S102, 47 a; LG6) ----
    // A chip's words are 10 px on screen, a box's bold (FlowBox.qml, FlowGate.qml).
    FontMetrics {
        id: _chipBold
        font.pixelSize: 10
        font.bold: true
    }
    FontMetrics {
        id: _chipPlain
        font.pixelSize: 10
    }
    // The drawn chip of a box, a control box or a path's own gate at zoom `z`: {x, w} in chart
    // units, or null. The one owner of a chip's width: FlowBox and FlowGate draw at it
    // (chipWidthOf()) and the lines end at its edges (lineLayout). A box's chip keeps the box's
    // left edge, its padding at least its rounded end's (FlowBox.qml); a gate's keeps the
    // gate's; the folded "Mode · Claim" chip starts at its first gate and both its gates' ends
    // are on its edges, so the gate leader between them is under it.
    // The words' width as a Text lays them out (its implicitWidth: the advance, rounded up, and
    // one pixel), so a chip is as wide as FlowBox and FlowGate would make it.
    function _chipText(metrics, words) {
        return Math.ceil(metrics.advanceWidth(words)) + 1
    }
    function _chipsAt(z) {
        return function(node) { return _chipRect(node, z) }
    }
    function _chipRect(node, z) {
        if (!node || !layout)
            return null
        if (node.kind === "gate") {
            var gs = Cull.gatesOf(node.binding, Cull.modeName(chart, node.binding.mode), layout, true)
            for (var i = 0; i < gs.length; i++) {
                if (gs[i].gate === "folded" || gs[i].id === node.id)
                    return { x: gs[i].x, w: Values.chipWidth(_chipText(_chipPlain, Values.gateChipWords(gs[i])), z, 0) }
            }
            return null
        }
        if (node.kind !== "box" && node.kind !== "start" && node.kind !== "pending")
            return null
        var h = Math.min(Values.drawnHeight(node, layout, _measureValue, ownOf(node)), layout.box.h)
        return { x: node.x, w: Values.chipWidth(_chipText(_chipBold, Values.chipWords(node)), z, h / 2 * 0.6) }
    }
    // A row piece's points as drawn (flow_central.js rowPieces()): below the chip zoom the piece
    // leaving a control's box starts at its chip's edge (LG6).
    function piecePts(piece) {
        var n = chips && piece.prev === "" && piece.pts.length ? nodes[piece.start] : null
        var o = n ? Hit.outPoints(n, lineLayout)[0] : null
        if (!o)
            return piece.pts
        var out = piece.pts.slice()
        out[0] = { x: o.x, y: piece.pts[0].y }
        return out
    }
    // The width a box's or control box's chip is drawn at now (0: not a chip).
    function chipWidthOf(node) {
        var r = chips ? _chipRect(node, zoom) : null
        return r ? r.w : 0
    }
    // The width a gate's chip is drawn at now (0: not a chip): `g` a made gates entry.
    function gateChipWidthOf(g) {
        return chips && g ? Values.chipWidth(_chipText(_chipPlain, Values.gateChipWords(g)), zoom, 0) : 0
    }
    // A control box's own words after its device (FlowItems' ownLineOf: "<mode>'s own").
    function ownOf(n) {
        return Values.ownWords(n, chart ? chart.modes : null, qsTr("%1's own"))
    }
    // 16 S371 (L24 a): the rows each box's lines need once wrapped at the chosen sizes, told to
    // the editor where they differ from the chart's, so the layout gives the box their height
    // and the rows below keep clear. What was told is kept with the chart's figure it answered,
    // so the same difference is told once (no loop if the editor keeps another figure).
    property var _toldRows: ({})
    readonly property var _rowReads: [nodes, layout]
    on_RowReadsChanged: Qt.callLater(_tellRows)
    function _tellRows() {
        if (!editor || !layout || typeof editor.measuredRows !== "function")
            return
        var tell = {}
        var any = false
        // A path's own gates and the central boxes too (L24, 2.5): the rows their line takes at
        // the drawn width, against chart_json's `gate_rows` / `head_rows` (told only when given).
        var heads = _headRows()
        for (var hid in heads) {
            var hr = heads[hid]
            var htold = hr.need + "/" + hr.have
            if (hr.need === hr.have || _toldRows[hid] === htold)
                continue
            _toldRows[hid] = htold
            tell[hid] = hr.need
            any = true
        }
        for (var id in nodes) {
            var n = nodes[id]
            if (n.kind !== "box" && n.kind !== "start")
                continue
            var need = Math.max(Values.neededRows(n, layout, _measureValue, ownOf(n)), Values.ownRows(n))
            var have = Values.givenRows(n) || Values.ownRows(n)
            var told = need + "/" + have
            if (need === have || _toldRows[id] === told)
                continue
            _toldRows[id] = told
            tell[id] = need
            any = true
        }
        if (any)
            editor.measuredRows(JSON.stringify(tell))
    }
    // {id: {need, have}} for every own Mode and Claim gate and central box chart_json gives rows
    // for: the rows its line takes wrapped at its drawn width (flow_values.js lineRows()).
    function _headRows() {
        var out = {}
        var list = chart ? chart.bindings : []
        for (var j = 0; j < list.length; j++) {
            var b = list[j]
            if (!b.gate_rows)
                continue
            var kinds = ["mode", "claim"]
            for (var k = 0; k < 2; k++) {
                var g = Cull.gateNode(b, kinds[k], layout)
                if (g)
                    out[g.id] = { need: Values.lineRows(b.gates[kinds[k]].text, g.w, layout, _measureValue),
                                  have: b.gate_rows[kinds[k]] || 0 }
            }
        }
        var cs = chart ? (chart.central || []) : []
        for (var c = 0; c < cs.length; c++) {
            if (cs[c].head_rows === undefined || cs[c].kind === "pause")
                continue
            var cw = cs[c].size && cs[c].size.w > 0 ? cs[c].size.w : layout.box.w
            out["central/" + cs[c].id] = { need: Values.lineRows(cs[c].state ? cs[c].state.text : "", cw, layout, _measureValue),
                                           have: cs[c].head_rows }
        }
        return out
    }

    // ---- resize handles (16 S-resize, G2; contract 2.8) ----
    // The selected items as drawn, each with what a handle drag needs: [{id, rect {x, y, w, h},
    // min (flow_values.js minSize(): its title on one line)}]; none at the chip zoom (a chip is
    // not resized). Each shows its handles, and a drag on one resizes every selected item of its
    // type (LG10, 60 a, 61 a: the editor's box.resize of a selected item).
    readonly property var resizables: _resizablesOf(selection.boxIds, chips, made)
    function _resizablesOf(ids, chipsNow, madeNow) {
        if (!layout || chipsNow || !ids)
            return []
        var out = []
        for (var i = 0; i < ids.length; i++) {
            var r = _resizableOf(ids[i], madeNow)
            if (r)
                out.push(r)
        }
        return out
    }
    function _resizableOf(id, madeNow) {
        var n = nodes[id]
        if (n && (n.kind !== "pending" || !!n.binding.free)) {
            var c = n.kind === "box" ? null : n.binding.control
            var title = n.kind === "box" ? n.box.name : c ? (c.label || c.control || "") : ""
            return { id: id, min: Values.minSize(title, layout, _measureValue, 0),
                     rect: { x: n.x, y: n.y, w: Values.widthOf(n, layout),
                             h: Values.drawnHeight(n, layout, _measureValue, ownOf(n)) } }
        }
        var g = Cull.endNode(nodes, id, layout)
        if (g && g.kind === "gate") {
            var gt = g.gate === "mode" ? qsTr("Mode: %1").arg(Cull.modeName(chart, g.mode)) : qsTr("Claim")
            return { id: id, min: Values.minSize(gt, layout, _measureValue, 0),
                     rect: { x: g.x, y: g.y, w: g.w, h: g.h } }
        }
        for (var i = 0; i < madeNow.central.length; i++) {
            var cg = madeNow.central[i]
            if ("central/" + cg.id === id)
                return { id: id, min: Values.minSize(cg.title || "", layout, _measureValue, cg.rows.length),
                         rect: { x: cg.x, y: cg.y, w: cg.w, h: cg.h } }
        }
        return null
    }

    // The resize handle under a world point (a selected item's; first in the hit order, 2.8; the
    // last drawn first): {kind: "handle", handle, id, rect, min, x, y}, or null.
    function _handleHit(wx, wy) {
        for (var i = resizables.length - 1; i >= 0; i--) {
            var r = resizables[i]
            var h = Hit.handleAt(r.rect, wx, wy, 6 / zoom)
            if (h)
                return { kind: "handle", handle: h, id: r.id, rect: r.rect, min: r.min, x: wx, y: wy }
        }
        return null
    }

    // The value part under a world point (wx, wy), or null: {box, key, rect}.
    function valueHit(hit, wx, wy) {
        if (!hit || !hit.node || (hit.kind !== "box" && hit.kind !== "start") || !layout || chips)
            return null
        return Values.valueAt(hit.node, wx, wy, layout, _measureValue, ownOf(hit.node))
    }
    // A value's place in this item's pixels (the in-place editor sits there, in screen pixels,
    // so it follows scroll and zoom); the box's own place for a value it doesn't draw (an empty
    // text); null when the box isn't drawn.
    function valueRect(box, key) {
        var n = nodes[box]
        if (!n || !layout)
            return null
        var parts = Values.partRects(n, layout, _measureValue, ownOf(n))
        var r = { x: 0, y: 0, w: layout.box.w, h: layout.box.h }
        for (var i = 0; i < parts.length; i++) {
            if (parts[i].key === key) {
                r = parts[i]
                break
            }
        }
        return Qt.rect(_view.x + Wld.toView(n.x + r.x, zoom, panX), _view.y + Wld.toView(n.y + r.y, zoom, panY),
                       r.w * zoom, r.h * zoom)
    }

    // The path under the pointer (16 S102, S109): its start lights in the selection colour.
    property string hoverStart: ""
    // The resize handle under the pointer (flow_hit.js HANDLES), or "": the pointer shows the
    // side it changes, as it does while that handle is dragged (2.8). Read by the view's own
    // HoverHandler: a box under the pointer takes the hover from the chart's MouseArea.
    property string hoverHandle: ""
    readonly property int handleCursor: {
        var h = drag.kind === "resize" ? drag.handle : hoverHandle
        if (h === "n" || h === "s")
            return Qt.SizeVerCursor
        if (h === "e" || h === "w")
            return Qt.SizeHorCursor
        if (h === "nw" || h === "se")
            return Qt.SizeFDiagCursor
        if (h === "ne" || h === "sw")
            return Qt.SizeBDiagCursor
        return Qt.ArrowCursor
    }
    // A hit's path and tip: a central gate's point or a path's piece names its start (and the
    // row's tip), a control's box whose path runs through central gates names its own, a central
    // gate its tip only.
    function pathHit(hit) {
        if (hit.kind === "centralPoint") {
            var rows = hit.gate.rows || []
            for (var i = 0; i < rows.length; i++) {
                if (rows[i].start === hit.start)
                    return { start: hit.start, tip: String(rows[i].tip || "") }
            }
            return { start: hit.start, tip: "" }
        }
        if (hit.kind === "row")
            return { start: String(hit.start), tip: "" }
        if (hit.kind === "start" && hit.node && hit.node.binding && hit.node.binding.through)
            return { start: hit.node.id, tip: "" }
        if (hit.kind === "central")
            return { start: "", tip: String(hit.gate.tip || "") }
        return { start: "", tip: "" }
    }
    function centralLit(start, kind) { return Lights.gateLit(shownLights, start, kind) }
    function centralNote(start, kind) { return Lights.gateText(shownLights, start, kind) }
    function isFound(id) { return !!_live.foundIds[id] }
    // A box's or gate's live words are `w` wide now (0: none).
    function setWords(key, w) {
        if ((liveWords[key] || 0) === w)
            return
        var next = _copy(liveWords)
        if (w > 0)
            next[key] = w
        else
            delete next[key]
        _setWords = next
    }

    // The order number on a leader whose point has two or more (16 S81).
    function numberOf(l) { return Cull.numberOf(nodes, l) }
    // The name beside that leader's point, which its number sits past.
    function pointLabelOf(l) { return Cull.pointLabelOf(nodes, l) }

    // "", "ok" or "refused": a leader drawn or an end dragged, or a drop, over this box.
    function targetOf(id) {
        if ((drag.kind === "draw" || drag.kind === "end") && drag.to === id)
            return drag.refused !== "" ? "refused" : "ok"
        if (_dropTarget && _dropTarget.ok && _dropTarget.onto === id)
            return "ok"
        return ""
    }

    // ---- hits and gestures (chart units; `x, y` of a hit are world places) ---

    // What is under the world point: the leaders' handles and lines over the boxes' hits
    // (flow_leaders.js hitOver(): point, end handle, spine, box, then leader).
    function hitAt(wx, wy) {
        return _handleHit(wx, wy) || Leaders.hitOver(_baseHit(wx, wy), leaderLines, selection, zoom, wx, wy, chips)
    }

    // What lies under the world point with no leader counted: what a dragged end or a drawn line
    // can be let go on.
    function _baseHit(wx, wy) {
        return Cull.hitAt(made, _hitLayout, zoom, wx, wy, chips)
    }

    // Where a spine or a free end lands (L12): on the grid with Snap to Grid, on the boxes' edges,
    // their points and the other spines' x and y with Snap to Entities, and on a ruler guide; Ctrl
    // held skips it (07 S142).
    function _snapLeader(wx, wy, leader) {
        return Snap.snapPlace({ x: wx, y: wy }, Leaders.snapTargets(made.nodes, leaderLines, lineLayout, leader),
                              gridSize, snapOn, snapEntOn, _guides.offHeld, Snap.REACH_PX / zoom, _guides.shown)
    }

    function pressAt(wx, wy, add) {
        var hit = hitAt(wx, wy)
        _pressAdd = add
        var p = FlowDrag.press(hit, !!(editor && editor.running), selection, chart.modes, add, wx, wy, zoom)
        _setDrag = p.drag
        _runCall(p.call)
        // A press on a value while stopped edits it in place, after the select, when it ends as a
        // click (16 S83; the user, question 45 a: a press that turns into a drag only moves the box).
        _pressValue = add || !editor || editor.running ? null : valueHit(hit, wx, wy)
    }

    function dragTo(wx, wy) {
        if (drag.kind === "draw" || drag.kind === "end") {
            // A line follows the pointer; over a box's way in (or an out point the other way) that
            // point is ringed green, red when checkConnection refuses it (16 S79); over empty
            // chart a free end lands where the snap puts it (L5, L12).
            var under = _baseHit(wx, wy)
            var cand = FlowDrag.candidate(drag, under, layout, chart.modes)
            var at = cand ? { x: wx, y: wy } : _snapLeader(wx, wy, drag.leader || "")
            var s = FlowDrag.overEmpty(FlowDrag.pointer(drag, at.x, at.y), under.kind === "chart")
            if ((cand ? cand.to : "") !== drag.to || (cand && cand.point !== drag.point)) {
                // The path's order first (a gate leader's ends, no skipping gates: 37 a), then
                // checkConnection.
                var refused = FlowDrag.refusalFor(drag, cand, function(f, pt, t) {
                    return editor ? editor.checkConnection(f, pt, t) : ""
                })
                s = FlowDrag.over(s, cand, refused)
            }
            _setDrag = s
        } else if (drag.kind === "resize") {
            // The dragged side or corner snaps as a move does (2.8).
            var rp = _snapLeader(wx, wy, "")
            _setDrag = FlowDrag.resizeTo(drag, rp.x, rp.y)
        } else if (drag.kind === "spine") {
            var p = _snapLeader(wx, wy, drag.leader)
            _setDrag = FlowDrag.pointer(drag, p.x, p.y)
        } else if (drag.kind === "move") {
            // GRID hook (D-16-NO-BANDS): the grabbed item's top left snaps; the selection keeps its shape.
            var at = _guides.snapMove(drag, wx, wy)
            var moved = FlowDrag.moveTo(drag, at.x, at.y)
            // Off the chart the selected boxes become a system drag for Mine's headings (16 S205):
            // no box.move runs, the canvas lets go of its own drag.
            if (FlowDrag.handsOver(moved, selection.boxIds.length, _outside(wx, wy))) {
                _setDrag = FlowDrag.idle()
                _selectionDrag.start(selection.boxIds)
                return
            }
            _setDrag = moved
        } else if (drag.kind === "band") {
            _setDrag = FlowDrag.bandTo(drag, wx, wy)
        }
    }

    // `alt`: Alt is held as the mouse is let go; a resize then does the opposite of Options ›
    // Auto-Adjust Items While Resizing (LG8, 58 a).
    function release(alt) {
        // GRID hook (D-16-NO-BANDS): on the guide line it showed, before FlowDrag.finishMove.
        var d = FlowDrag.withInvert(_guides.finishMove(drag), !!alt)
        _setDrag = FlowDrag.idle()
        var top = d.kind === "band" ? { x: Math.min(d.x0, d.x), y: Math.min(d.y0, d.y) } : null
        var bottom = d.kind === "band" ? { x: Math.max(d.x0, d.x), y: Math.max(d.y0, d.y) } : null
        _runCall(FlowDrag.release(d, _pressAdd, selection.boxIds.length, top, bottom))
        // A click on a value (no move past the drag threshold, FlowDrag START_PX) opens it in place.
        var v = _pressValue
        _pressValue = null
        if (v && d.kind === "move" && !d.started)
            run("box.value.edit", { box: v.box, value: v.key })
    }

    // Esc during a drag drops it: no call, no line left (16 S78).
    function cancelDrag() {
        if (drag.kind === "")
            return false
        _setDrag = FlowDrag.idle()
        return true
    }

    function doubleAt(wx, wy) {
        _setDrag = FlowDrag.idle()
        var hit = hitAt(wx, wy)
        // A double-click on a value edits it in place (its first click did); away from the values it
        // opens the settings window (16 S83).
        if (valueHit(hit, wx, wy))
            return
        _runCall(FlowDrag.doubleClick(hit))
    }

    // The chart's own menu works anywhere in the view (16 S15, S337,
    // D-16-NO-EMPTY-MENU): any empty point is empty chart, so Insert is offered
    // there too.
    function menuAt(wx, wy, item, ix, iy) {
        var ctx = FlowDrag.menuContext(hitAt(wx, wy))
        return ctx ? _menu.openFor(ctx, item, ix, iy) : false
    }

    // ---- drops from the Action Library (16 S200, S202, S203) ------------------

    // The key of the row a drag or drop event carries ("" for anything else): read from
    // the payload, so a row from the panel and from the Action Library window are one drag.
    function dragName(event) {
        return LibraryDrag.item(event)
    }

    // The target under view point (vx, vy) for a row named `name`; kept for the
    // highlight. Answers {ok, onto}.
    function dropCheck(name, vx, vy) {
        var w = _toWorld(vx, vy)
        var hit = hitAt(w.x, w.y)
        _dropTarget = FlowDrag.dropTarget(name, hit, editor && editor.running,
                                          function(n, onto) { return editor ? editor.checkInsert(n, onto) : "x" })
        _dropAt = hit
        return _dropTarget
    }

    function dropAt(name, vx, vy) {
        var t = dropCheck(name, vx, vy)
        var hit = _dropAt
        dropLeave()
        // GRID hook (D-16-NO-BANDS): its top left on the grid while Snap to Grid is on.
        var top = _guides.dropPlace(hit.x - layout.box.w / 2, hit.y - layout.box.h / 2)
        var call = FlowDrag.finishDrop(name, t, top.x, top.y)
        var answer = _runCall(call)
        return call !== null && !_failed(answer)
    }

    function dropLeave() {
        _dropTarget = null
        _dropAt = null
    }

    // ---- drops from the Setup tree (16 S200, S204; D-Q7 a) ---------------------------

    // The {device, control} a drag or drop event's source carries (FlowSetupPanel.qml), or null.
    function setupControlOf(event) {
        var c = event && event.source ? event.source.setupControl : null
        return c && c.device !== undefined && c.control !== undefined ? c : null
    }

    // The target under view point (vx, vy) for the control: a box's way in, where the editor
    // would connect it (checkFromSetup, S190). Kept for the highlight. Answers {ok, target}.
    function setupCheck(control, vx, vy) {
        var w = _toWorld(vx, vy)
        var hit = hitAt(w.x, w.y)
        var t = FlowDrag.setupTarget(control, hit, editor && editor.running,
                                     function(d, c, to) { return editor ? editor.checkFromSetup(d, c, to) : "x" })
        // The box lights as a library drop's target does (targetOf).
        _dropTarget = { ok: t.ok, onto: t.target }
        _dropAt = null
        return t
    }

    function setupDropAt(control, vx, vy) {
        var t = setupCheck(control, vx, vy)
        dropLeave()
        var call = FlowDrag.finishSetupDrop(control, t)
        _runCall(call)
        return call !== null
    }

    // ---- a control from the Setup tree onto empty chart (16 S63, D-16-FREE-CONTROL) ----

    // The Setup row id a drag or drop event carries ("" for anything else): the same drag as
    // above carries it in `flowControl` (FlowSetupPanel.qml).
    function controlName(event) {
        var source = event ? event.source : null
        return source && source.flowControl !== undefined ? String(source.flowControl) : ""
    }

    // A control can be let go on empty chart, anywhere, while the profile is stopped.
    function controlCheck(vx, vy) {
        var w = _toWorld(vx, vy)
        var hit = hitAt(w.x, w.y)
        return !(editor && editor.running) && hit.kind === "chart"
    }

    // Its free control box goes where it was let go, its middle under the pointer,
    // in the mode the status bar shows (Rust's, answer 13 a).
    function controlDropAt(row, vx, vy, snapOff) {
        if (row === "")
            return false
        var w = _toWorld(vx, vy)
        var hit = hitAt(w.x, w.y)
        // GRID hook (D-16-NO-BANDS): its top left on the grid while Snap to Grid is on, unless Ctrl
        // was held at the drop (`snapOff`).
        var top = _guides.dropPlace(hit.x - layout.box.w / 2, hit.y - layout.box.h / 2, !!snapOff)
        var call = editor && editor.running ? null : FlowDrag.finishControlDrop(row, hit, top.x, top.y)
        _runCall(call)
        return call !== null
    }

    // ---- inside ------------------------------------------------------------------

    function _runCall(call) {
        return call ? run(call.id, call.args) : undefined
    }

    function _copy(o) {
        var out = {}
        for (var k in o)
            out[k] = o[k]
        return out
    }

    function _viewRect() {
        return { x: Wld.fromView(0, zoom, panX), y: Wld.fromView(0, zoom, panY),
                 w: _view.width / zoom, h: _view.height / zoom }
    }

    // The view point of world point (wx, wy): a world place drawn over the view (a tip).
    function worldToView(wx, wy) {
        return { x: Wld.toView(wx, zoom, panX), y: Wld.toView(wy, zoom, panY) }
    }

    // The world point at view point (vx, vy): the pointer on the chart, a drop.
    function _toWorld(vx, vy) {
        return { x: Wld.fromView(vx, zoom, panX), y: Wld.fromView(vy, zoom, panY) }
    }

    // Whether a chart place (wx, wy) is outside the chart's view.
    function _outside(wx, wy) {
        var v = worldToView(wx, wy)
        return v.x < 0 || v.y < 0 || v.x > _view.width || v.y > _view.height
    }

    // A resize keeps a fifth of the view on the chart, once the new size has settled.
    function _viewResized() {
        _recull(false)
        if (_ready)
            Qt.callLater(_clampPan)
    }

    function _recull(force, zoomOut) {
        if (!_ready)
            return
        var v = _viewRect()
        if (!force && _cullFor.rect && Cull.inside(v, _cullFor.rect))
            return
        _cullFor.rect = zoomOut ? Cull.zoomMargin(v) : Cull.margin(v)
        if (!_madeAt || Cull.visible(chart, nodes, _cullFor.rect, layout, chips).key !== made.key)
            _madeAt = { rect: _cullFor.rect, chart: chart, chips: chips }
    }

    // Zooms to `next` percent keeping the world point under view point (vx, vy) there
    // (the Device Mapping Editor's zoomAt, VkbRigFace.qml): read at the old zoom, put back at
    // the new one, past the chart's edges too; only _clampPan's fifth holds it.
    function _zoomTo(next, vx, vy) {
        if (next === percent)
            return
        var was = zoom
        var p = { x: panX, y: panY }
        run("zoom", { percent: next })
        // onZoomChanged kept the view's middle; the pointer's point wins.
        var q = Zoom.around(was, zoom, p.x, p.y, vx, vy)
        panX = q.x
        panY = q.y
        _clampPan()
    }

    // The wheel (16 S336, D-16-WHEEL-ZOOM): plain zooms at the pointer by the smooth factor
    // wheelBase^delta (the Device Mapping Editor's, RigPointerArea.qml); Shift scrolls
    // across; Ctrl scrolls up and down (the canvas is one plane, 16 S104). A
    // touchpad's sideways-only event scrolls across. `wheel.x, wheel.y` are view pixels.
    function _wheel(wheel) {
        var sideways = !wheel.angleDelta.y && wheel.angleDelta.x
        if (!(wheel.modifiers & (Qt.ControlModifier | Qt.ShiftModifier)) && !sideways) {
            var dy = wheel.pixelDelta && wheel.pixelDelta.y ? wheel.pixelDelta.y : wheel.angleDelta.y
            if (!dy)
                return
            // From what the wheel asked for last while the zoom is still its rounding.
            var from = Math.round(_wheelWant * 100) === percent ? _wheelWant : zoom
            var z = layout.zoom
            _wheelWant = Math.max(z.min / 100, Math.min(z.max / 100, from * Math.pow(wheelBase, dy)))
            _zoomTo(Zoom.clamp(_wheelWant * 100, layout), wheel.x, wheel.y)
            panEnded()
            return
        }
        var steps = -(wheel.angleDelta.y || wheel.angleDelta.x) / 120
        var by = steps * layout.box.h * zoom
        if ((wheel.modifiers & Qt.ShiftModifier) || sideways)
            panX -= by
        else
            panY -= by
        _clampPan()
        panEnded()
    }

    Keys.onPressed: function(event) {
        if (event.key === Qt.Key_Escape) {
            // FRAMES hook (pf9/frames): Esc drops a frame's drawing, drag or rename first.
            if (!_frames.cancel() && !cancelDrag())
                run("select.none", {})
            event.accepted = true
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (selection.boxIds.length === 1)
                run("box.edit", { box: selection.boxIds[0] })
            event.accepted = true
        } else if (event.key === Qt.Key_F2) {
            // F2 renames the selected frame (FRAMES hook, pf9/frames, 16 S342), else edits the
            // one selected box's first value in place (16 S83).
            if (!_frames.renameSelected() && selection.boxIds.length === 1)
                run("box.value.edit", { box: selection.boxIds[0] })
            event.accepted = true
        } else if (event.key === Qt.Key_Space) {
            // Held: a left-drag pans, with an open hand (16 S338).
            if (!event.isAutoRepeat)
                spaceHeld = true
            event.accepted = true
        }
    }

    Keys.onReleased: function(event) {
        if (event.key === Qt.Key_Space && !event.isAutoRepeat) {
            spaceHeld = false
            event.accepted = true
        }
    }

    FlowLive {
        id: _live
        canvas: _canvas
    }

    FlowRulers {
        id: _rulerTop
        x: _rulerLeft.width
        width: parent.width - x
        height: 18
        // The rulers read world places: the view's left edge on the world, at the zoom.
        offset: -_canvas.panX
        zoom: _canvas.zoom
    }
    FlowRulers {
        id: _rulerLeft
        vertical: true
        y: _rulerTop.height
        width: 26
        height: parent.height - y
        offset: -_canvas.panY
        zoom: _canvas.zoom
    }

    // The view: a clipped window on the world, with no scroll bars (the Device Mapping Editor's
    // viewport, VkbRigFace.qml; 16 S338). The whole of it takes clicks at every pan and zoom.
    Item {
        id: _view
        objectName: "flowCanvasView"
        x: _rulerLeft.width
        y: _rulerTop.height
        width: parent.width - x
        height: parent.height - y
        clip: true
        onWidthChanged: _canvas._viewResized()
        onHeightChanged: _canvas._viewResized()

        Rectangle {
            anchors.fill: parent
            color: Style.bgWell
        }

        MouseArea {
            id: _mouse
            objectName: "flowCanvasMouse"
            property string noAction: "Each gesture on the chart runs its own declared flowEditor action through act()."
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            hoverEnabled: true
            onPressed: function(mouse) {
                _canvas.forceActiveFocus()
                var w = _canvas._toWorld(mouse.x, mouse.y)
                if (mouse.button === Qt.RightButton) {
                    _canvas.menuAt(w.x, w.y, _mouse, mouse.x, mouse.y)
                    return
                }
                _canvas.pressAt(w.x, w.y, (mouse.modifiers & Qt.ControlModifier) !== 0)
            }
            onPositionChanged: function(mouse) {
                // GRID hook (D-16-NO-BANDS): Ctrl held during a drag skips snapping (07 S142).
                _guides.offHeld = (mouse.modifiers & Qt.ControlModifier) !== 0
                var w = _canvas._toWorld(mouse.x, mouse.y)
                if (_canvas.drag.kind !== "") {
                    _canvas.dragTo(w.x, w.y)
                    _tips.leave()
                    return
                }
                var hit = _canvas.hitAt(w.x, w.y)
                var path = _canvas.pathHit(hit)
                _canvas.hoverStart = path.start
                _canvas.hoverLeader = Leaders.leaderOfHit(hit)
                _tips.hover(hit.kind === "leader" ? _canvas.connectionLight(hit.leader).tip : path.tip,
                            mouse.x, mouse.y)
            }
            onExited: {
                _canvas.hoverStart = ""
                _canvas.hoverLeader = ""
                _tips.leave()
            }
            onReleased: function(mouse) {
                if (mouse.button === Qt.LeftButton)
                    _canvas.release((mouse.modifiers & Qt.AltModifier) !== 0)
            }
            onDoubleClicked: function(mouse) {
                var w = _canvas._toWorld(mouse.x, mouse.y)
                if (mouse.button === Qt.LeftButton)
                    _canvas.doubleAt(w.x, w.y)
            }
            onWheel: function(wheel) { _canvas._wheel(wheel) }
        }

        HoverHandler {
            objectName: "flowCanvasHandleHover"
            onPointChanged: {
                var w = _canvas._toWorld(point.position.x, point.position.y)
                var h = hovered ? _canvas._handleHit(w.x, w.y) : null
                _canvas.hoverHandle = h ? h.handle : ""
            }
            onHoveredChanged: if (!hovered) _canvas.hoverHandle = ""
        }
        Item {
            id: _world
            objectName: "flowCanvasWorld"
            // The world's (0, 0) at the view's (panX, panY), scaled by the zoom from there (the
            // Device Mapping Editor's world item): an item anywhere on the world, left of or
            // above the origin too, is drawn at its world point.
            x: _canvas.panX
            y: _canvas.panY
            width: _canvas.chartWidth
            height: _canvas.stackHeight
            scale: _canvas.zoom
            transformOrigin: Item.TopLeft

            // GRID hook (D-16-NO-BANDS): the grid, the world's first child, behind every item and
            // the frames.
            FlowGrid { canvas: _canvas }

            // FRAMES hook (pf9/frames, D-16-FRAMES): the labelled frames, just over the grid, so
            // every item FlowItems draws is drawn over them. FlowItems draws at world points from
            // the world's (0, 0) (D-16-NO-BANDS), and so do the frames. A frame is never dimmed
            // (Show Only a Mode).
            FlowFrames {
                id: _frames
                anchors.fill: parent
                canvas: _canvas
                frames: Frames.framesOf(_canvas.chart)
                selectedIds: Frames.selectedOf(_canvas.editor ? _canvas.editor.selectionJson : "")
                zoom: _canvas.zoom
                minSize: _canvas.layout.box
                // The area that takes clicks, on the world: the whole view (viewRect).
                areaX: _canvas.viewRect.x
                areaY: _canvas.viewRect.y
                areaWidth: _canvas.viewRect.w
                areaHeight: _canvas.viewRect.h
            }

            // Every item, at its world point (FlowItems.qml), over the frames.
            FlowItems {
                canvas: _canvas
                modes: _canvas.chart.modes
                made: _canvas.made
                layout: _canvas.layout
                chips: _canvas.chips
                window: _canvas.viewRect
            }

            // Each selected item's resize handles (16 S-resize, G2; LG10), hidden while they are
            // moved; the dragged one draws its new size.
            Repeater {
                model: _canvas.drag.kind === "move" && _canvas.drag.started ? [] : _canvas.resizables
                delegate: FlowResizeHandles {
                    required property var modelData
                    itemId: modelData.id
                    rect: modelData.rect
                    dragRect: _canvas.drag.kind === "resize" && _canvas.drag.started && _canvas.drag.id === modelData.id
                              ? _canvas.drag.rect : null
                    zoom: _canvas.zoom
                }
            }

            // The line a draw drag shows (16 S78, L5), red over a refused target (16 S79).
            FlowLeader {
                objectName: "flowDragLine"
                visible: _canvas.drag.kind === "draw" && _canvas.drag.started
                preview: true
                refused: _canvas.drag.kind === "draw" && _canvas.drag.refused !== ""
                layout: _canvas.layout
                zoom: _canvas.zoom
                pts: Leaders.previewOf(_canvas.drag, _canvas.nodes, _canvas.layout)
            }

            // The point a drawn line or a dragged end would be let go on, ringed green, red when
            // refused (L5).
            Rectangle {
                objectName: "flowDragTarget"
                readonly property var ring: (_canvas.drag.kind === "draw" || _canvas.drag.kind === "end")
                                            && _canvas.drag.to ? _canvas.drag.ring : null
                readonly property bool refused: !!ring && _canvas.drag.refused !== ""
                visible: !!ring
                width: 12 / _canvas.zoom
                height: width
                radius: width / 2
                x: ring ? ring.x - width / 2 : 0
                y: ring ? ring.y - height / 2 : 0
                color: "transparent"
                border.color: refused ? Style.danger : Style.ok
                border.width: 2 / _canvas.zoom
            }

            // The selection band (16 S82).
            Rectangle {
                objectName: "flowBand"
                visible: _canvas.drag.kind === "band" && _canvas.drag.started
                x: Math.min(_canvas.drag.x0 || 0, _canvas.drag.x || 0)
                y: Math.min(_canvas.drag.y0 || 0, _canvas.drag.y || 0)
                width: Math.abs((_canvas.drag.x || 0) - (_canvas.drag.x0 || 0))
                height: Math.abs((_canvas.drag.y || 0) - (_canvas.drag.y0 || 0))
                color: Style.infoFill
                opacity: 0.35
                border.color: Style.accent
            }

            // Where a library row dropped on empty chart lands (16 S200, S202).
            Rectangle {
                objectName: "flowDropGhost"
                readonly property bool on: !!_canvas._dropTarget && _canvas._dropTarget.ok
                                           && _canvas._dropTarget.onto === "" && !!_canvas._dropAt
                // GRID hook (D-16-NO-BANDS): where the drop lands, on the grid while Snap to Grid is on.
                readonly property var landing: on ? _guides.dropPlace(_canvas._dropAt.x - width / 2, _canvas._dropAt.y - height / 2)
                                              : ({ x: 0, y: 0 })
                visible: on
                x: landing.x
                y: landing.y
                width: _canvas.layout.box.w
                height: _canvas.layout.box.h
                radius: height / 2
                color: "transparent"
                border.color: Style.accent
                border.width: 2
            }
        }
    }

    // GRID hook (D-16-NO-BANDS): the ruler guides, the move's guide lines and their gestures, over
    // the rulers and the view (a press elsewhere goes on to the chart below).
    FlowGuides {
        id: _guides
        canvas: _canvas
        view: _view
    }

    // Panning (16 S338): a middle-drag anywhere, or Space + left-drag, moves the
    // view; the pointer is a closed hand during the drag and an open hand with
    // Space held before it (copied from the Device Mapping Editor, 07 S14). Only
    // the middle button is taken until Space is held, so a left click, a drag, a
    // right click and the wheel reach the chart below. The chart follows the pointer
    // exactly, past its edges too, with no hold while the drag goes (VkbRigFace.qml's pan);
    // letting go keeps a fifth of the view on the chart (_clampPan).
    MouseArea {
        id: _pan
        objectName: "flowCanvasPan"
        property string noAction: "Only pans the view; the zoom is the flowEditor.zoom action."
        anchors.fill: _view
        acceptedButtons: _canvas.spaceHeld || pressed ? (Qt.LeftButton | Qt.MiddleButton) : Qt.MiddleButton
        preventStealing: true
        cursorShape: pressed ? Qt.ClosedHandCursor : (_canvas.spaceHeld ? Qt.OpenHandCursor : _canvas.handleCursor)
        property real grabX: 0
        property real grabY: 0
        property real startX: 0
        property real startY: 0
        onPressed: function(mouse) {
            _canvas.forceActiveFocus()
            grabX = _canvas.panX
            grabY = _canvas.panY
            startX = mouse.x
            startY = mouse.y
        }
        onPositionChanged: function(mouse) {
            if (!pressed)
                return
            _canvas.panX = grabX + mouse.x - startX
            _canvas.panY = grabY + mouse.y - startY
        }
        onReleased: { _canvas._clampPan(); _canvas.panEnded() }
        onCanceled: { _canvas._clampPan(); _canvas.panEnded() }
    }

    // A drag is taken whole where it enters (16 S202, S204): the point it enters on lights only
    // when it can drop there, and each later point takes or refuses it, so a drag that enters
    // over a box can still drop on empty chart. A refused DragEnter would put the area on Qt's
    // ignore list for as long as the pointer stays inside it (QQuickDeliveryAgent: no more
    // moves, no drop). The keys say the drag carries a library row.
    DropArea {
        objectName: "flowLibraryDrop"
        anchors.fill: _view
        keys: [_canvas.dragKey]
        onEntered: function(drag) {
            _canvas.dropCheck(_canvas.dragName(drag), drag.x, drag.y)
            drag.accepted = true
        }
        onPositionChanged: function(drag) {
            drag.accepted = _canvas.dropCheck(_canvas.dragName(drag), drag.x, drag.y).ok
        }
        onExited: _canvas.dropLeave()
        onDropped: function(drop) {
            if (_canvas.dropAt(_canvas.dragName(drop), drop.x, drop.y))
                drop.accept()
        }
    }

    // A Setup control onto a box's way in (S204), or onto empty chart where it places its free
    // control box (S63, D-16-FREE-CONTROL).
    DropArea {
        objectName: "flowSetupDrop"
        anchors.fill: _view
        keys: [_canvas.setupKey]
        // Taken whole where it enters, as the library drop above, when it carries a control.
        onEntered: function(drag) {
            _canvas.setupCheck(_canvas.setupControlOf(drag), drag.x, drag.y)
            drag.accepted = _canvas.setupControlOf(drag) !== null || _canvas.controlName(drag) !== ""
        }
        onPositionChanged: function(drag) {
            drag.accepted = _canvas.setupCheck(_canvas.setupControlOf(drag), drag.x, drag.y).ok
                            || _canvas.controlCheck(drag.x, drag.y)
        }
        onExited: _canvas.dropLeave()
        onDropped: function(drop) {
            if (_canvas.setupDropAt(_canvas.setupControlOf(drop), drop.x, drop.y)
                    || _canvas.controlDropAt(_canvas.controlName(drop), drop.x, drop.y,
                                             _guides.offAtDrop(drop)))  // GRID hook (D-16-NO-BANDS): Ctrl at the drop
                drop.accept()
        }
    }

    // The selected boxes' drag off the chart (S205); started by dragTo.
    FlowSelectionDrag {
        id: _selectionDrag
    }

    FlowCanvasTips {
        id: _tips
        anchors.fill: parent
        canvas: _canvas
        view: _view
    }

    FlowCanvasMenu {
        id: _menu
        canvas: _canvas
    }
}
