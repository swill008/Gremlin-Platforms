// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Shapes

import Gremlin.Style
import "render_helpers.js" as RH

Rectangle {
    id: _control

    readonly property int offset: Style.dp(5)
    property Repeater repeater
    property Item focusTarget
    // Where the grab areas go (the editor's grid item); the dot itself
    // when not given.
    property Item grabLayer

    property alias leftHandle: _handleLeft
    property alias rightHandle: _handleRight

    width: offset * 2
    height: offset * 2
    radius: offset

    color: action.selectedPoint === index ? Style.accent : Style.medColor

    function updateHandle(handle, evt, side) {
        // Compute new data values.
        let new_x = RH.clamp(map2x(_control.x + handle.x, evt.x), -1.0, 1.0)
        let new_y = RH.clamp(map2y(_control.y + handle.y, evt.y), -1.0, 1.0)

        // Compute new visual values.
        let new_u = ((new_x - modelData.center.x) / 2.0) * _vis.size
        let new_v = -((new_y - modelData.center.y) / 2.0) * _vis.size

        // Handle symmetry mode, no need to update model as the code does this
        // behind the scenes with the model update below.
        if (_root.action.isSymmetric) {
            let mirror = repeater.itemAt(repeater.count - index - 1).item
            let dx = new_u - handle.x
            let dy = new_v - handle.y

            if(side === "left") {
                mirror.rightHandle.x -= dx
                mirror.rightHandle.y -= dy
            }
            else if(side === "right") {
                mirror.leftHandle.x -= dx
                mirror.leftHandle.y -= dy
            }
        }

        // Move the actual marker then update data model.
        handle.x = new_u
        handle.y = new_v
        action.setControlHandle(new_x, new_y, index, side, true)
    }

    // A mouse event in a grab area as the drag maths expects it: the
    // dot's or handle's own coordinates, the press offset taken away.
    function dragEvent(area, evt) {
        return {x: offset + evt.x - area.pressAt.x, y: offset + evt.y - area.pressAt.y}
    }

    // One edit per drag, sent when it ends (see ResponseCurveAction.endDrag).
    function endDrag(area) {
        if (!area.moved)
            return
        area.moved = false
        if (focusTarget && typeof focusTarget.endDrag === "function")
            focusTarget.endDrag()
    }

    // A press let go or taken away: the edit step, fresh model values, and
    // every dot back on its model binding.
    // (The editor is held first: should the release rebuild this dot,
    // its own names are gone by the time the redraw returns.)
    function finishDrag(area) {
        const editor = focusTarget
        const model = action
        endDrag(area)
        model.redrawElements()
        if (editor && typeof editor.rebindControls === "function")
            editor.rebindControls()
    }

    // Where the model puts the point and its handles. A drag moves the
    // items by hand, which drops their bindings; rebind() restores them so
    // later model changes (Invert, the X / Y boxes) move them again.
    readonly property real _modelX: map2u(modelData.center.x)
    readonly property real _modelY: map2v(modelData.center.y)
    readonly property real _leftX: modelData.hasLeft
        ? ((modelData.handleLeft.x - modelData.center.x) / 2.0) * _vis.size : 0
    readonly property real _leftY: modelData.hasLeft
        ? -((modelData.handleLeft.y - modelData.center.y) / 2.0) * _vis.size : 0
    readonly property real _rightX: modelData.hasRight
        ? ((modelData.handleRight.x - modelData.center.x) / 2.0) * _vis.size : 0
    readonly property real _rightY: modelData.hasRight
        ? -((modelData.handleRight.y - modelData.center.y) / 2.0) * _vis.size : 0

    function rebind() {
        _control.x = Qt.binding(() => _control._modelX)
        _control.y = Qt.binding(() => _control._modelY)
        _handleLeft.x = Qt.binding(() => _control._leftX)
        _handleLeft.y = Qt.binding(() => _control._leftY)
        _handleRight.x = Qt.binding(() => _control._rightX)
        _handleRight.y = Qt.binding(() => _control._rightY)
    }

    x: _modelX
    y: _modelY

    // Rendering of the control point handles and their connection line.
    Shape {
        preferredRendererType: Shape.CurveRenderer
        z: -1

        // Left control handle line.
        ShapePath {
            strokeColor: modelData.hasLeft ? Style.fgDisabled : "transparent"

            startX: offset
            startY: offset

            PathLine {
                x: _handleLeft.x + offset
                y: _handleLeft.y + offset
            }
        }

        // Right control handle line.
        ShapePath {
            strokeColor: modelData.hasRight ? Style.fgDisabled : "transparent"

            startX: offset
            startY: offset

            PathLine {
                x: _handleRight.x + offset
                y: _handleRight.y + offset
            }
        }

        // Left control handle.
        Rectangle {
            id: _handleLeft

            visible: modelData.hasLeft

            x: _control._leftX
            y: _control._leftY

            width: offset * 2
            height: offset * 2

            color: Style.background
            border.color: action.selectedPoint === index ? Style.accent : Style.medColor
            border.width: Style.dp(2)
        }

        // Right control handle.
        Rectangle {
            id: _handleRight

            visible: modelData.hasRight

            x: _control._rightX
            y: _control._rightY

            width: offset * 2
            height: offset * 2

            color: Style.background
            border.color: action.selectedPoint === index ? Style.accent : Style.medColor
            border.width: Style.dp(2)
        }
    }

    // The grab areas: about Style.dp(24) square, centred on the point and
    // on each handle, drawn nothing (a press just beside a small dot used to
    // land on the grid). They sit on the editor's grab layer so areas stack
    // across dots: handles over every point, the chosen point over others.
    readonly property real _half: Style.dp(24) / 2
    // The dot's top-left in the grab layer's coordinates.
    function _layerX(area) {
        return area.parent === _control ? 0 : _control.parent.x + _control.x
    }
    function _layerY(area) {
        return area.parent === _control ? 0 : _control.parent.y + _control.y
    }

    MouseArea {
        id: _leftArea
        objectName: "responseCurveLeftHandleGrab"
        // The drag sets a handle: the action takes the place (S125).
        property string actionId: "editor.responseCurve.move.handle"
        parent: _control.grabLayer ? _control.grabLayer : _control
        x: _control._layerX(_leftArea) + _handleLeft.x + offset - _control._half
        y: _control._layerY(_leftArea) + _handleLeft.y + offset - _control._half
        width: _control._half * 2
        height: _control._half * 2
        z: 5
        visible: _control.visible && modelData.hasLeft
        preventStealing: true
        // Hover hint (contract Round 5): hidden while pressed.
        hoverEnabled: true
        readonly property string hint: "Drag to bend the curve here · Shift+drag to scale the whole curve"
        readonly property bool hintShown: containsMouse && !pressed
        ToolTip.visible: hintShown
        ToolTip.text: hint
        property bool moved: false
        // Shift held at the press: the drag scales the whole curve.
        property bool scaling: false
        property point pressAt: Qt.point(_control._half, _control._half)

        onPositionChanged: (evt) => {
            // Hover moves are no drag.
            if (!pressed)
                return
            const drag = _control.dragEvent(_leftArea, evt)
            if (scaling)
                scaleDrag(_control.y + _handleLeft.y, drag)
            else
                updateHandle(_handleLeft, drag, "left")
            moved = true
        }
        onPressed: (evt) => {
            moved = false
            pressAt = Qt.point(evt.x, evt.y)
            action.selectedPoint = index
            scaling = (evt.modifiers & Qt.ShiftModifier) !== 0
                && action.beginScale(index, "left")
            focusTarget.forceActiveFocus()
        }
        onReleased: () => { scaling = false; _control.finishDrag(_leftArea) }
        onCanceled: () => { scaling = false; _control.finishDrag(_leftArea) }
    }

    MouseArea {
        id: _rightArea
        objectName: "responseCurveRightHandleGrab"
        property string actionId: "editor.responseCurve.move.handle"
        parent: _control.grabLayer ? _control.grabLayer : _control
        x: _control._layerX(_rightArea) + _handleRight.x + offset - _control._half
        y: _control._layerY(_rightArea) + _handleRight.y + offset - _control._half
        width: _control._half * 2
        height: _control._half * 2
        z: 5
        visible: _control.visible && modelData.hasRight
        preventStealing: true
        // Hover hint (contract Round 5): hidden while pressed.
        hoverEnabled: true
        readonly property string hint: "Drag to bend the curve here · Shift+drag to scale the whole curve"
        readonly property bool hintShown: containsMouse && !pressed
        ToolTip.visible: hintShown
        ToolTip.text: hint
        property bool moved: false
        // Shift held at the press: the drag scales the whole curve.
        property bool scaling: false
        property point pressAt: Qt.point(_control._half, _control._half)

        onPositionChanged: (evt) => {
            // Hover moves are no drag.
            if (!pressed)
                return
            const drag = _control.dragEvent(_rightArea, evt)
            if (scaling)
                scaleDrag(_control.y + _handleRight.y, drag)
            else
                updateHandle(_handleRight, drag, "right")
            moved = true
        }
        onPressed: (evt) => {
            moved = false
            pressAt = Qt.point(evt.x, evt.y)
            action.selectedPoint = index
            scaling = (evt.modifiers & Qt.ShiftModifier) !== 0
                && action.beginScale(index, "right")
            focusTarget.forceActiveFocus()
        }
        onReleased: () => { scaling = false; _control.finishDrag(_rightArea) }
        onCanceled: () => { scaling = false; _control.finishDrag(_rightArea) }
    }

    MouseArea {
        id: _centerArea
        objectName: "responseCurvePointGrab"
        property string actionId: "editor.responseCurve.move.point"
        parent: _control.grabLayer ? _control.grabLayer : _control
        x: _control._layerX(_centerArea) + offset - _control._half
        y: _control._layerY(_centerArea) + offset - _control._half
        width: _control._half * 2
        height: _control._half * 2
        z: action.selectedPoint === index ? 4 : 3
        visible: _control.visible
        preventStealing: true
        // Hover hint (contract Round 5): hidden while pressed.
        hoverEnabled: true
        readonly property string hint: (repeater && (index === 0 || index === repeater.count - 1)) ? "Drag up or down · Shift+drag to scale the whole curve"
            : "Drag to move · Shift+drag to scale the whole curve · Delete removes the chosen point"
        readonly property bool hintShown: containsMouse && !pressed
        ToolTip.visible: hintShown
        ToolTip.text: hint
        // Set once the drag moves the point; a plain click is no edit.
        property bool moved: false
        // Shift held at the press: the drag scales the whole curve.
        property bool scaling: false
        // Where the press was in this area: the point keeps that offset
        // from the mouse instead of jumping its centre to it.
        property point pressAt: Qt.point(_control._half, _control._half)

        onPositionChanged: (evt) => {
            // Hover moves are no drag.
            if (!pressed)
                return
            const drag = _control.dragEvent(_centerArea, evt)
            if (scaling) {
                scaleDrag(_control.y, drag)
                moved = true
                return
            }
            let coord = updateControlPoint(_control, drag, index)
            if(coord !== null) {
                action.setControlHandle(coord[0], coord[1], index, "center", true)
                moved = true
            }
        }
        onPressed: (evt) => {
            moved = false
            pressAt = Qt.point(evt.x, evt.y)
            action.selectedPoint = index
            scaling = (evt.modifiers & Qt.ShiftModifier) !== 0
                && action.beginScale(index, "center")
            focusTarget.forceActiveFocus()
        }
        onReleased: () => { scaling = false; _control.finishDrag(_centerArea) }
        onCanceled: () => { scaling = false; _control.finishDrag(_centerArea) }
    }
}
