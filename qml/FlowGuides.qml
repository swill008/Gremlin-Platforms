// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_snap.js" as Snap
import "flow_world.js" as Wld

// Copied from the Device Mapping Editor's RigGuides.qml, rig_rulers.js and the guide gestures of
// VkbRigFace.qml and RigPointerArea.qml by the user's choice, 2026-12-24 (D-16-NO-BANDS): not
// shared, so the Flow Editor can change on its own.
//
// The Binding Flow Editor's snap and guides (16 S59, S339, S340), over the whole FlowCanvas:
// - the guide lines a move drag shows (green, dashed, across the view) and the snap of the
//   grabbed item's top left (snapMove; Ctrl held turns both off, 07 S142), the line it lands on
//   when let go (finishMove), and a drop's top left on the grid (dropPlace);
// - the ruler guides (chart_json's `guides`): drawn across the view and marked on the rulers;
//   dragged out of the top ruler (a horizontal guide) or the left ruler (a vertical one) they
//   run `flowEditor.guide.add` when let go on the chart; a press on one over empty chart drags
//   it (`flowEditor.guide.move`), and let go back on its ruler it goes
//   (`flowEditor.guide.remove`). Each is one Undo step (Rust).
// A press anywhere else is let through to the chart below.
// Hosted by FlowCanvas.qml (its GRID hooks), which gives it `canvas` (gridOn, gridSize, snapOn,
// snapEntOn, zoom, chart, nodes, layout, drag, hitAt, run) and `view` (its Flickable).
Item {
    id: _guides
    objectName: "flowGuides"
    property var canvas: null
    property var view: null

    // Ctrl is held during the drag (the canvas sets it at each move, 07 S142).
    property bool offHeld: false
    // The lines the move shows now, world chart units: {x, xKind, y, yKind} (null: none).
    property var moveLines: ({ x: null, xKind: "", y: null, yKind: "" })
    // A ruler guide being dragged: {axis, index (-1: a new one out of a ruler), at, moved}.
    property var held: null

    readonly property real zoom: canvas ? canvas.zoom : 1
    // Where the content starts on the world (FlowCanvas.qml originX, originY: the bounds' top
    // left, 16 S104): every world <-> view place goes through flow_world.js with it.
    readonly property real originX: canvas ? canvas.originX : 0
    readonly property real originY: canvas ? canvas.originY : 0
    // The saved guides (chart_json's), and those drawn and snapped to: none while Show Guides is
    // off (the map editor's rulerGuideLines). Their marks on the rulers stay.
    readonly property var saved: canvas && canvas.chart && canvas.chart.guides
                                 ? canvas.chart.guides : ({ xs: [], ys: [] })
    readonly property var shown: canvas && canvas.guidesOn ? saved : ({ xs: [], ys: [] })
    // What is drawn across the view (the shown guides) and on the rulers (every saved one), with
    // the held one where it is now.
    readonly property var lines: Snap.withHeld(shown, held)
    readonly property var marks: Snap.withHeld(saved, held)
    readonly property bool moving: !!canvas && canvas.drag.kind === "move" && !!canvas.drag.started

    // ---- what the canvas calls ------------------------------------------------------------

    // The pointer a move drag gives FlowDrag.moveTo (world x, y): moved so the grabbed item's top
    // left lands where Snap to Grid, Snap to Entities and the ruler guides put it; the rest of the
    // selection keeps its shape (the same offset). A press that has not yet moved START_PX is
    // left alone (a click stays a click).
    function snapMove(drag, wx, wy) {
        var g = drag.grabbed
        var raw = { x: g.x + wx - drag.x0, y: g.y + wy - drag.y0 }
        if (Math.max(Math.abs(wx - drag.x0), Math.abs(wy - drag.y0)) * zoom < 4) {
            _setLines(null)
            return { x: wx, y: wy }
        }
        var size = _sizeOf(g.id)
        var rects = _others(drag.ids || [g.id])
        var p = Snap.snapPlace(raw, rects, canvas.gridSize, canvas.snapOn, canvas.snapEntOn, offHeld,
                               Snap.REACH_PX / zoom, shown)
        _setLines(Snap.guides({ x: p.x, y: p.y, w: size.w, h: size.h }, rects, canvas.snapEntOn, offHeld,
                              Snap.SLOP_PX / zoom, shown))
        return { x: wx + p.x - raw.x, y: wy + p.y - raw.y }
    }

    // The move drag as let go: put on the guide line it showed (commitGuideSnap), before
    // FlowDrag.finishMove makes its one box.move.
    function finishMove(drag) {
        var lines = moveLines
        _setLines(null)
        if (drag.kind !== "move" || !drag.started || offHeld || (lines.x === null && lines.y === null))
            return drag
        var g = drag.grabbed
        var size = _sizeOf(g.id)
        var box = { x: g.x + drag.dx, y: g.y + drag.dy, w: size.w, h: size.h }
        var to = Snap.guided(box, lines)
        var out = {}
        for (var k in drag)
            out[k] = drag[k]
        out.dx = drag.dx + to.x - box.x
        out.dy = drag.dy + to.y - box.y
        return out
    }

    // A dropped item's top left (x, y) on the grid while Snap to Grid is on (16 S340), unless Ctrl
    // was held at the drop (`off`, 07 S142: a drop ends a drag).
    function dropPlace(x, y, off) {
        var on = !!canvas && canvas.snapOn && !off
        var size = canvas ? canvas.gridSize : Snap.DEFAULT_SIZE
        return { x: Snap.snapWorld(x, size, on), y: Snap.snapWorld(y, size, on) }
    }

    // ---- inside ---------------------------------------------------------------------------

    // Ctrl held at a drop: what the drag's source says (`snapOff`, set by the Setup tree's row
    // from its own mouse events). Qt's drop event has no keys (DragEvent in Qt 6.11.2), so a
    // row from the Action Library (a system drag, its source not ours) always snaps: a known limit.
    function offAtDrop(event) {
        return !!(event && event.source && event.source.snapOff)
    }

    function _setLines(l) {
        moveLines = l || { x: null, xKind: "", y: null, yKind: "" }
    }

    function _sizeOf(id) {
        var n = canvas.nodes[id]
        var box = canvas.layout.box
        var h = n && n.box && n.box.h ? n.box.h : box.h
        return { w: box.w, h: h }
    }

    // The other drawn items' rectangles: every box and control box but the ones moving.
    function _others(ids) {
        var out = []
        var nodes = canvas.nodes || {}
        for (var id in nodes) {
            if (ids.indexOf(id) >= 0)
                continue
            var s = _sizeOf(id)
            out.push({ x: nodes[id].x, y: nodes[id].y, w: s.w, h: s.h })
        }
        return out
    }

    // View pixels (the view's own: 0, 0 its top left) to world.
    function _worldX(vx) { return Wld.fromView(vx, originX, zoom, view.contentX) }
    function _worldY(vy) { return Wld.fromView(vy, originY, zoom, view.contentY) }

    // A declared id, run as the canvas runs its own (its `act`, R2).
    function _run(id, args) {
        if (canvas && canvas.act)
            canvas.act(id, args)
    }

    // Let go: a new guide off its ruler is added; a moved guide back on its ruler goes, else moves.
    function _letGo(vx, vy) {
        var h = held
        held = null
        if (!h)
            return
        var back = Snap.droppedOnRuler(h.axis, vx, vy)
        if (h.index < 0) {
            if (!back)
                _run("guide.add", { axis: h.axis, at: h.at })
        } else if (back) {
            _run("guide.remove", { axis: h.axis, index: h.index })
        } else if (h.moved && h.at !== (h.axis === "x" ? saved.xs : saved.ys)[h.index]) {
            _run("guide.move", { axis: h.axis, index: h.index, at: h.at })
        }
    }

    function _hold(axis, index, vx, vy, moved) {
        held = { axis: axis, index: index, at: Math.round(axis === "x" ? _worldX(vx) : _worldY(vy)), moved: moved }
    }

    // ---- the guides and the move lines, drawn -------------------------------------------------

    anchors.fill: parent

    Canvas {
        id: _paint
        anchors.fill: parent
        visible: !!_guides.view
        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            var v = _guides.view
            if (!v)
                return
            var z = _guides.zoom
            var ox = _guides.originX
            var oy = _guides.originY
            var vx0 = v.x
            var vy0 = v.y
            ctx.save()
            ctx.beginPath()
            ctx.rect(vx0, vy0, v.width, v.height)
            ctx.clip()
            // The ruler guides across the view.
            var l = _guides.lines
            ctx.strokeStyle = String(Style.accent)
            ctx.lineWidth = 1
            ctx.setLineDash([])
            var i
            for (i = 0; i < l.xs.length; i++) {
                var gx = Math.round(Wld.toView(l.xs[i], ox, z, v.contentX) + vx0) + 0.5
                ctx.beginPath()
                ctx.moveTo(gx, vy0)
                ctx.lineTo(gx, vy0 + v.height)
                ctx.stroke()
            }
            for (i = 0; i < l.ys.length; i++) {
                var gy = Math.round(Wld.toView(l.ys[i], oy, z, v.contentY) + vy0) + 0.5
                ctx.beginPath()
                ctx.moveTo(vx0, gy)
                ctx.lineTo(vx0 + v.width, gy)
                ctx.stroke()
            }
            // The move's lines.
            var m = _guides.moveLines
            if (_guides.moving) {
                ctx.strokeStyle = String(Style.moveGuide)
                ctx.setLineDash([5, 4])
                if (m.x !== null) {
                    var mx = Math.round(Wld.toView(m.x, ox, z, v.contentX) + vx0) + 0.5
                    ctx.beginPath()
                    ctx.moveTo(mx, vy0)
                    ctx.lineTo(mx, vy0 + v.height)
                    ctx.stroke()
                }
                if (m.y !== null) {
                    var my = Math.round(Wld.toView(m.y, oy, z, v.contentY) + vy0) + 0.5
                    ctx.beginPath()
                    ctx.moveTo(vx0, my)
                    ctx.lineTo(vx0 + v.width, my)
                    ctx.stroke()
                }
            }
            ctx.restore()
            // The guides' places on the rulers.
            ctx.fillStyle = String(Style.accent)
            l = _guides.marks
            for (i = 0; i < l.xs.length; i++) {
                var rx = Wld.toView(l.xs[i], ox, z, v.contentX) + vx0
                if (rx >= vx0 && rx <= vx0 + v.width)
                    ctx.fillRect(Math.round(rx) - 1, 0, 3, vy0)
            }
            for (i = 0; i < l.ys.length; i++) {
                var ry = Wld.toView(l.ys[i], oy, z, v.contentY) + vy0
                if (ry >= vy0 && ry <= vy0 + v.height)
                    ctx.fillRect(0, Math.round(ry) - 1, vx0, 3)
            }
        }
    }

    onLinesChanged: _paint.requestPaint()
    onMarksChanged: _paint.requestPaint()
    onMoveLinesChanged: _paint.requestPaint()
    onMovingChanged: _paint.requestPaint()
    onZoomChanged: _paint.requestPaint()
    onOriginXChanged: _paint.requestPaint()
    onOriginYChanged: _paint.requestPaint()
    onWidthChanged: _paint.requestPaint()
    onHeightChanged: _paint.requestPaint()
    Connections {
        target: _guides.view
        function onContentXChanged() { _paint.requestPaint() }
        function onContentYChanged() { _paint.requestPaint() }
    }

    // ---- the gestures -------------------------------------------------------------------------

    // A press on a ruler guide over empty chart takes it; any other press goes to the chart.
    MouseArea {
        objectName: "flowGuideDrag"
        property string actionId: "flowEditor.guide.move"
        x: _guides.view ? _guides.view.x : 0
        y: _guides.view ? _guides.view.y : 0
        width: _guides.view ? _guides.view.width : 0
        height: _guides.view ? _guides.view.height : 0
        acceptedButtons: Qt.LeftButton
        preventStealing: true
        onPressed: function(mouse) {
            var c = _guides.canvas
            var wx = _guides._worldX(mouse.x)
            var wy = _guides._worldY(mouse.y)
            var on = c && !c.spaceHeld ? Snap.guideAt(_guides.shown, wx, wy, 4 / _guides.zoom) : null
            if (!on || c.hitAt(wx, wy).kind !== "chart") {
                mouse.accepted = false
                return
            }
            c.forceActiveFocus()
            _guides._hold(on.axis, on.index, mouse.x, mouse.y, false)
        }
        onPositionChanged: function(mouse) {
            if (_guides.held)
                _guides._hold(_guides.held.axis, _guides.held.index, mouse.x, mouse.y, true)
        }
        onReleased: function(mouse) {
            if (_guides.held)
                _guides._hold(_guides.held.axis, _guides.held.index, mouse.x, mouse.y, true)
            _guides._letGo(mouse.x, mouse.y)
        }
        onCanceled: _guides.held = null
    }

    // Drag a guide out of a ruler: down from the top one a horizontal guide, right from the left
    // one a vertical guide; let go on the ruler itself, none.
    Repeater {
        model: [{ axis: "y", name: "flowGuideRulerTop" }, { axis: "x", name: "flowGuideRulerLeft" }]
        delegate: MouseArea {
            required property var modelData
            readonly property bool atTop: modelData.axis === "y"
            objectName: modelData.name
            property string actionId: "flowEditor.guide.add"
            readonly property var v: _guides.view
            x: v ? (atTop ? v.x : 0) : 0
            y: v ? (atTop ? 0 : v.y) : 0
            width: v ? (atTop ? v.width : v.x) : 0
            height: v ? (atTop ? v.y : v.height) : 0
            acceptedButtons: Qt.LeftButton
            preventStealing: true
            function viewPoint(mouse) { return { x: mouse.x + x - v.x, y: mouse.y + y - v.y } }
            onPressed: function(mouse) {
                var p = viewPoint(mouse)
                _guides._hold(modelData.axis, -1, p.x, p.y, false)
            }
            onPositionChanged: function(mouse) {
                var p = viewPoint(mouse)
                if (_guides.held)
                    _guides._hold(modelData.axis, -1, p.x, p.y, true)
            }
            onReleased: function(mouse) {
                var p = viewPoint(mouse)
                if (_guides.held)
                    _guides._hold(modelData.axis, -1, p.x, p.y, true)
                _guides._letGo(p.x, p.y)
            }
            onCanceled: _guides.held = null
        }
    }
}
