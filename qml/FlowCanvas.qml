// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_select.js" as Select
import "flow_zoom.js" as Zoom
import "flow_drag.js" as FlowDrag
import "flow_lights.js" as Lights
import "flow_frames.js" as Frames // FRAMES hook (pf9/frames)

// The Binding Flow Editor's canvas (16 S67-S82, S96, S99, S102-S113, S200-S203):
// the rulers, the mode lanes, the boxes, gates and connections, the right-click
// menu, the wheel, the drags, Esc and Enter; press to find and the live lights
// are FlowLive.qml's, the tips at the pointer FlowCanvasTips.qml's.
// Hosted by WindowBindingFlowEditor.qml (EDFRAME), which gives it:
//   editor   the window's FlowEditor (reads chartJson, selectionJson, lightsJson,
//            foundJson, statusJson, zoomPercent, running, paused, setupJson;
//            calls the reads checkConnection, checkInsert, laneTitle,
//            insertMenu and pressFound)
//   act      function(id, args): runs "flowEditor." + id (R2). Every gesture
//            here runs a declared id; nothing here changes the profile itself.
// and calls zoomFit(), zoomToSelection(), zoomStep(sign) and bringIntoView(ids).
// Every x, y sent is a drawn place in chart units, the lane's own scroll undone
// (R4). Only what is in view is made (16 S103, flow_cull.js).
Item {
    id: _canvas
    objectName: "flowCanvas"

    property var editor: null
    property var act: null
    // The right-click menu (FlowCanvasMenu.qml): its rows' model by context.
    readonly property alias menu: _menu

    // The drag key the Action Library rows carry (EDFRAME): the DropArea's filter.
    // Their drag is Drag.Internal (no mime data); the name is the item's `flowItem`.
    readonly property string dragKey: "application/x-gremlin-flow-item"
    // The drag key a Setup tree control row carries (16 S63, D-16-FREE-CONTROL); its row id
    // ("<device>/<control>") is the dragged item's `flowControl`.
    readonly property string controlKey: "application/x-gremlin-flow-control"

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
    // A lane title's size, chart units: 12, and below 60% zoom kept readable on
    // screen up to what the lane's head holds (flow_layout LANE_HEAD 40).
    readonly property int titlePx: chips ? Math.min(24, Math.round(12 / zoom)) : 12
    // A lane's title row, in chart units: its text and padding (FlowLane).
    readonly property real titleRow: _titleProbe.implicitHeight + 8
    readonly property var frames: Cull.laneFrames(chart, _view.height / zoom, titleRow)
    readonly property real stackHeight: Cull.stackHeight(chart, frames)
    // How far the chart scrolls across: as far as anything drawn reaches
    // (flow_cull.js chartRight(): the boxes, the live words, a found frame, a
    // loop's moved uprights), so nothing is cut at its right edge
    // (16 S105, S109), and at least the view.
    readonly property real chartWidth: _widthAt(zoom)

    // State the gestures assign is kept in plain properties that are never
    // bound (`_set*`; a binding there would be overwritten by the first
    // assignment) and read through the readonly ones beside them.
    property var _setScrolls
    property var _setDrag
    // Each lane's own scroll, chart units, by lane index (16 S104).
    readonly property var laneScrolls: _setScrolls || ({})
    // The grown view and lane windows what is made was made for (set by
    // _recull), and what is made now per lane (flow_cull.js visible()): it
    // follows the chart and the zoom, and is made again only when the view or a
    // lane's scroll leaves the grown windows (16 S103). The connections that
    // cross lanes follow every scroll.
    property var _madeFor: null
    readonly property var made: _madeFor ? Cull.visible(chart, nodes, _madeFor.lanes, layout, chips) : []
    readonly property var crossed: Cull.crossings(chart, nodes, frames, _scrolls(), _madeFor ? _madeFor.view : null,
                                                  layout)
    readonly property var drag: _setDrag || FlowDrag.idle()
    // The view in chart units of the drawn stack, and each lane's part of it in
    // the lane's chart places (null: out of view): what a Shape is clipped to
    // (flow_cull.js meets()).
    readonly property var viewRect: ({ x: _view.contentX / zoom, y: _view.contentY / zoom,
                                       w: _view.width / zoom, h: _view.height / zoom })
    readonly property var laneWindows: Cull.windows(frames, _scrolls(), viewRect, 0)
    // The width of an unpinned, open side panel drawn over the chart's left or right edge
    // (16 S105: "into view" means the part of the chart you can see, not the part under a panel).
    // The window sets them from its panels; a pinned panel narrows the chart itself.
    property real coveredLeft: 0
    property real coveredRight: 0
    // A panel that closes gives its room back: the scroll comes back inside the chart.
    onCoveredRightChanged: if (_ready) _scrollTo(_view.contentX, _view.contentY)
    property bool _ready: false
    property var _pressHit: null
    property bool _pressAdd: false
    property var _dropTarget: null
    property var _dropAt: null

    // The live layer's record and found control (FlowLive.qml).
    readonly property var shownLights: _live.shown
    // The live words' drawn widths, chart units, by box id or "<start>/<gate>"
    // (the lane's boxes and gates set them, setWords()), and where they are
    // drawn (flow_cull.js wordRects(): a found frame and a loop's uprights keep
    // clear of them, 16 S79, S105, S109).
    property var _setWords
    readonly property var liveWords: _setWords || ({})
    readonly property var wordRects: Cull.wordRects(made, liveWords, layout)
    // The found control's paths (16 S105): [{start, lane, x, y, w, h}], chart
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
    readonly property var _reachReads: [chart, made, wordRects, foundPaths]
    on_ReachReadsChanged: Qt.callLater(_measureReach)
    // The zoom the view was last placed for (assigned, never bound).
    property real _zoomWas: 0

    focus: true
    activeFocusOnTab: true

    onFramesChanged: {
        _clampScrolls()
        _recull(false)
    }
    onLaneScrollsChanged: _recull(false)
    // A zoom from anywhere (the menu, another program) keeps the chart point in
    // the view's middle where it was; the wheel and the fits then place the view
    // themselves (16 S101).
    onZoomChanged: {
        var was = _zoomWas
        _zoomWas = zoom
        if (_ready && was > 0) {
            var p = Zoom.around(was, zoom, _view.contentX, _view.contentY, _view.width / 2, _view.height / 2)
            _scrollTo(p.x, p.y)
        }
        _recull(true)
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

    // FRAMES hook (pf9/frames, 16 S336): Insert › Frame; the next drag on the chart draws it.
    function startFrame() {
        _frames.startDrawing()
    }

    function zoomStep(sign) {
        _zoomTo(Zoom.step(percent, sign, layout), _view.width / 2, _view.height / 2)
    }

    function zoomFit() {
        run("zoom", { percent: Zoom.fit(chart.size.w, chart.size.h, _visibleWidth(), _view.height, layout) })
        _view.contentX = 0
        _view.contentY = 0
    }

    function zoomToSelection() {
        var r = bringIntoView(selection.boxIds)
        if (!r)
            return
        var pad = layout.box.h
        var area = { x: r.x - pad, y: r.y - pad, w: r.w + 2 * pad, h: r.h + 2 * pad }
        var seenW = _visibleWidth()
        var p = Zoom.fit(area.w, area.h, seenW, _view.height, layout)
        run("zoom", { percent: p })
        // Centred in the part of the view not under a panel (16 S105).
        var c = Zoom.centreOn(area, p / 100, seenW, _view.height)
        _scrollTo(c.x - coveredLeft, c.y)
    }

    // The width of the view not under an open unpinned side panel: what "in view" means.
    function _visibleWidth() {
        return Math.max(1, _view.width - coveredLeft - coveredRight)
    }

    // Scrolls each lane, then the chart, so the boxes are in view (16 S105).
    // Answers the drawn rectangle round them, or null.
    function bringIntoView(ids) {
        return _bring(Cull.bringIntoView(nodes, frames, _scrolls(), ids || [], layout, titleRow))
    }

    function _showView() {
        bringIntoView(Cull.firstBindings(chart))
    }

    function _showFound() {
        _bring(Cull.bringRectsIntoView(frames, _scrolls(), foundPaths, titleRow))
    }

    // Sets the lanes' scrolls of `shown` ({scrolls, rect}) and scrolls the chart
    // so its drawn rectangle is in view: each way, where it is in view already
    // the view stays; else it comes to the middle when it fits, or from its
    // start, with a lane title's room, when it does not (a new view of
    // everything then starts at the first lane's title).
    function _bring(shown) {
        _setScrolls = shown.scrolls
        var r = shown.rect
        if (!r)
            return null
        var v = _viewRect()
        // Across, only the part not under a panel counts; the scroll is given back from its left edge.
        var seen = { x: (_view.contentX + coveredLeft) / zoom, w: _visibleWidth() / zoom }
        _scrollTo(_along(r.x, r.w, seen.x, seen.w) * zoom - coveredLeft, _along(r.y, r.h, v.y, v.h) * zoom)
        return r
    }

    function _along(start, size, viewStart, viewSize) {
        if (start >= viewStart && start + size <= viewStart + viewSize)
            return viewStart
        if (size <= viewSize)
            return start + size / 2 - viewSize / 2
        return start - 2 * titleRow
    }

    // chartWidth at zoom `z`; what a zoom change reads before the binding has
    // followed it.
    function _widthAt(z) {
        return Math.max(chart.size.w, _setReach, _view.width / z)
    }

    function _measureReach() {
        _setReach = Cull.chartRight(chart, made, wordRects, foundPaths, layout)
    }

    // The view's place, kept inside the chart as it is drawn at this zoom.
    function _scrollTo(x, y) {
        var w = _widthAt(zoom) * zoom + coveredRight
        var h = Cull.stackHeight(chart, Cull.laneFrames(chart, _view.height / zoom, titleRow)) * zoom
        _view.contentX = Math.max(0, Math.min(Math.max(0, w - _view.width), x))
        _view.contentY = Math.max(0, Math.min(Math.max(0, h - _view.height), y))
    }

    // ---- reads for the lanes -------------------------------------------------

    function run(id, args) {
        if (act)
            act(id, args)
    }

    function scrollOf(i) {
        return frames[i] ? Cull.clampScroll(frames[i], laneScrolls[i] || 0) : 0
    }

    function setLaneScroll(i, s) {
        if (!frames[i])
            return
        var next = _copy(laneScrolls)
        next[i] = Cull.clampScroll(frames[i], s)
        _setScrolls = next
    }

    function laneWindow(i) {
        return laneWindows[i] || null
    }

    function laneTitle(i) {
        var lane = chart.lanes[i]
        var f = frames[i]
        if (!lane || !f)
            return ""
        if (f.maxScroll > 0 && editor)
            return editor.laneTitle(lane.mode, Cull.shownBindings(lane, f, scrollOf(i), layout))
        return lane.title
    }

    function isBoxSelected(id) { return Select.hasBox(selection, id) }
    // Where an item a drag moves is drawn now (a box, a gate, a chip: D-16-MOVE-ANY).
    // FRAMES hook (pf9/frames): a frame's drag carries what is inside it (16 S337).
    function movedPlace(id, x, y) { return _frames.movedPlace(id, x, y) || FlowDrag.movedPlace(drag, id, x, y) }
    function isConnectionSelected(id) { return Select.hasConnection(selection, id) }
    function boxLight(id) { return Lights.boxState(shownLights, id) }
    function boxNote(id) { return Lights.boxNote(shownLights, id) }
    function connectionLight(id) { return Lights.connection(shownLights, id) }
    function gateLit(start, gate) { return Lights.gateLit(shownLights, start, gate === "folded" ? "mode" : gate) }
    // The "not run: ..." words drawn gate `g` (flow_cull.js gatesOf()) shows.
    function gateNote(g) { return Lights.gateWords(shownLights, g.start, g.words) }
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

    // The order number on a connection whose point has two or more (16 S81).
    function numberOf(c) { return Cull.numberOf(nodes, c) }
    // The name beside that connection's point, which its number sits past.
    function pointLabelOf(c) { return Cull.pointLabelOf(nodes, c) }

    // "", "ok" or "refused": a connection drag or a drop over this box.
    function targetOf(id) {
        if (drag.kind === "connect" && drag.to === id)
            return drag.refused !== "" ? "refused" : "ok"
        if (_dropTarget && _dropTarget.ok && _dropTarget.onto === id)
            return "ok"
        return ""
    }

    // ---- hits and gestures (chart units; `x, y` of a hit are drawn places) ---

    function hitAt(wx, wy) {
        return Cull.hitAt(made, crossed, frames, _scrolls(), layout, zoom, wx, wy)
    }

    function pressAt(wx, wy, add) {
        var hit = hitAt(wx, wy)
        _pressHit = hit
        _pressAdd = add
        var p = FlowDrag.press(hit, !!(editor && editor.running), selection, chart.lanes, add, wx, wy, zoom)
        _setDrag = p.drag
        _runCall(p.call)
    }

    function dragTo(wx, wy) {
        if (drag.kind === "connect") {
            var s = FlowDrag.pointer(drag, wx, wy)
            var hit = hitAt(wx, wy)
            if (hit.lane >= 0)
                hit.mode = chart.lanes[hit.lane].mode
            var cand = FlowDrag.candidate(drag, hit, layout)
            if ((cand ? cand.to : "") !== drag.to || (cand && cand.point !== drag.point)) {
                var a = FlowDrag.checkArgs(drag, cand)
                var refused = a && editor ? editor.checkConnection(a[0], a[1], a[2]) : ""
                s = FlowDrag.over(s, cand, refused)
            }
            _setDrag = s
        } else if (drag.kind === "move") {
            _setDrag = FlowDrag.moveTo(drag, wx, wy)
        } else if (drag.kind === "band") {
            _setDrag = FlowDrag.bandTo(drag, wx, wy)
        }
    }

    function release() {
        var d = drag
        _setDrag = FlowDrag.idle()
        var sc = _scrolls()
        var top = d.kind === "band" ? Cull.toDrawn(frames, sc, Math.min(d.x0, d.x), Math.min(d.y0, d.y)) : null
        var bottom = d.kind === "band" ? Cull.toDrawn(frames, sc, Math.max(d.x0, d.x), Math.max(d.y0, d.y)) : null
        // The item pressed: a box, or a gate or inherited chip (D-16-MOVE-ANY).
        var item = !_pressHit ? null : _pressHit.node || _pressHit.gate || _pressHit.chip || null
        var pressed = item ? item.id : ""
        _runCall(FlowDrag.release(d, pressed, _pressAdd, selection.boxIds.length, top, bottom))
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
        _runCall(FlowDrag.doubleClick(hitAt(wx, wy)))
    }

    function menuAt(wx, wy, item, ix, iy) {
        var ctx = FlowDrag.menuContext(hitAt(wx, wy))
        return ctx ? _menu.openFor(ctx, item, ix, iy) : false
    }

    // ---- drops from the Action Library panel (16 S200, S202, S203) ----------

    // The shown name of the row a drag or drop event carries ("" for anything else).
    function dragName(event) {
        var source = event ? event.source : null
        return source && source.flowItem !== undefined ? String(source.flowItem) : ""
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
        var call = FlowDrag.finishDrop(name, t, hit.x - layout.box.w / 2, hit.y - layout.box.h / 2)
        _runCall(call)
        return call !== null
    }

    function dropLeave() {
        _dropTarget = null
        _dropAt = null
    }

    // ---- a control from the Setup tree (16 S63, D-16-FREE-CONTROL) ----------

    // The Setup row id a drag or drop event carries ("" for anything else).
    function controlName(event) {
        var source = event ? event.source : null
        return source && source.flowControl !== undefined ? String(source.flowControl) : ""
    }

    // A control can be let go on empty chart while the profile is stopped.
    function controlCheck(vx, vy) {
        var w = _toWorld(vx, vy)
        var hit = hitAt(w.x, w.y)
        return !(editor && editor.running) && hit.kind === "chart" && hit.lane >= 0
    }

    // Its free control box goes where it was let go, its middle under the pointer.
    function controlDropAt(row, vx, vy) {
        var w = _toWorld(vx, vy)
        var hit = hitAt(w.x, w.y)
        var call = editor && editor.running ? null
                 : FlowDrag.finishControlDrop(row, hit, hit.x - layout.box.w / 2, hit.y - layout.box.h / 2)
        _runCall(call)
        return call !== null
    }

    // ---- inside ------------------------------------------------------------------

    function _runCall(call) {
        if (call)
            run(call.id, call.args)
    }

    function _copy(o) {
        var out = {}
        for (var k in o)
            out[k] = o[k]
        return out
    }

    function _scrolls() {
        var out = {}
        for (var i = 0; i < frames.length; i++)
            out[i] = scrollOf(i)
        return out
    }

    function _clampScrolls() {
        if (!_ready)
            return
        var next = _scrolls()
        for (var i = 0; i < frames.length; i++) {
            if (next[i] !== (laneScrolls[i] || 0)) {
                _setScrolls = next
                return
            }
        }
    }

    function _viewRect() {
        return { x: _view.contentX / zoom, y: _view.contentY / zoom, w: _view.width / zoom, h: _view.height / zoom }
    }

    function _toWorld(vx, vy) {
        return { x: (vx + _view.contentX) / zoom, y: (vy + _view.contentY) / zoom }
    }

    function _recull(force) {
        if (!_ready)
            return
        var v = _viewRect()
        var sc = _scrolls()
        if (!force && _madeFor && Cull.inside(v, _madeFor.view)
                && Cull.windowsInside(Cull.windows(frames, sc, v, 0), _madeFor.lanes))
            return
        var grown = Cull.margin(v)
        _madeFor = { view: grown, lanes: Cull.windows(frames, sc, grown, 0.5) }
    }

    function _zoomTo(next, px, py) {
        if (next === percent)
            return
        var old = zoom
        var cx = _view.contentX
        var cy = _view.contentY
        run("zoom", { percent: next })
        var p = Zoom.around(old, next / 100, cx, cy, px, py)
        _scrollTo(p.x, p.y)
    }

    function _wheel(wheel) {
        if (wheel.modifiers & Qt.ControlModifier) {
            _zoomTo(Zoom.step(percent, wheel.angleDelta.y > 0 ? 1 : -1, layout),
                    wheel.x - _view.contentX, wheel.y - _view.contentY)
            return
        }
        var steps = -(wheel.angleDelta.y || wheel.angleDelta.x) / 120
        var by = steps * layout.box.h
        if (wheel.modifiers & Qt.ShiftModifier) {
            _view.contentX = Math.max(0, Math.min(_view.contentWidth - _view.width, _view.contentX + by * zoom))
            return
        }
        var li = Cull.laneAt(frames, wheel.y / zoom)
        if (li >= 0 && frames[li].maxScroll > 0) {
            var now = scrollOf(li)
            var next = Cull.clampScroll(frames[li], now + by)
            if (next !== now) {
                setLaneScroll(li, next)
                return
            }
        }
        _view.contentY = Math.max(0, Math.min(_view.contentHeight - _view.height, _view.contentY + by * zoom))
    }

    Keys.onPressed: function(event) {
        if (event.key === Qt.Key_Escape) {
            // FRAMES hook (pf9/frames): Esc drops a frame's drawing, drag or rename first.
            if (!_frames.cancel() && !cancelDrag())
                run("select.none", {})
            event.accepted = true
        } else if (event.key === Qt.Key_F2) {
            // FRAMES hook (pf9/frames, 16 S337): F2 renames the selected frame.
            event.accepted = _frames.renameSelected()
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (selection.boxIds.length === 1)
                run("box.edit", { box: selection.boxIds[0] })
            event.accepted = true
        }
    }

    Text {
        id: _titleProbe
        renderType: Text.QtRendering
        visible: false
        text: "Mode"
        font.pixelSize: _canvas.titlePx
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
        offset: _view.contentX
        zoom: _canvas.zoom
    }
    FlowRulers {
        id: _rulerLeft
        vertical: true
        y: _rulerTop.height
        width: 26
        height: parent.height - y
        offset: _view.contentY
        zoom: _canvas.zoom
    }

    Flickable {
        id: _view
        objectName: "flowCanvasView"
        x: _rulerLeft.width
        y: _rulerTop.height
        width: parent.width - x
        height: parent.height - y
        clip: true
        interactive: false
        contentWidth: _canvas.chartWidth * _canvas.zoom + _canvas.coveredRight
        contentHeight: _canvas.stackHeight * _canvas.zoom
        onContentXChanged: _canvas._recull(false)
        onContentYChanged: _canvas._recull(false)
        onWidthChanged: _canvas._recull(false)
        onHeightChanged: _canvas._recull(false)
        ScrollBar.vertical: ScrollBar {}
        ScrollBar.horizontal: ScrollBar {}

        Rectangle {
            width: Math.max(_view.width, _view.contentWidth)
            height: Math.max(_view.height, _view.contentHeight)
            color: Style.bgWell
        }

        MouseArea {
            id: _mouse
            objectName: "flowCanvasMouse"
            property string noAction: "Each gesture on the chart runs its own declared flowEditor action through act()."
            width: Math.max(_view.width, _view.contentWidth)
            height: Math.max(_view.height, _view.contentHeight)
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            hoverEnabled: true
            onPressed: function(mouse) {
                _canvas.forceActiveFocus()
                if (mouse.button === Qt.RightButton) {
                    _canvas.menuAt(mouse.x / _canvas.zoom, mouse.y / _canvas.zoom, _mouse, mouse.x, mouse.y)
                    return
                }
                _canvas.pressAt(mouse.x / _canvas.zoom, mouse.y / _canvas.zoom,
                                (mouse.modifiers & Qt.ControlModifier) !== 0)
            }
            onPositionChanged: function(mouse) {
                if (_canvas.drag.kind !== "") {
                    _canvas.dragTo(mouse.x / _canvas.zoom, mouse.y / _canvas.zoom)
                    _tips.leave()
                    return
                }
                var hit = _canvas.hitAt(mouse.x / _canvas.zoom, mouse.y / _canvas.zoom)
                _tips.hover(hit.kind === "connection" ? _canvas.connectionLight(hit.connection).tip : "",
                            mouse.x, mouse.y)
            }
            onExited: _tips.leave()
            onReleased: function(mouse) {
                if (mouse.button === Qt.LeftButton)
                    _canvas.release()
            }
            onDoubleClicked: function(mouse) {
                if (mouse.button === Qt.LeftButton)
                    _canvas.doubleAt(mouse.x / _canvas.zoom, mouse.y / _canvas.zoom)
            }
            onWheel: function(wheel) { _canvas._wheel(wheel) }
        }

        Item {
            id: _world
            objectName: "flowCanvasWorld"
            width: _canvas.chartWidth
            height: _canvas.stackHeight
            scale: _canvas.zoom
            transformOrigin: Item.TopLeft

            // FRAMES hook (pf9/frames, D-16-FRAMES): the labelled frames, first, so every lane, box
            // and connection is drawn over them. The lead sets `origin` to the world point at
            // this item's top left when the world chart lands (WMERGE).
            FlowFrames {
                id: _frames
                anchors.fill: parent
                canvas: _canvas
                frames: Frames.framesOf(_canvas.chart)
                selectedIds: Frames.selectedOf(_canvas.editor ? _canvas.editor.selectionJson : "")
                zoom: _canvas.zoom
                minSize: _canvas.layout.box
            }

            // By count: a resize or a lane scroll changes `frames`, not the lanes.
            Repeater {
                model: _canvas.frames.length
                delegate: FlowLane {
                    canvas: _canvas
                    frame: _canvas.frames[index]
                    lane: _canvas.chart.lanes[index]
                    scroll: _canvas.scrollOf(index)
                    made: _canvas.made[index] || ({ nodes: [], gates: [], connections: [] })
                    title: _canvas.laneTitle(index)
                    layout: _canvas.layout
                    chips: _canvas.chips
                    window: _canvas.laneWindow(index)
                    width: _canvas.chartWidth
                }
            }

            // Connections that cross into another lane (a shared box, 16 S69).
            Repeater {
                model: _canvas.crossed
                delegate: FlowConnection {
                    required property var modelData
                    connectionId: modelData.id
                    pts: modelData.pts
                    loopBack: !!modelData.c.loop_back
                    selected: _canvas.isConnectionSelected(modelData.id)
                    lit: _canvas.connectionLight(modelData.id).lit
                    value: _canvas.connectionLight(modelData.id).value
                    number: _canvas.numberOf(modelData.c)
                    pointLabel: _canvas.pointLabelOf(modelData.c)
                    shown: Cull.meets(_canvas.viewRect, Cull.lineBounds(modelData.pts))
                    chip: _canvas.chips
                }
            }

            // The line a connection drag draws, red over a refused target (16 S79).
            FlowConnection {
                objectName: "flowDragLine"
                visible: _canvas.drag.kind === "connect"
                preview: true
                refused: _canvas.drag.kind === "connect" && _canvas.drag.refused !== ""
                pts: _canvas.drag.kind === "connect"
                     ? [{ x: _canvas.drag.x0, y: _canvas.drag.y0 }, { x: _canvas.drag.x, y: _canvas.drag.y }] : []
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
                visible: on
                x: on ? _canvas._dropAt.x - width / 2 : 0
                y: on ? Cull.screenY(_canvas.frames[Math.max(0, _canvas._dropAt.lane)] || { screenTop: 0, top: 0 },
                                     _canvas.scrollOf(_canvas._dropAt.lane), _canvas._dropAt.y) - height / 2 : 0
                width: _canvas.layout.box.w
                height: _canvas.layout.box.h
                radius: height / 2
                color: "transparent"
                border.color: Style.accent
                border.width: 2
            }
        }
    }

    DropArea {
        anchors.fill: _view
        keys: [_canvas.dragKey, _canvas.controlKey]
        onEntered: function(drag) {
            drag.accepted = _canvas.controlName(drag) !== "" ? _canvas.controlCheck(drag.x, drag.y)
                          : _canvas.dropCheck(_canvas.dragName(drag), drag.x, drag.y).ok
        }
        onPositionChanged: function(drag) {
            drag.accepted = _canvas.controlName(drag) !== "" ? _canvas.controlCheck(drag.x, drag.y)
                          : _canvas.dropCheck(_canvas.dragName(drag), drag.x, drag.y).ok
        }
        onExited: _canvas.dropLeave()
        onDropped: function(drop) {
            var row = _canvas.controlName(drop)
            if (row !== "" ? _canvas.controlDropAt(row, drop.x, drop.y)
                           : _canvas.dropAt(_canvas.dragName(drop), drop.x, drop.y))
                drop.accept()
        }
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
