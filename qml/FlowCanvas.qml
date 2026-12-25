// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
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

// Copied from the Device Mapping Editor's world view (rig_coords.js,
// RigPointerArea.qml, RigGrid.qml) by the user's choice, 2026-12-24
// (D-16-WORLD-CANVAS): not shared, so the Flow Editor can change on its own.
//
// The Binding Flow Editor's canvas (16 S67-S82, S96, S99, S102-S113, S200-S203,
// S338): the rulers, the boxes, gates and connections on one blank world with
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
    // Where the content starts on the world: the bounds' top left, so an item left
    // of or above the origin is inside the content (16 S104; flow_world.js origin()).
    // Every world <-> content place goes through flow_world.js toWorld / toContent.
    readonly property real originX: Wld.origin(chart.bounds).x
    readonly property real originY: Wld.origin(chart.bounds).y
    // The origin the view was last placed for (assigned, never bound): when it
    // moves the view moves with it, so it keeps showing the same part of the world.
    property real _originWasX: 0
    property real _originWasY: 0
    onOriginXChanged: {
        var was = _originWasX
        _originWasX = originX
        if (_ready)
            _view.contentX = _clampAcross(_view.contentX + (was - originX) * zoom)
    }
    onOriginYChanged: {
        var was = _originWasY
        _originWasY = originY
        if (_ready)
            _view.contentY = Wld.clampPlace(_view.contentY + (was - originY) * zoom, _spanH(zoom) * zoom, _view.height)
    }
    // How far the chart scrolls across: as far as anything drawn reaches
    // (flow_cull.js chartRight(): the boxes, the live words, a found frame, a
    // loop's moved uprights), so nothing is cut at its right edge
    // (16 S105, S109), and at least the view.
    readonly property real chartWidth: _widthAt(zoom)
    // The area that takes clicks, in the view's pixels: the whole view, and as far as the chart
    // scrolls (16 S338). The chart's mouse area and Insert › Frame's drawing (16 S341) cover it;
    // the world itself ends at the lowest item (stackHeight), so it is no measure of that.
    readonly property real clickWidth: Math.max(_view.width, _view.contentWidth)
    readonly property real clickHeight: Math.max(_view.height, _view.contentHeight)

    // State the gestures assign is kept in plain properties that are never
    // bound (`_set*`; a binding there would be overwritten by the first
    // assignment) and read through the readonly ones beside them.
    property var _setDrag
    // The grown view what is made was made for (set by _recull), and what is
    // made now (flow_cull.js visible()): it follows the chart and the zoom, and
    // is made again only when the view leaves the grown one (16 S103).
    property var _madeFor: null
    readonly property var made: _madeFor ? Cull.visible(chart, nodes, _madeFor, layout, chips) : Cull.nothingMade()
    readonly property var drag: _setDrag || FlowDrag.idle()
    // The view in chart units of the world: what a Shape is clipped to
    // (flow_cull.js meets()).
    readonly property var viewRect: ({ x: Wld.toWorld(_view.contentX, originX, zoom),
                                       y: Wld.toWorld(_view.contentY, originY, zoom),
                                       w: _view.width / zoom, h: _view.height / zoom })
    // Space is held: a left-drag pans (16 S338); the Keys handler below.
    property bool spaceHeld: false
    // The width of an unpinned, open side panel drawn over the chart's left or right edge
    // (16 S105: "into view" means the part of the chart you can see, not the part under a panel).
    // The window sets them from its panels; a pinned panel narrows the chart itself.
    property real coveredLeft: 0
    property real coveredRight: 0
    // A panel that closes gives its room back: the scroll comes back inside the chart.
    onCoveredRightChanged: if (_ready) _coverChanged()
    onCoveredLeftChanged: if (_ready) _coverChanged()
    property bool _ready: false
    property var _pressHit: null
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
    readonly property var _reachReads: [chart, made, wordRects, foundPaths]
    on_ReachReadsChanged: Qt.callLater(_measureReach)
    // The zoom the view was last placed for (assigned, never bound).
    property real _zoomWas: 0

    focus: true
    activeFocusOnTab: true

    onActiveFocusChanged: if (!activeFocus) spaceHeld = false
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
        _originWasX = originX
        _originWasY = originY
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

    function zoomFit() {
        run("zoom", { percent: Zoom.fit(chart.bounds.w, chart.bounds.h, _visibleWidth(), _view.height, layout) })
        _view.contentX = 0
        _view.contentY = 0
    }

    function zoomToSelection() {
        var r = bringIntoView(selection.boxIds)
        if (!r)
            return
        var pad = layout.box.h
        // In content units: from the content's start (origin), as centreOn() reads it.
        var area = { x: r.x - pad - originX, y: r.y - pad - originY, w: r.w + 2 * pad, h: r.h + 2 * pad }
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

    // Scrolls the chart so the boxes are in view (16 S105). Answers the
    // rectangle round them, or null.
    function bringIntoView(ids) {
        return _bring(Cull.bringIntoView(nodes, ids || [], layout))
    }

    function _showView() {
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

    // Scrolls the chart so the rectangle `r` is in view: each way, where it is
    // in view already the view stays; else it comes to the middle when it fits,
    // or from its start, with the gap a row leaves above it (its mode tag, a
    // found frame's edge), when it does not (a new view of everything then starts
    // at the top left).
    function _bring(r) {
        if (!r)
            return null
        var v = _viewRect()
        // Across, only the part not under a panel counts; the scroll is given back from its left edge.
        var seen = { x: Wld.toWorld(_view.contentX + coveredLeft, originX, zoom), w: _visibleWidth() / zoom }
        _scrollTo(Wld.toContent(_along(r.x, r.w, seen.x, seen.w), originX, zoom) - coveredLeft,
                  Wld.toContent(_along(r.y, r.h, v.y, v.h), originY, zoom))
        return r
    }

    function _along(start, size, viewStart, viewSize) {
        if (start >= viewStart && start + size <= viewStart + viewSize)
            return viewStart
        if (size <= viewSize)
            return start + size / 2 - viewSize / 2
        return start - Cull.UNDER_ROW
    }

    // chartWidth at zoom `z`; what a zoom change reads before the binding has
    // followed it.
    function _widthAt(z) {
        return Math.max(Cull.boundsRight(chart), _setReach, _view.width / z)
    }

    // The world's span at zoom `z`, chart units: the items' extent from the
    // content's start (origin) and the margin past it, one way (flow_world.js
    // span(); 16 S104, S338).
    function _spanW(z) {
        return Wld.span(Math.max(Cull.boundsRight(chart), _setReach) - originX, layout.box.w, _view.width, z)
    }

    function _spanH(z) {
        return Wld.span(stackHeight - originY, layout.box.h, _view.height, z)
    }

    function _measureReach() {
        _setReach = Cull.chartRight(chart, made, wordRects, foundPaths, layout)
    }

    // The view's place, kept inside the world as it is drawn at this zoom.
    function _scrollTo(x, y) {
        _view.contentX = _clampAcross(x)
        _view.contentY = Wld.clampPlace(y, _spanH(zoom) * zoom, _view.height)
    }

    // The place across kept inside the world. An open unpinned panel over the left edge makes
    // room for the view to go that far left of the world's start, so the chart's first boxes can
    // be brought out from under it (16 S105); a closed panel gives it back.
    function _clampAcross(x) {
        return Wld.clampPlace(x + coveredLeft, _spanW(zoom) * zoom + coveredRight + coveredLeft, _view.width)
               - coveredLeft
    }

    // A panel opened, closed or resized over the chart: the scroll comes back inside the world,
    // and a found path that has gone under the panel comes out from under it (16 S105).
    function _coverChanged() {
        _scrollTo(_view.contentX, _view.contentY)
        var r = Zoom.bounds(foundPaths)
        if (!r)
            return
        var from = Wld.toContent(r.x, originX, zoom)
        var to = Wld.toContent(r.x + r.w, originX, zoom)
        var under = (coveredLeft > 0 && from < _view.contentX + coveredLeft && to > _view.contentX)
                 || (coveredRight > 0 && to > _view.contentX + _view.width - coveredRight
                     && from < _view.contentX + _view.width)
        if (under)
            Qt.callLater(_showFound)
    }

    // ---- reads for the items -------------------------------------------------

    function run(id, args) {
        if (act)
            act(id, args)
    }

    function isBoxSelected(id) { return Select.hasBox(selection, id) }
    // Where an item a drag moves is drawn now (a box, a gate, a chip: D-16-MOVE-ANY).
    // FRAMES hook (pf9/frames): a frame's drag carries what is inside it (16 S342).
    function movedPlace(id, x, y) { return _frames.movedPlace(id, x, y) || FlowDrag.movedPlace(drag, id, x, y) }
    function isConnectionSelected(id) { return Select.hasConnection(selection, id) }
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
    // The value part under a world point (wx, wy), or null: {box, key, rect}.
    function valueHit(hit, wx, wy) {
        if (!hit || !hit.node || (hit.kind !== "box" && hit.kind !== "start") || !layout || chips)
            return null
        return Values.valueAt(hit.node, wx, wy, layout, _measureValue)
    }
    // A value's place in this item's pixels (the in-place editor sits there, in screen pixels,
    // so it follows scroll and zoom); the box's own place for a value it doesn't draw (an empty
    // text); null when the box isn't drawn.
    function valueRect(box, key) {
        var n = nodes[box]
        if (!n || !layout)
            return null
        var parts = Values.partRects(n, layout, _measureValue)
        var r = { x: 0, y: 0, w: layout.box.w, h: layout.box.h }
        for (var i = 0; i < parts.length; i++) {
            if (parts[i].key === key) {
                r = parts[i]
                break
            }
        }
        var wy = n.y + r.y
        return Qt.rect(_view.x + Wld.toContent(n.x + r.x, originX, zoom) - _view.contentX,
                       _view.y + Wld.toContent(wy, originY, zoom) - _view.contentY, r.w * zoom, r.h * zoom)
    }

    // The path under the pointer (16 S102, S109): its start lights in the selection colour.
    property string hoverStart: ""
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

    // ---- hits and gestures (chart units; `x, y` of a hit are world places) ---

    function hitAt(wx, wy) {
        return Cull.hitAt(made, layout, zoom, wx, wy)
    }

    function pressAt(wx, wy, add) {
        var hit = hitAt(wx, wy)
        _pressHit = hit
        _pressAdd = add
        var p = FlowDrag.press(hit, !!(editor && editor.running), selection, chart.modes, add, wx, wy, zoom)
        _setDrag = p.drag
        _runCall(p.call)
        // A press on a value while stopped edits it in place, after the select, when it ends as a
        // click (16 S83; the user, question 45 a: a press that turns into a drag only moves the box).
        _pressValue = add || !editor || editor.running ? null : valueHit(hit, wx, wy)
    }

    function dragTo(wx, wy) {
        if (drag.kind === "connect") {
            var s = FlowDrag.pointer(drag, wx, wy)
            var cand = FlowDrag.candidate(drag, hitAt(wx, wy), layout, chart.modes)
            if ((cand ? cand.to : "") !== drag.to || (cand && cand.point !== drag.point)) {
                var a = FlowDrag.checkArgs(drag, cand)
                var refused = a && editor ? editor.checkConnection(a[0], a[1], a[2]) : ""
                s = FlowDrag.over(s, cand, refused)
            }
            _setDrag = s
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

    function release() {
        // GRID hook (D-16-NO-BANDS): on the guide line it showed, before FlowDrag.finishMove.
        var d = _guides.finishMove(drag)
        _setDrag = FlowDrag.idle()
        var top = d.kind === "band" ? { x: Math.min(d.x0, d.x), y: Math.min(d.y0, d.y) } : null
        var bottom = d.kind === "band" ? { x: Math.max(d.x0, d.x), y: Math.max(d.y0, d.y) } : null
        // The item pressed: a box, or a gate or inherited chip (D-16-MOVE-ANY).
        var item = !_pressHit ? null : _pressHit.node || _pressHit.gate || _pressHit.chip || null
        var pressed = item ? item.id : ""
        _runCall(FlowDrag.release(d, pressed, _pressAdd, selection.boxIds.length, top, bottom))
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
        // While the box Before you insert is open the chart takes no other insert (3.10 g).
        _dropTarget = FlowDrag.dropTarget(name, hit, editor && (editor.running || editor.insertOpen),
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
        _runCall(call)
        return call !== null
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
        var t = FlowDrag.setupTarget(control, hit, editor && (editor.running || editor.insertOpen),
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
        if (call)
            run(call.id, call.args)
    }

    function _copy(o) {
        var out = {}
        for (var k in o)
            out[k] = o[k]
        return out
    }

    function _viewRect() {
        return { x: Wld.toWorld(_view.contentX, originX, zoom), y: Wld.toWorld(_view.contentY, originY, zoom),
                 w: _view.width / zoom, h: _view.height / zoom }
    }

    // The world point at content point (cx, cy): the pointer on the chart.
    function _contentToWorld(cx, cy) {
        return { x: Wld.toWorld(cx, originX, zoom), y: Wld.toWorld(cy, originY, zoom) }
    }

    // The content point of world point (wx, wy): a world place drawn over the view (a tip).
    function worldToContent(wx, wy) {
        return { x: Wld.toContent(wx, originX, zoom), y: Wld.toContent(wy, originY, zoom) }
    }

    // The world point at view point (vx, vy): a drop.
    function _toWorld(vx, vy) {
        return _contentToWorld(vx + _view.contentX, vy + _view.contentY)
    }

    // Whether a chart place (wx, wy) is outside the chart's view.
    function _outside(wx, wy) {
        var vx = Wld.toContent(wx, originX, zoom) - _view.contentX
        var vy = Wld.toContent(wy, originY, zoom) - _view.contentY
        return vx < 0 || vy < 0 || vx > _view.width || vy > _view.height
    }

    function _recull(force) {
        if (!_ready)
            return
        var v = _viewRect()
        if (!force && _madeFor && Cull.inside(v, _madeFor))
            return
        _madeFor = Cull.margin(v)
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

    // The wheel (16 S336, D-16-WHEEL-ZOOM): plain zooms at the pointer; Shift scrolls
    // across; Ctrl scrolls up and down (the canvas is one plane, 16 S104). A
    // touchpad's sideways-only event scrolls across.
    function _wheel(wheel) {
        var sideways = !wheel.angleDelta.y && wheel.angleDelta.x
        if (!(wheel.modifiers & (Qt.ControlModifier | Qt.ShiftModifier)) && !sideways) {
            _zoomTo(Zoom.step(percent, wheel.angleDelta.y > 0 ? 1 : -1, layout),
                    wheel.x - _view.contentX, wheel.y - _view.contentY)
            return
        }
        var steps = -(wheel.angleDelta.y || wheel.angleDelta.x) / 120
        var by = steps * layout.box.h
        if ((wheel.modifiers & Qt.ShiftModifier) || sideways) {
            _view.contentX = _clampAcross(_view.contentX + by * zoom)
            return
        }
        _view.contentY = Math.max(0, Math.min(_view.contentHeight - _view.height, _view.contentY + by * zoom))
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
        offset: Wld.toWorld(_view.contentX, _canvas.originX, _canvas.zoom) * _canvas.zoom
        zoom: _canvas.zoom
    }
    FlowRulers {
        id: _rulerLeft
        vertical: true
        y: _rulerTop.height
        width: 26
        height: parent.height - y
        offset: Wld.toWorld(_view.contentY, _canvas.originY, _canvas.zoom) * _canvas.zoom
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
        contentWidth: _canvas._spanW(_canvas.zoom) * _canvas.zoom + _canvas.coveredRight
        contentHeight: _canvas._spanH(_canvas.zoom) * _canvas.zoom
        onContentXChanged: _canvas._recull(false)
        onContentYChanged: _canvas._recull(false)
        onWidthChanged: _canvas._recull(false)
        onHeightChanged: _canvas._recull(false)
        ScrollBar.vertical: ScrollBar {}
        ScrollBar.horizontal: ScrollBar {}

        Rectangle {
            width: _canvas.clickWidth
            height: _canvas.clickHeight
            color: Style.bgWell
        }

        MouseArea {
            id: _mouse
            objectName: "flowCanvasMouse"
            property string noAction: "Each gesture on the chart runs its own declared flowEditor action through act()."
            width: _canvas.clickWidth
            height: _canvas.clickHeight
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            hoverEnabled: true
            onPressed: function(mouse) {
                _canvas.forceActiveFocus()
                var w = _canvas._contentToWorld(mouse.x, mouse.y)
                if (mouse.button === Qt.RightButton) {
                    _canvas.menuAt(w.x, w.y, _mouse, mouse.x, mouse.y)
                    return
                }
                _canvas.pressAt(w.x, w.y, (mouse.modifiers & Qt.ControlModifier) !== 0)
            }
            onPositionChanged: function(mouse) {
                // GRID hook (D-16-NO-BANDS): Ctrl held during a drag skips snapping (07 S142).
                _guides.offHeld = (mouse.modifiers & Qt.ControlModifier) !== 0
                var w = _canvas._contentToWorld(mouse.x, mouse.y)
                if (_canvas.drag.kind !== "") {
                    _canvas.dragTo(w.x, w.y)
                    _tips.leave()
                    return
                }
                var hit = _canvas.hitAt(w.x, w.y)
                var path = _canvas.pathHit(hit)
                _canvas.hoverStart = path.start
                _tips.hover(hit.kind === "connection" ? _canvas.connectionLight(hit.connection).tip : path.tip,
                            mouse.x, mouse.y)
            }
            onExited: {
                _canvas.hoverStart = ""
                _tips.leave()
            }
            onReleased: function(mouse) {
                if (mouse.button === Qt.LeftButton)
                    _canvas.release()
            }
            onDoubleClicked: function(mouse) {
                var w = _canvas._contentToWorld(mouse.x, mouse.y)
                if (mouse.button === Qt.LeftButton)
                    _canvas.doubleAt(w.x, w.y)
            }
            onWheel: function(wheel) { _canvas._wheel(wheel) }
        }

        Item {
            id: _world
            objectName: "flowCanvasWorld"
            // The world's (0, 0) in the content: the content starts at the bounds' top
            // left (origin), so an item left of or above the origin is drawn inside it.
            x: Wld.toContent(0, _canvas.originX, _canvas.zoom)
            y: Wld.toContent(0, _canvas.originY, _canvas.zoom)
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
                // The area that takes clicks on the world: from the content's start
                // (flow_world.js toWorld, the bounds' top left), as wide and tall as it is.
                areaX: Wld.toWorld(0, _canvas.originX, _canvas.zoom)
                areaY: Wld.toWorld(0, _canvas.originY, _canvas.zoom)
                areaWidth: _canvas.clickWidth / _canvas.zoom
                areaHeight: _canvas.clickHeight / _canvas.zoom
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
    // right click and the wheel reach the chart below.
    MouseArea {
        id: _pan
        objectName: "flowCanvasPan"
        property string noAction: "Only pans the view; the zoom is the flowEditor.zoom action."
        anchors.fill: _view
        acceptedButtons: _canvas.spaceHeld || pressed ? (Qt.LeftButton | Qt.MiddleButton) : Qt.MiddleButton
        preventStealing: true
        cursorShape: pressed ? Qt.ClosedHandCursor : (_canvas.spaceHeld ? Qt.OpenHandCursor : Qt.ArrowCursor)
        property real grabX: 0
        property real grabY: 0
        property real startX: 0
        property real startY: 0
        onPressed: function(mouse) {
            _canvas.forceActiveFocus()
            grabX = _view.contentX
            grabY = _view.contentY
            startX = mouse.x
            startY = mouse.y
        }
        onPositionChanged: function(mouse) {
            if (!pressed)
                return
            _view.contentX = _canvas._clampAcross(grabX - (mouse.x - startX))
            _view.contentY = Wld.panned(grabY, startY, mouse.y, _view.contentHeight, _view.height)
        }
    }

    DropArea {
        anchors.fill: _view
        keys: [_canvas.dragKey]
        onEntered: function(drag) {
            drag.accepted = _canvas.dropCheck(_canvas.dragName(drag), drag.x, drag.y).ok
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
        onEntered: function(drag) {
            drag.accepted = _canvas.setupCheck(_canvas.setupControlOf(drag), drag.x, drag.y).ok
                            || _canvas.controlCheck(drag.x, drag.y)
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
