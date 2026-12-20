// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U

import Gremlin.Style

Rectangle {
    id: _control

    readonly property int offset: Style.dp(5)
    property Repeater repeater
    property Item focusTarget
    // Where the grab area goes (the editor's grid item); the dot itself
    // when not given.
    property Item grabLayer

    width: offset * 2
    height: offset * 2
    radius: offset

    color: action.selectedPoint === index ? Style.accent : Style.medColor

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

    // A mouse event in a grab area as the drag maths expects it: the dot's
    // own coordinates, the press offset taken away.
    function dragEvent(area, evt) {
        return {x: offset + evt.x - area.pressAt.x, y: offset + evt.y - area.pressAt.y}
    }

    // Where the model puts the point. A drag moves the item by hand, which
    // drops its binding; rebind() restores it so later model changes
    // (Invert, the X / Y boxes) move it again.
    readonly property real _modelX: map2u(modelData.center.x)
    readonly property real _modelY: map2v(modelData.center.y)

    function rebind() {
        _control.x = Qt.binding(() => _control._modelX)
        _control.y = Qt.binding(() => _control._modelY)
    }

    x: _modelX
    y: _modelY

    // The grab area: about Style.dp(24) square, centred on the dot, drawn
    // nothing (a press just beside the small dot used to land on the grid).
    // It sits on the editor's grab layer so areas stack across dots: the
    // chosen point over other points, handles over every point.
    MouseArea {
        id: _area
        objectName: "responseCurvePointGrab"
        // The drag sets a point: the action takes the place (S125).
        property string actionId: "editor.responseCurve.move.point"
        parent: _control.grabLayer ? _control.grabLayer : _control
        readonly property real half: Style.dp(24) / 2
        x: (parent === _control ? 0 : _control.parent.x + _control.x) + offset - half
        y: (parent === _control ? 0 : _control.parent.y + _control.y) + offset - half
        width: half * 2
        height: half * 2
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
        property point pressAt: Qt.point(half, half)

        onPositionChanged: (evt) => {
            // Hover moves are no drag.
            if (!pressed)
                return
            const drag = _control.dragEvent(_area, evt)
            if (scaling) {
                scaleDrag(_control.y, drag)
                moved = true
                return
            }
            let coord = updateControlPoint(_control, drag, index)
            if(coord !== null) {
                action.setControlPoint(coord[0], coord[1], index, true)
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
        onReleased: () => { scaling = false; _control.finishDrag(_area) }
        onCanceled: () => { scaling = false; _control.finishDrag(_area) }
    }
}
