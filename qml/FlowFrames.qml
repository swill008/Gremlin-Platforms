// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_frames.js" as Frames

// The Binding Flow Editor's labelled frames (16 S341-S345, D-16-FRAMES): one FlowFrame per
// frame of the chart JSON, drawn first in the canvas's world so every box and connection is
// drawn over them, the drag of a frame or of one of its handles, Insert › Frame's drawing of a
// new one, and the rename typed on a frame's tab. Every change runs a declared
// flowEditor.frame.* action through the canvas's act (R2); a drag runs one on release only
// (one step per drag, 16 S96), and while it goes the items it carries are drawn moved
// (movedPlace, read by the canvas). Chart units: this layer's top left is the world's (0, 0),
// as FlowItems.qml's (D-16-NO-BANDS), so a frame's rect is drawn as it is.
Item {
    id: _layer
    objectName: "flowFrames"

    // The canvas: act(id, args) runs "flowEditor." + id and answers the run's result.
    property var canvas: null
    property var frames: []
    property var selectedIds: []
    property real zoom: 1
    // A frame is never smaller than a box (flow::frames::MIN, the layout's box).
    property var minSize: ({ w: 160, h: 56 })
    // Insert › Frame was chosen: the next drag on the chart draws a frame (Esc drops it).
    property bool drawing: false
    // Where that drag may start, chart units: the canvas's whole area that takes clicks
    // (FlowCanvas.qml clickWidth, clickHeight; 16 S338) from the content's start (areaX, areaY:
    // the bounds' top left, at or left of and above this layer's (0, 0), 16 S104), which reaches
    // past this layer (the world ends at the lowest item).
    property real areaX: 0
    property real areaY: 0
    property real areaWidth: 0
    property real areaHeight: 0
    // The frame whose label is being typed ("" for none).
    property string renaming: ""

    // A drag of a frame ({kind: "move", id, alone, dx, dy}, {kind: "resize", id, handle, dx,
    // dy}) or of a new one ({kind: "draw", x0, y0, x, y}); assigned, never bound.
    property var _setDrag: null
    readonly property var drag: _setDrag
    property var _press: null
    readonly property var _none: ({ id: "", label: "", rect: { x: 0, y: 0, w: 0, h: 0 }, inside: [] })

    function act(id, args) {
        return canvas && canvas.act ? canvas.act(id, args) : undefined
    }

    function isSelected(id) {
        return selectedIds.indexOf(id) >= 0
    }

    function startDrawing() {
        drawing = true
    }

    // Where item `id` drawn at (x, y) is drawn during a frame's drag; null when it doesn't carry it.
    function movedPlace(id, x, y) {
        return Frames.movedPlace(drag, frames, id, x, y)
    }

    // F2: the selected frame's label is typed in place (true when there was one).
    function renameSelected() {
        if (selectedIds.length !== 1)
            return false
        renaming = selectedIds[0]
        return true
    }

    // Esc: drops a drawing, a drag or a rename (true when there was one).
    function cancel() {
        if (!drawing && !drag && !_press && renaming === "")
            return false
        drawing = false
        _setDrag = null
        _press = null
        renaming = ""
        return true
    }

    function _frameNamed(id) {
        for (var i = 0; i < frames.length; i++)
            if (frames[i].id === id)
                return frames[i]
        return null
    }

    function _grab(id, part, x, y, ctrl) {
        if (!isSelected(id))
            act("frame.select", { frame: id })
        _press = { id: id, part: part, x: x, y: y, ctrl: ctrl }
        _setDrag = null
    }

    function _dragTo(x, y) {
        if (!_press)
            return
        var dx = x - _press.x
        var dy = y - _press.y
        // A press that hardly moves is a click: it only selects.
        if (!_setDrag && Math.abs(dx) * zoom < 3 && Math.abs(dy) * zoom < 3)
            return
        _setDrag = _press.part === "move"
                ? { kind: "move", id: _press.id, alone: _press.ctrl, dx: dx, dy: dy }
                : { kind: "resize", id: _press.id, handle: _press.part, dx: dx, dy: dy }
    }

    function _letGo() {
        var d = _setDrag
        _setDrag = null
        _press = null
        var f = d ? _frameNamed(d.id) : null
        if (!f)
            return
        var r = Frames.shownRect(d, frames, f, minSize)
        if (d.kind === "move")
            act("frame.move", { frame: d.id, x: Math.round(r.x), y: Math.round(r.y), alone: !!d.alone })
        else
            act("frame.resize", { frame: d.id, x: Math.round(r.x), y: Math.round(r.y),
                                  width: Math.round(r.w), height: Math.round(r.h) })
    }

    function _rename(id, label) {
        if (renaming !== id)
            return
        _endRename()
        var f = _frameNamed(id)
        if (f && String(label).trim() !== "" && String(label).trim() !== f.label)
            act("frame.rename", { frame: id, label: String(label) })
    }

    // The keys go back to the chart.
    function _endRename() {
        renaming = ""
        if (canvas && canvas.forceActiveFocus)
            canvas.forceActiveFocus()
    }

    // The frames, in the world's points.
    Item {
        id: _plane

        // By count: a press selects the frame and the chart JSON comes again (one `changed`
        // for both), so the frame pressed must stay the same item for its drag to go on.
        Repeater {
            model: _layer.frames.length
            delegate: FlowFrame {
                required property int index
                frame: _layer.frames[index] || _layer._none
                shown: Frames.shownRect(_layer.drag, _layer.frames, frame, _layer.minSize)
                selected: _layer.isSelected(frameId)
                renaming: _layer.renaming !== "" && _layer.renaming === frameId
                zoom: _layer.zoom
                onGrabbed: function(part, x, y, ctrl) { _layer._grab(frameId, part, x, y, ctrl) }
                onDragged: function(x, y) { _layer._dragTo(x, y) }
                onLetGo: _layer._letGo()
                onRenameAsked: _layer.renaming = frameId
                onRenamed: function(label) { _layer._rename(frameId, label) }
                onRenameCancelled: _layer._endRename()
            }
        }

        // The frame being drawn (Insert › Frame).
        Rectangle {
            objectName: "flowFrameGhost"
            readonly property var r: _layer.drag && _layer.drag.kind === "draw"
                                     ? Frames.dragRect(_layer.drag.x0, _layer.drag.y0, _layer.drag.x, _layer.drag.y) : null
            visible: r !== null
            x: r ? r.x : 0
            y: r ? r.y : 0
            width: r ? r.w : 0
            height: r ? r.h : 0
            color: "transparent"
            border.color: Style.okBright
            border.width: 2 / Math.max(0.01, _layer.zoom)
            radius: 6 / Math.max(0.01, _layer.zoom)
        }
    }

    // Insert › Frame: the drag that draws the new frame, over the whole chart until it is let go
    // (below the lowest item too, left of and above the origin, and on an empty chart).
    MouseArea {
        id: _draw
        objectName: "flowFrameDraw"
        property string noAction: "Draws the new frame; letting go runs flowEditor.frame.add."
        x: _layer.areaX
        y: _layer.areaY
        width: Math.max(_layer.width - _layer.areaX, _layer.areaWidth)
        height: Math.max(_layer.height - _layer.areaY, _layer.areaHeight)
        visible: _layer.drawing
        enabled: _layer.drawing
        preventStealing: true
        cursorShape: Qt.CrossCursor
        // The pointer's world point: this area starts at (areaX, areaY) on the world.
        function _at(mouse) {
            return { x: mouse.x + _draw.x, y: mouse.y + _draw.y }
        }
        onPressed: function(mouse) {
            var p = _at(mouse)
            _layer._setDrag = { kind: "draw", x0: p.x, y0: p.y, x: p.x, y: p.y }
        }
        onPositionChanged: function(mouse) {
            var d = _layer.drag
            var p = _at(mouse)
            if (d && d.kind === "draw")
                _layer._setDrag = { kind: "draw", x0: d.x0, y0: d.y0, x: p.x, y: p.y }
        }
        onReleased: {
            var d = _layer.drag
            _layer.drawing = false
            _layer._setDrag = null
            if (!d || d.kind !== "draw")
                return
            var r = Frames.dragRect(d.x0, d.y0, d.x, d.y)
            var made = _layer.act("frame.add", { x: Math.round(r.x), y: Math.round(r.y),
                                                 width: Math.round(r.w), height: Math.round(r.h) })
            // The new frame's label is selected for typing (16 S341).
            if (made && typeof made.frame === "string")
                _layer.renaming = made.frame
        }
    }
}
