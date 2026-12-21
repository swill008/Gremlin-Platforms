// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import QtQuick.Controls.Universal as U
import QtQuick.Shapes
import Qt.labs.qmlmodels

import QtCharts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Menus
import Gremlin.Profile
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds

import "render_helpers.js" as RH


Item {
    id: _root

    property ResponseCurveModel action
    property Deadzone deadzone: action.deadzone
    property alias widgetSize : _vis.size
    readonly property int handleOffset: Style.dp(5)
    // When > 0 the grid square is this size, whatever the editor's width
    // (the Sensitivity window keeps its chart the same size in every mode).
    property int fixedSize: 0

    // Host layout options (the Sensitivity window); the defaults are the
    // action editor on Device Bindings.
    // False keeps the grid square's room but draws nothing there (no grid,
    // curve, points or live dot, no mouse): the host draws its own chart.
    property bool showGrid: true
    // Which parts of the editor show. The Sensitivity window splits it over
    // one model (the chosen point is the model's), one instance per part:
    // "type" the curve-type row alone, "grid" the grid alone on its chart,
    // "values" the Chosen Point and Deadzone rows alone; "all" is the whole
    // action editor.
    property string partsShown: "all"
    readonly property bool _typeShown: partsShown === "all" || partsShown === "type"
    readonly property bool _gridShown: partsShown === "all" || partsShown === "grid"
    readonly property bool _valuesShown: partsShown === "all" || partsShown === "values"
    // False hides the live dot (the Sensitivity window draws its own two).
    property bool liveDotShown: true
    // The grid square in the editor's own coordinates.
    readonly property rect gridRect: Qt.rect(
        _content.x + _visRow.x + _vis.x + _vis.border,
        _content.y + _visRow.y + _vis.y + _vis.border,
        _vis.size, _vis.size)

    // Options the owner may set on the model (read defensively: an older
    // model without them draws the editor as before).
    readonly property real _liveValue: _num(action ? action.liveValue : undefined)
    readonly property real _liveOutput: _num(action ? action.liveOutput : undefined)
    readonly property bool _liveInUse: action && action.liveInUse !== undefined
        ? action.liveInUse : true
    readonly property string _curveColor: action && action.curveColor
        ? action.curveColor : ""
    readonly property var _extraCurves: action && action.extraCurves
        ? action.extraCurves : []
    readonly property bool _showUnchanged: action && action.showUnchanged === true

    function _num(v) {
        return (typeof v === "number") ? v : NaN
    }

    // [-1, 1] curve points to the grid's pixels.
    function _gridPoints(points, size) {
        let out = []
        for (let i = 0; i < (points ? points.length : 0); i++) {
            const p = points[i]
            out.push(Qt.point((p[0] + 1) / 2 * size, (1 - p[1]) / 2 * size))
        }
        return out
    }

    function _declareActions() {
        ActionKinds.attach(_root, "responseCurve", [
        ActionKinds.press("editor.responseCurve.invert.curve", "Invert Curve",
            function(n, a) { n.action.invertCurve(); n.editFinished() }),
        ActionKinds.press("editor.responseCurve.set.symmetric", "Symmetric",
            function(n, a) {
                n.action.isSymmetric = a.value === undefined ? !n.action.isSymmetric : !!a.value
                n.editFinished()
            },
            { args: [{ name: "value", type: "bool", required: false,
                       about: "On or off; leave it out to flip the setting." }],
              checked: function(n) { return !!n.action.isSymmetric } }),
        ActionKinds.press("editor.responseCurve.add.point", "Add Point Here",
            function(n, a) {
                n.addPointAt(a.x === undefined ? n._menuAt.x : a.x,
                             a.y === undefined ? n._menuAt.y : a.y)
            },
            { args: [{ name: "x", type: "number", required: false,
                       about: "Across the grid, from -1 to 1; where the menu was opened when left out." },
                     { name: "y", type: "number", required: false,
                       about: "Up the grid, from -1 to 1; where the menu was opened when left out." }] }),
        ActionKinds.press("editor.responseCurve.delete.point", "Delete Point",
            function(n, a) {
                if (a.point !== undefined)
                    n.action.selectedPoint = a.point - 1
                n.deletePoint()
            },
            { args: [{ name: "point", type: "int", required: false,
                       about: "The point's number, counting from 1; the chosen point when left out." }],
              shortcut: "Delete",
              enabled: function(n, a) {
                  if (a.point !== undefined)
                      n.action.selectedPoint = a.point - 1
                  return n.canDeletePoint()
              },
              reason: function(n) { return "Choose a point that is not an end point first." } }),
        ActionKinds.press("editor.responseCurve.reset.default", "Reset to Default",
            function(n, a) { n.resetToDefault() }),
        ActionKinds.press("editor.responseCurve.move.point", "Move point",
            function(n, a) { n.movePoint(a.point - 1, a.x, a.y, null) },
            { args: [{ name: "point", type: "int", required: true,
                       about: "The point's number, counting from 1." },
                     { name: "x", type: "number", required: true,
                       about: "Across the grid, from -1 to 1." },
                     { name: "y", type: "number", required: true,
                       about: "Up the grid, from -1 to 1." }] }),
        ActionKinds.press("editor.responseCurve.move.handle", "Move handle",
            function(n, a) { n.movePoint(a.point - 1, a.x, a.y, a.side) },
            { args: [{ name: "point", type: "int", required: true,
                       about: "The point's number, counting from 1." },
                     { name: "side", type: "choice", required: true, about: "Which handle.",
                       choices: function(n) { return ["left", "right"] } },
                     { name: "x", type: "number", required: true,
                       about: "Across the grid, from -1 to 1." },
                     { name: "y", type: "number", required: true,
                       about: "Up the grid, from -1 to 1." }] }),
    ])
    }
    Component.onDestruction: ActionKinds.detach(_root, "responseCurve")

    implicitHeight: _content.height

    // Rows a host (the Sensitivity window) adds to the grid's right-click
    // menu, after a separator: {text, hint, enabled, run} each ("enabled"
    // and "shown" may be bools or functions; shown false leaves the row
    // out), or "-" for a separator. Empty in the action editor.
    property var extraActions: []

    // A change by the user has ended: a point drag released, a point added
    // or deleted, the curve type, Invert, Symmetric, the X / Y boxes, a
    // deadzone slider released or its box typed in. (Not sent for changes
    // the owner makes to the model.)
    signal editFinished()

    // An edit waits here while a deadzone slider is held (one step per
    // drag), or briefly after typing.
    property bool _editPending: false
    // Where the menu was opened, as a [-1, 1] point on the grid.
    property point _menuAt: Qt.point(0, 0)
    property var _extraMenuRows: []

    function _noteEdit() {
        _editPending = true
        if (_deadzoneHeld)
            return
        _editTimer.restart()
    }

    // A point or handle drag has been released (PointControl /
    // HandleControl call this only when the drag moved something).
    function endDrag() {
        _editPending = true
        _flushEdit()
    }

    // The deadzone sliders' RangeSliders, found once: a slider drag is one
    // step, sent when its handle is let go.
    property var _deadzoneSliders: []
    readonly property bool _deadzoneHeld: _deadzoneSliders.some(
        (s) => s.first.pressed || s.second.pressed)
    on_DeadzoneHeldChanged: {
        if (!_deadzoneHeld && _editPending)
            _flushEdit()
    }

    function _rangeSliderIn(item) {
        const kids = item ? item.children : []
        for (let i = 0; i < kids.length; i++) {
            const k = kids[i]
            if (k && k.first && k.second && k.first.pressed !== undefined)
                return k
        }
        return null
    }

    Component.onCompleted: {
        _declareActions()
        _deadzoneSliders = [_rangeSliderIn(_lowerDeadzone),
                            _rangeSliderIn(_upperDeadzone)].filter((s) => s !== null)
    }

    function _flushEdit() {
        _editTimer.stop()
        if (!_editPending)
            return
        _editPending = false
        editFinished()
    }

    // Whether the chosen point can go: never the end points, nor the
    // middle one of a symmetric curve (the model ignores those).
    function canDeletePoint() {
        if (!action)
            return false
        const n = action.controlPoints ? action.controlPoints.length : 0
        const i = action.selectedPoint
        if (!(i > 0 && i < n - 1))
            return false
        return !(action.isSymmetric && n % 2 !== 0 && i === Math.floor(n / 2))
    }

    function deletePoint() {
        if (!canDeletePoint())
            return
        action.removeControlPoint(action.selectedPoint)
        editFinished()
    }

    function addPointAt(x, y) {
        action.addControlPoint(RH.clamp(x, -1.0, 1.0), RH.clamp(y, -1.0, 1.0))
        editFinished()
    }

    // The curve type's default shape, Symmetric kept (one edit).
    // A point or handle set to a place at once (what a drag ends with).
    // side is null for the point itself.
    function movePoint(i, x, y, side) {
        action.selectedPoint = i
        if (side === null)
            action.setControlPoint(RH.clamp(x, -1.0, 1.0), RH.clamp(y, -1.0, 1.0), i, true)
        else
            action.setControlHandle(RH.clamp(x, -1.0, 1.0), RH.clamp(y, -1.0, 1.0), i, side, true)
        action.redrawElements()
        endDrag()
        rebindControls()
    }

    function resetToDefault() {
        action.resetToDefault()
        editFinished()
    }

    function _value(v) {
        return typeof v === "function" ? v() : v
    }

    // Opens the grid's menu at (x, y) in the curve's pixels.
    function openMenu(x, y) {
        _menuAt = Qt.point(2 * (x / _curve.width) - 1, -2 * (y / _curve.height) + 1)
        for (let i = 0; i < _extraMenuRows.length; i++) {
            _menu.removeItem(_extraMenuRows[i])
            _extraMenuRows[i].destroy()
        }
        let rows = []
        const extra = Array.isArray(extraActions) ? extraActions : []
        if (extra.length > 0)
            rows.push(_sepComp.createObject(_menu.contentItem))
        for (let j = 0; j < extra.length; j++) {
            const e = extra[j]
            if (e === "-") {
                rows.push(_sepComp.createObject(_menu.contentItem))
                continue
            }
            if (!e || (e.shown !== undefined && _value(e.shown) === false))
                continue
            const row = _rowComp.createObject(_menu.contentItem, {
                text: String(e.text || ""),
                hint: String(e.hint || ""),
                enabled: e.enabled === undefined ? true : _value(e.enabled) !== false
            })
            const run = e.run
            row.triggered.connect(() => { if (typeof run === "function") run() })
            rows.push(row)
        }
        for (let k = 0; k < rows.length; k++)
            _menu.addItem(rows[k])
        _extraMenuRows = rows
        _menu.popup(_curve, x, y)
    }

    focus: true
    Keys.onDeletePressed: () => { deletePoint() }

    Timer {
        id: _editTimer
        interval: 400
        onTriggered: _root._flushEdit()
    }

    Component {
        id: _rowComp
        ThemedMenuItem {
            noAction: "Rows come from the page's extra actions, each with its own action."
        }
    }
    Component {
        id: _sepComp
        ThemedMenuSeparator {}
    }

    // Right-click on the grid. Delete Point shows greyed when the chosen
    // point cannot go.
    ThemedMenu {
        id: _menu
        objectName: "responseCurveMenu"
        compact: false

        ThemedMenuItem {
            objectName: "responseCurveAddPoint"
            actionId: "editor.responseCurve.add.point"
            text: "Add Point Here"
            onTriggered: ActionKinds.run(_root, actionId)
        }
        ThemedMenuItem {
            objectName: "responseCurveDeletePoint"
            actionId: "editor.responseCurve.delete.point"
            text: "Delete Point"
            hint: "Delete"
            enabled: _root.action ? _root.canDeletePoint() : false
            onTriggered: ActionKinds.run(_root, actionId)
        }
        ThemedMenuItem {
            objectName: "responseCurveResetDefault"
            actionId: "editor.responseCurve.reset.default"
            text: "Reset to Default"
            onTriggered: ActionKinds.run(_root, actionId)
        }
    }

    function map2u(x) {
        return RH.x2u(x, _curve.x, _vis.size, handleOffset)
    }

    function map2v(y) {
        return RH.y2v(y, _curve.x, _vis.size, handleOffset)
    }

    function map2x(u, du) {
        return RH.u2x(
            du === null ? u : u + du - handleOffset,
            handleOffset,
            _vis.size
        )
    }
    function map2y(v, dv) {
        return RH.v2y(
            dv === null ? v : v + dv - handleOffset,
            handleOffset,
            _vis.size
        )
    }

    // A drag sets the dots' x / y by hand (this one and, when Symmetric,
    // its mirror); when it ends every dot goes back to following the model.
    function rebindControls() {
        for (let i = 0; i < _repeater.count; i++) {
            const loader = _repeater.itemAt(i)
            if (loader && loader.item && typeof loader.item.rebind === "function")
                loader.item.rebind()
        }
    }

    // Shift + drag (held at the press): the whole curve scales toward
    // y = 0 by the dragged item's y now / at the press. itemV is the dot's
    // or handle's top in the grid, evt the drag event as for a plain drag.
    function scaleDrag(itemV, evt) {
        action.scaleTo(RH.clamp(map2y(itemV, evt.y), -1.0, 1.0))
    }

    function updateControlPoint(cp_handle, evt, index) {
        let new_x = RH.clamp(map2x(cp_handle.x, evt.x), -1.0, 1.0)
        let new_y = RH.clamp(map2y(cp_handle.y, evt.y ), -1.0, 1.0)

        // Ensure the points at either end cannot be moved away from the edge
        if (index === 0) {
            new_x = -1.0
        }
        if (index === action.controlPoints.length - 1) {
            new_x = 1.0
        }

        // In symmetry mode moving the center point, if there is one is
        // not allowed
        if (_root.action.isSymmetric && _repeater.count % 2 !== 0 &&
            index * 2 + 1 === _repeater.count)
        {
            return null
        }

        // Prevent moving control point past neighoring ones
        let new_u = RH.clamp(map2u(new_x), -handleOffset, _vis.size + handleOffset)
        let new_v = RH.clamp(map2v(new_y), -handleOffset, _vis.size + handleOffset)

        let left = _repeater.itemAt(index - 1)
        let right = _repeater.itemAt(index + 1)
        if (left && left.item.x > new_u) {
            new_u = cp_handle.x
            new_x = map2x(cp_handle.x, null)
        }
        if (right && right.item.x < new_u) {
            new_u = cp_handle.x
            new_x = map2x(cp_handle.x, null)
        }

        // Move the actual marker
        cp_handle.x = new_u
        cp_handle.y = new_v

        // Handle symmetry mode, no need to update model as
        // the code does this behind the scenes with the
        // model update below
        if (_root.action.isSymmetric) {
            let mirror = _repeater.itemAt(_repeater.count - index - 1).item
            mirror.x = map2u(-new_x, null)
            mirror.y = map2v(-new_y, null)

        }

        // Return the computed new [x, y] coordinates in [-1, 1] to use on the
        // model side of things
        return [new_x, new_y]
    }

    // The X / Y boxes for the chosen point, on one row under the grid.
    Component {
        id: _pointBoxesComp

        GridLayout {
            columns: 5
            columnSpacing: Style.dp(8)

            Label {
                objectName: "responseCurveChosenPoint"
                Layout.rightMargin: Style.dp(8)
                text: "Chosen Point"
                color: _root.enabled ? Style.fgMuted : Style.fgDisabled
            }

            Label {

                text: "X"
            }

            Item {
                implicitWidth: _coordX.implicitWidth
                implicitHeight: _coordX.implicitHeight

                FloatSpinBox {
                    id: _coordX
                    objectName: "responseCurveXBox"
                    anchors.fill: parent
                    // Hidden while the editor is disabled ("—" shows instead).
                    visible: _root.enabled

                    minValue: -1.0
                    maxValue: 1.0
                    stepSize: 0.05
                    decimals: Style.decimalsPrecise
                    value: {
                        const _selected = _root.action.selectedPoint
                        return _root.action.selectedPointCoord.x
                    }

                    onValueModified: (newValue) => {
                        _root.action.updateSelectedPoint(newValue, _coordY.value)
                        _root._noteEdit()
                        // A refused number goes back to the point's real value.
                        const _real = _root.action.selectedPointCoord
                        _coordX.showValue(_real.x)
                        _coordY.showValue(_real.y)
                    }
                }

                SpinBox {
                    objectName: "responseCurveXDash"
                    anchors.fill: parent
                    visible: !_root.enabled
                    textFromValue: function() { return "—" }
                }
            }

            Label {
                text: "Y"
            }

            Item {
                implicitWidth: _coordY.implicitWidth
                implicitHeight: _coordY.implicitHeight

                FloatSpinBox {
                    id: _coordY
                    objectName: "responseCurveYBox"
                    anchors.fill: parent
                    // Hidden while the editor is disabled ("—" shows instead).
                    visible: _root.enabled

                    minValue: -1.0
                    maxValue: 1.0
                    stepSize: 0.05
                    decimals: Style.decimalsPrecise
                    value: {
                        const _selected = _root.action.selectedPoint
                        return _root.action.selectedPointCoord.y
                    }

                    onValueModified: (newValue) => {
                        _root.action.updateSelectedPoint(_coordX.value, newValue)
                        _root._noteEdit()
                        // A refused number goes back to the point's real value.
                        const _real = _root.action.selectedPointCoord
                        _coordX.showValue(_real.x)
                        _coordY.showValue(_real.y)
                    }
                }

                SpinBox {
                    objectName: "responseCurveYDash"
                    anchors.fill: parent
                    visible: !_root.enabled
                    textFromValue: function() { return "—" }
                }
            }
        }
    }

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // Various controls to configure curve editing
        RowLayout {
            objectName: "responseCurveTypeRow"
            visible: _root._typeShown
            Layout.fillWidth: true

            ComboBox {
                objectName: "responseCurveType"
                Layout.preferredWidth: Style.dp(200)

                model: ["Piecewise Linear", "Cubic Spline", "Cubic Bezier Spline"]

                Component.onCompleted: () => {
                    currentIndex = find(_root.action.curveType)
                }
                onActivated: () => {
                    _root.action.curveType = currentText
                    _root.editFinished()
                }
            }

            Button {
                text: "Invert Curve"
                actionId: "editor.responseCurve.invert.curve"

                onClicked: () => ActionKinds.run(_root, actionId)
            }

            CheckBox {
                text: "Symmetric"
                actionId: "editor.responseCurve.set.symmetric"
                property bool shown: _root.action.isSymmetric
                onShownChanged: if (!pressed) checked = shown
                Component.onCompleted: checked = shown
                onClicked: ActionKinds.run(_root, actionId, {value: checked})
            }
        }

        // Response curve widget
        RowLayout {
            id: _visRow
            visible: _root._gridShown
            Layout.preferredWidth: _vis.size + Style.dp(25)

            Item {
                id: _vis
                objectName: "responseCurveVis"

                // Up to its full size when there is room (D-RC-EDITOR-FIT:
                // at most 360 dp, so the Chosen Point boxes and Deadzone
                // under it stay in view); smaller in a narrow pane (large UI
                // scales), never below a usable size.
                property int size: _root.fixedSize > 0 ? _root.fixedSize
                    : Math.max(Style.dp(200), Math.min(
                        Style.dp(360),
                        (_root.width > 0 ? _root.width : Style.dp(385))
                            - Style.dp(25)))
                property int border: Style.dp(2)

                Component.onCompleted: () => { action.setWidgetSize(size) }
                onSizeChanged: action.setWidgetSize(size)

                // Its size for the RowLayout: a plain width here was read
                // once while the editor was still narrow (the 200 px floor),
                // so the grid outgrew its box and the line, points and the
                // boxes beside / below were drawn over it.
                implicitWidth: size + 2 * border
                implicitHeight: size + 2 * border
                Layout.preferredWidth: implicitWidth
                Layout.preferredHeight: implicitHeight

                // Display the background image.
                Image {
                    objectName: "responseCurveGrid"
                    visible: _root.showGrid
                    width: _vis.size
                    height: _vis.size
                    x: _vis.border
                    y: _vis.border
                    source: Style.isDarkMode ? "grid_dark.svg" : "grid.svg"

                    Rectangle {
                        anchors.fill: parent
                        color: "transparent"
                        border.color: Style.foreground
                        border.width: Style.dp(1)
                    }
                }

                // The dashed Unchanged line (output = stick), when asked for.
                Shape {
                    objectName: "responseCurveUnchanged"
                    visible: _root.showGrid && _root._showUnchanged
                    width: _vis.size
                    height: _vis.size
                    anchors.centerIn: parent
                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        strokeColor: Style.fgMuted
                        strokeWidth: Style.dp(1)
                        strokeStyle: ShapePath.DashLine
                        dashPattern: [4, 4]
                        fillColor: "transparent"
                        startX: 0
                        startY: _vis.size
                        PathLine { x: _vis.size; y: 0 }
                    }
                }

                // Other curves the owner shows for comparison: faint, not
                // editable.
                Repeater {
                    model: _root._extraCurves

                    delegate: Shape {
                        objectName: "responseCurveExtraCurve"
                        visible: _root.showGrid
                        width: _vis.size
                        height: _vis.size
                        anchors.centerIn: parent
                        opacity: 0.5
                        preferredRendererType: Shape.CurveRenderer

                        ShapePath {
                            strokeColor: modelData.color || Style.fgDisabled
                            strokeWidth: Style.dp(2)
                            fillColor: "transparent"
                            PathPolyline {
                                path: _root._gridPoints(modelData.points, _vis.size)
                            }
                        }
                    }
                }

                // Render the response curve itself without interactive elements.
                Shape {
                    id: _curve
                    objectName: "responseCurveLine"
                    // Hidden with the grid: its mouse area goes with it.
                    visible: _root.showGrid

                    width: _vis.size
                    height: _vis.size

                    anchors.centerIn: parent

                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        strokeColor: _root._curveColor !== ""
                            ? _root._curveColor : Style.fgDisabled

                        strokeWidth: Style.dp(2)
                        fillColor: "transparent"

                        PathPolyline {
                            path: action.linePoints
                        }
                    }

                    MouseArea {
                        objectName: "responseCurveGridArea"
                        // A double-click adds a point; the right click opens the menu.
                        property string actionId: "editor.responseCurve.add.point"
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        // Hover hint (contract Round 5): hidden while
                        // pressed. The grab areas sit above, so over a
                        // point or handle their own hint shows instead.
                        hoverEnabled: true
                        readonly property string hint:
                            "Double-click to add a point · Right-click for more"
                        readonly property bool hintShown: containsMouse && !pressed
                        ToolTip.visible: hintShown
                        ToolTip.text: hint

                        // A left press here hit no point or handle (their
                        // grab areas sit above): traced, with the nearest.
                        onPressed: (evt) => {
                            if (evt.button === Qt.LeftButton)
                                _root.action.traceMissedPress(
                                    2 * (evt.x / width) - 1,
                                    -2 * (evt.y / height) + 1)
                        }
                        onClicked: (evt) => {
                            if (evt.button === Qt.RightButton)
                                _root.openMenu(evt.x, evt.y)
                        }
                        onDoubleClicked: (evt) => {
                            if (evt.button !== Qt.LeftButton)
                                return
                            ActionKinds.run(_root, actionId, {
                                x: 2 * (evt.x / width) - 1,
                                y: -2 * (evt.y / height) + 1
                            })
                        }
                    }
                }

                // Where the stick is now on this curve: filled when the curve
                // is in use, a hollow grey ring when it is not.
                Rectangle {
                    objectName: "responseCurveLiveDot"
                    visible: _root.showGrid && _root.liveDotShown && !isNaN(_root._liveValue)
                        && !isNaN(_root._liveOutput)
                    z: 1
                    // Hover hint (contract Round 5).
                    readonly property string hint: "Where the stick is now"
                    readonly property bool hintShown: _liveHover.hovered
                    ToolTip.visible: hintShown
                    ToolTip.text: hint
                    HoverHandler {
                        id: _liveHover
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    }
                    width: Style.dp(14)
                    height: width
                    radius: width / 2
                    color: _root._liveInUse ? Style.live : "transparent"
                    border.color: _root._liveInUse ? Style.onColor : Style.fgMuted
                    border.width: Style.dp(2)
                    x: _curve.x + (RH.clamp(isNaN(_root._liveValue) ? 0 : _root._liveValue,
                        -1, 1) + 1) / 2 * _vis.size - width / 2
                    y: _curve.y + (1 - RH.clamp(isNaN(_root._liveOutput) ? 0
                        : _root._liveOutput, -1, 1)) / 2 * _vis.size - height / 2
                }

                // Render the individual control elements.
                Repeater {
                    id: _repeater

                    model: action.controlPoints

                    delegate: Component {
                        // Pick the correct control visualization to load and pass
                        // the repeater reference in.
                        Loader {
                            visible: _root.showGrid
                            // Follows the point: a curve type change turns
                            // the dot into the right kind.
                            readonly property string kind: modelData.hasHandles
                                ? "HandleControl.qml" : "PointControl.qml"
                            function _load() {
                                setSource(
                                    kind,
                                    {
                                        "repeater": _repeater,
                                        "focusTarget": _root,
                                        "grabLayer": _vis
                                    }
                                )
                            }
                            onKindChanged: _load()
                            Component.onCompleted: _load()
                        }
                    }
                }
            }
        }

        // The chosen point's X / Y boxes under the grid (D-RC-EDITOR-FIT;
        // beside it they ran off a narrow pane), then Deadzone.
        Loader {
            objectName: "responseCurvePointBoxes"
            active: _root._valuesShown
            visible: active
            sourceComponent: _pointBoxesComp
        }

        Label {
            objectName: "responseCurveDeadzoneLabel"
            visible: _root._valuesShown
            text: "Deadzone"
        }

        // One row per half: [box] slider [box].
        GridLayout {
            visible: _root._valuesShown
            columns: 2
            columnSpacing: Style.dp(10)

            Label {
                objectName: "responseCurveLowerHalfLabel"
                text: "Lower half"
                color: _root.enabled ? Style.fgMuted : Style.fgDisabled
            }
            NumericalRangeSlider {
                objectName: "responseCurveLowerDeadzone"
                id: _lowerDeadzone
                valueBoxWidth: Style.dp(70)

                from: -1.0
                to: 0.0
                firstValue: deadzone.low
                secondValue: deadzone.centerLow
                stepSize: 0.05
                decimals: 3

                onFirstEdited: (value) => { deadzone.low = value; _root._noteEdit() }
                onSecondEdited: (value) => { deadzone.centerLow = value; _root._noteEdit() }
            }

            Label {
                objectName: "responseCurveUpperHalfLabel"
                text: "Upper half"
                color: _root.enabled ? Style.fgMuted : Style.fgDisabled
            }
            NumericalRangeSlider {
                objectName: "responseCurveUpperDeadzone"
                id: _upperDeadzone
                valueBoxWidth: Style.dp(70)

                from: 0.0
                to: 1.0
                firstValue: deadzone.centerHigh
                secondValue: deadzone.high
                stepSize: 0.05
                decimals: 3

                onFirstEdited: (value) => { deadzone.centerHigh = value; _root._noteEdit() }
                onSecondEdited: (value) => { deadzone.high = value; _root._noteEdit() }
            }
        }
    }
}
