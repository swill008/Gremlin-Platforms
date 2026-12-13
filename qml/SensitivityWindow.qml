// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus as Menus
import Gremlin.Style
import Gremlin.UI
import "helpers.js" as Helpers
import "confirm.js" as Confirm

// The Sensitivity window (05 S155-S160): one axis's Normal curve and an
// optional Precision curve chosen by a stick button or key; each curve
// Basic or Advanced (Response Curve). Rows on shared columns (Control
// style; Precision mode; Normal/Precision; Curve), then one chart area whose
// square keeps its place and size in Basic and Advanced and for both curves
// (round 3, A7 / A8; round 4, A28 / A20). Round 6: the chart block is
// centred, the Stick at table and key centred under the square; Fine-tune
// and Apply stay left.
// The chart previews the stick live, Run on or off (S160). Opened from an axis row's Sensitivity… on Device
// Bindings (S126); one window, re-used, as History. Save and Remove write
// through the page's model, one Undo step per axis (S127). No Escape-closes:
// Press… listens for a held Esc, and some sticks send Esc.
// Undo / Redo (Ctrl+Z, Ctrl+Y) step back through the window's unsaved
// edits; a right-click opens the window's menu (round 5, A29 / A30).
// Round 7: nothing shows or hides on a toggle; parts not in use are grey
// (enabled false), so the window and its chart never move. While the
// profile runs the controls are grey and Save's tooltip says why.
// Round 8: nothing moves between Basic and Advanced either: the Response
// Curve editor is always there (Chosen Point left of the square, its
// curve-type row above it under Start from, Deadzone under it), grey on a
// placeholder curve in Basic; Start from and Fine-tune grey in Advanced.
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _root
    objectName: "sensitivityWindow"

    // The default size is the content's own size with Precision mode on
    // (round 4, item 12): no empty space right or below. ToolWindowMemory
    // keeps the place; the size it restores is the last one saved, so
    // load() fits the window to its content on every open (round 6, item 8).
    ToolWindowMemory {
        host: _root
        name: "sensitivity"
        defaultWidth: Style.fitWidth(_root._fitWidth, Screen)
        defaultHeight: Style.fitHeight(_root._fitHeight, Screen)
    }

    minimumWidth: Style.fitWidth(Style.dp(420), Screen)
    minimumHeight: Style.fitHeight(Style.dp(360), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: deviceWide
        ? "Sensitivity — " + deviceName
        : (_model.title.length
            ? _model.title
            : "Sensitivity — " + deviceName + " · " + inputTitle)

    // Set by sensitivity_open.js (an axis row's Sensitivity… or the input
    // module card's), then load().
    property string deviceGuid: ""
    property string deviceName: ""
    property string inputKey: ""
    property string inputTitle: ""
    property string mode: "Default"
    property var layoutModel: null
    // Opened for the whole device: the axis list on the left (05 S155).
    property bool deviceWide: false

    // The page model the window writes through when no Device Bindings page
    // shows the device (D-NF2-UNDO): Saves are written and History has them,
    // the page's Undo can't undo them. Made when first needed.
    property var _ownLayout: null
    Component {
        id: _ownLayoutMaker
        HardwareLayoutModel {}
    }

    // The model Save and Remove write through.
    function _layoutFor() {
        if (layoutModel) {
            if (_ownLayout) {
                _ownLayout.destroy()
                _ownLayout = null
            }
            return layoutModel
        }
        if (!_ownLayout)
            _ownLayout = _ownLayoutMaker.createObject(_root)
        if (!mode.length)
            mode = (typeof uiState !== "undefined" && uiState && uiState.currentMode)
                ? uiState.currentMode : "Default"
        _ownLayout.setMode(mode)
        _ownLayout.setDevice(deviceGuid, deviceName)
        return _ownLayout
    }

    // The shown axis's name: the list's, or the row's title.
    readonly property string _axisName: {
        if (!deviceWide)
            return inputTitle
        var rows = _model.axes
        for (var i = 0; i < rows.length; ++i) {
            if (rows[i].key === _model.inputKey)
                return String(rows[i].name)
        }
        return ""
    }

    // An axis clicked in the list: shown with its own kept edits (answer 3a).
    function _pickAxis(key) {
        if (key === _model.inputKey)
            return
        editing = "normal"
        _model.selectAxis(key)
    }

    // The Rust SensitivityWindowModel (Gremlin.Backend); it lives as long as this window.
    readonly property SensitivityWindowModel _model: SensitivityWindowModel {}

    // The curve the settings below the rule change ("normal" or
    // "precision"): the Normal/Precision row, or a click on a curve.
    property string editing: "normal"
    // Trace the curve being edited (S173).
    onEditingChanged: _model.traceTab(editing)
    readonly property string _which: _model.precisionOn && editing === "precision"
        ? "precision" : "normal"
    // The curve being edited is Basic (not an Advanced Response Curve).
    readonly property bool _basicNow:
        (_which === "precision" ? _model.precisionKind : _model.normalKind) !== "advanced"

    // A Press… still listening stops with the window.
    onClosing: if (_model.capturing) _model.cancelCapture()

    // Labels go above their controls in a narrow window (or at a large UI scale).
    readonly property bool _narrow: width < Style.dp(520)

    readonly property color _precisionColor: Style.series[3]

    // Reads the axis (S157); asked again, it reads it again. Each open
    // starts at the content's size (round 6, item 8): now, and again while
    // the new axis's rows settle (layouts measure at the next frame).
    function load() {
        editing = "normal"
        _model.layout = _layoutFor()
        if (deviceWide)
            _model.openDevice(inputKey)
        else
            _model.open(inputKey)
        _fitting = true
        fitToContent()
        _fitSettle.restart()
    }

    property bool _fitting: false
    on_FitWidthChanged: if (_fitting) fitToContent()
    on_FitHeightChanged: if (_fitting) fitToContent()
    Timer {
        id: _fitSettle
        interval: 300
        onTriggered: {
            _root.fitToContent()
            _root._fitting = false
        }
    }

    // The content's own size with Precision mode on, within the screen;
    // still resizable.
    function fitToContent() {
        if (visibility === Window.Maximized || visibility === Window.FullScreen)
            showNormal()
        width = Math.max(minimumWidth, Style.fitWidth(_fitWidth, Screen))
        height = Math.max(minimumHeight, Style.fitHeight(_fitHeight, Screen))
    }

    // Sensitivity… chosen again (props: deviceGuid, deviceName, inputTitle,
    // mode, layoutModel, inputKey). Unsaved changes are named first and kept
    // on Cancel (answer 9a).
    function reopen(props) {
        var go = function() {
            for (var k in props)
                _root[k] = props[k]
            load()
        }
        if (!_model.unsaved) {
            go()
            return
        }
        var what = deviceWide
            ? (deviceName.length ? deviceName : "this device")
            : (_axisName.length ? _axisName : "this axis")
        Confirm.ask(_root, {
            title: "Discard your changes to " + what + "?",
            text: "The window has changes that aren't saved.",
            action: "Discard",
            onAccept: go
        })
    }

    // One place for the model's setters.
    function _set(name, value) {
        _model[name] = value
    }

    // +---------------------------------------------------------------------
    // | Undo steps (round 5): a change ends one step (a slider or box
    // | released, a choice clicked, a point dropped); everything set since
    // | the last step is undone together.

    function _commit() {
        if (!_model.running)
            _model.commitStep()
    }

    // A choice: set, then end the step.
    function _choose(name, value) {
        _set(name, value)
        _commit()
    }

    readonly property bool _canEdit: !_model.running && !_pressPopup.opened
    readonly property string _other: _which === "precision" ? "normal" : "precision"
    readonly property string _copyText: _which === "precision"
        ? "Copy Precision to Normal" : "Copy Normal to Precision"
    readonly property bool _canRevert: _model.hasSensitivity && _model.dirty

    function _undo() {
        if (_canEdit && _model.canUndo)
            _model.undo()
    }
    function _redo() {
        if (_canEdit && _model.canRedo)
            _model.redo()
    }
    function _copyCurve() {
        if (_canEdit && _model.precisionOn)
            _model.copyCurve(_which, _other)
    }
    function _resetToLinear() {
        if (_canEdit)
            _model.resetToLinear(_which)
    }
    function _resetBasicToDefault() {
        if (_canEdit && _basicNow)
            _model.resetBasicToDefault(_which)
    }
    function _revertToSaved() {
        if (_canEdit && _canRevert)
            _model.revertToSaved()
    }

    // The window's own rows after the Response Curve editor's Add Point
    // Here / Delete Point on the Advanced chart (its extraActions).
    readonly property var _windowActions: {
        var list = [
            "-",
            { text: "Undo", hint: "Ctrl+Z", enabled: _canEdit && _model.canUndo, run: _undo },
            { text: "Redo", hint: "Ctrl+Y", enabled: _canEdit && _model.canRedo, run: _redo },
            "-"
        ]
        if (_model.precisionOn)
            list.push({ text: _copyText, hint: "", enabled: _canEdit, run: _copyCurve })
        list.push({ text: "Reset to Linear", hint: "", enabled: _canEdit, run: _resetToLinear })
        list.push("-")
        list.push({ text: "Revert to Saved", hint: "", enabled: _canEdit && _canRevert, run: _revertToSaved })
        return list
    }

    // As the Device Bindings page: a focused text box keeps these keys.
    Shortcut {
        enabled: _root._canEdit && _model.canUndo
        sequences: [StandardKey.Undo]
        onActivated: _root._undo()
    }
    // On Windows StandardKey.Redo is Ctrl+Y and Ctrl+Shift+Z; listing either
    // again makes that key ambiguous and it never fires.
    Shortcut {
        enabled: _root._canEdit && _model.canRedo
        sequences: [StandardKey.Redo]
        onActivated: _root._redo()
    }

    // The right-click menu (A29). Rows that can't be used now are grey.
    Menus.ThemedMenu {
        id: _menu
        objectName: "sensitivityMenu"
        compact: false

        Menus.ThemedMenuItem {
            objectName: "sensitivityMenuUndo"
            text: "Undo"
            hint: "Ctrl+Z"
            enabled: _root._canEdit && _model.canUndo
            onTriggered: _root._undo()
        }
        Menus.ThemedMenuItem {
            objectName: "sensitivityMenuRedo"
            text: "Redo"
            hint: "Ctrl+Y"
            enabled: _root._canEdit && _model.canRedo
            onTriggered: _root._redo()
        }
        Menus.ThemedMenuSeparator {}
        Menus.ThemedMenuItem {
            objectName: "sensitivityMenuCopy"
            text: _root._copyText
            shown: _model.precisionOn
            enabled: _root._canEdit
            onTriggered: _root._copyCurve()
        }
        Menus.ThemedMenuItem {
            objectName: "sensitivityMenuReset"
            text: "Reset to Linear"
            enabled: _root._canEdit
            onTriggered: _root._resetToLinear()
        }
        Menus.ThemedMenuItem {
            objectName: "sensitivityMenuResetDefault"
            text: "Reset to Default"
            shown: _root._basicNow
            enabled: _root._canEdit
            onTriggered: _root._resetBasicToDefault()
        }
        Menus.ThemedMenuSeparator {}
        Menus.ThemedMenuItem {
            objectName: "sensitivityMenuRevert"
            text: "Revert to Saved"
            enabled: _root._canEdit && _root._canRevert
            onTriggered: _root._revertToSaved()
        }
    }

    function _save() {
        if (!_model.canSave || _model.running)
            return
        // S31: an action pane open on these inputs closes first (asks when
        // it has changes); Cancel there keeps the window as it is.
        Helpers.closeActionPanes(function() {
            if (_model.save())
                _root.close()
        })
    }

    // S159 (round 4, A27): a short question, no body text.
    function _askRemove() {
        Confirm.ask(_root, {
            title: "Remove sensitivity settings from "
                + (_axisName.length ? "the " + _axisName : "this axis") + "?",
            undoable: true,
            action: "Remove",
            onAccept: function() {
                Helpers.closeActionPanes(function() {
                    if (_model.remove())
                        _root.close()
                })
            }
        })
    }

    // Basic ↔ Advanced at once, no question: each curve keeps both sides
    // until Save, Revert or close; Save writes the selected one (round 5,
    // item 2).
    function _setKind(which, kind) {
        if (kind === _model[which + "Kind"])
            return
        _model.setKind(which, kind)
        _commit()
    }

    // The precision button is what keeps Save off (S156): Press… is lit.
    readonly property bool _needsButton: !_model.running && _model.precisionOn
        && _model.buttonText.length === 0

    // Save's reason is its tooltip (round 6, item 2): why it is grey (the
    // profile running too, round 7), or why a Save was refused.
    readonly property string _saveTip: _model.saveProblem

    // Round 7: controls that change the curves are grey while the profile
    // runs; the Precision mode parts while it is off (Curvature is lit in
    // Basic always, round 6 2026-12-06).
    readonly property bool _editable: !_model.running
    readonly property bool _precisionUsable: _editable && _model.precisionOn

    // The Stick-at table's rows as grid cells: the curve's name in its
    // colour, then its four output percents.
    readonly property var _stickCells: {
        var cells = []
        var rows = _model.stickTable
        for (var r = 0; r < rows.length; ++r) {
            var row = rows[r]
            cells.push({
                name: "sensitivityStickRow_" + row.curve,
                tint: row.curve === "precision" ? _root._precisionColor : Style.accent,
                text: row.name,
                // Round 7: the Precision row is always there, grey while
                // Precision mode is off.
                off: row.curve === "precision" && !_model.precisionOn
            })
            for (var i = 0; i < row.values.length; ++i)
                cells.push({
                    name: "sensitivityStick_" + row.curve + "_" + i,
                    tint: Style.fg,
                    text: row.values[i] + " %",
                    off: row.curve === "precision" && !_model.precisionOn
                })
        }
        return cells
    }

    // Tooltips (S136: the program's one tooltip and delay).
    readonly property string _previewTip: !_model.running
        ? "Preview only: nothing is sent to vJoy until Run." : ""
    readonly property string _dotTip: "Filled dot: the curve in use. Hollow: the other curve."

    // +---------------------------------------------------------------------
    // | Shared columns (round 4, item 7): labels, then two tight choice
    // | columns; the second starts just past the widest first choice.

    readonly property real _rowHeight: Math.max(Style.dp(32), _centerRadio.implicitHeight)
    readonly property real _colGap: Style.dp(24)
    readonly property real _labelWidth: Math.max(_styleLabel.implicitWidth,
        _gentleLabel.implicitWidth, _choiceLabel.implicitWidth,
        _curveLabel.implicitWidth) + _colGap
    readonly property real _choiceWidth: Math.max(_centerRadio.implicitWidth,
        _normalRadio.implicitWidth, _basicRadio.implicitWidth) + _colGap

    // +---------------------------------------------------------------------
    // | The content's own size with Precision mode on (from parts whose
    // | size does not depend on the window's), for the default size.

    readonly property real _defaultChart: Style.dp(420)
    readonly property real _margin: Style.dp(12)
    readonly property real _topSpacing: Style.dp(8)
    readonly property real _precisionRowHeight: Math.max(
        _precisionSwitch.implicitHeight, _pressButton.implicitHeight)
    readonly property real _precisionRowWidth: _precisionSwitch.implicitWidth
        + _precisionLabel.implicitWidth + _precisionSection.naturalWidth + 2 * _precisionRow.spacing
    // The gaps between the rows above the chart, the chart and Apply.
    readonly property real _contentGaps: 2 * _content.spacing
    // Every row always shows (round 7): the same height whatever is on.
    readonly property real _topFitHeight: 2 * _rowHeight + Style.dp(4)
        + _precisionRowHeight + 1 + 2 * _rowHeight + Style.dp(4)
        + 3 * _topSpacing
    // Wide: the Precision mode row (Precision on), or the chart block at its
    // default size: Chosen Point, the square and the bars right next to it,
    // the same in Basic and Advanced (round 8).
    // (Plus the scroll area's own room: its scroll bar's.)
    // The axis list's width, when shown.
    readonly property real _axisListWidth: Style.dp(160)
    readonly property real _fitWidth: Math.ceil(2 * _margin + Style.dp(4)
        + (deviceWide ? _axisListWidth + _body.spacing : 0)
        + Math.max(0, _scroll.width - _scroll.availableWidth) + Math.max(
        _precisionRowWidth,
        _chart.leftRoom + _defaultChart + _graph.barsGap + _graph.barsWidth,
        _chart.readoutsWidth))
    readonly property real _fitHeight: Math.ceil(2 * _margin + _topFitHeight
        + _contentGaps + _chart.slotY + _defaultChart + _chart.belowRoom
        + _bottomBlock.fitHeight + Style.dp(8) + _buttons.fitHeight)

    // +---------------------------------------------------------------------
    // | Pieces

    // A row's name in the label column (above its choices when narrow).
    component RowLabel: Label {
        // Grey with its row's choices (round 7).
        property bool off: false
        width: _root._narrow ? (parent ? parent.width : implicitWidth) : _root._labelWidth
        height: _root._rowHeight
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        color: off ? Style.fgDisabled : U.Universal.foreground
    }

    // A choice with an optional tooltip (S136).
    component Choice: RadioButton {
        property string tip: ""
        // First column: the shared width; second: its own.
        property bool firstColumn: false
        autoExclusive: false
        checkable: false
        height: _root._rowHeight
        width: firstColumn && !_root._narrow
            ? _root._choiceWidth
            : Math.min(implicitWidth, parent ? parent.width : implicitWidth)
        ToolTip.visible: hovered && tip.length > 0
        ToolTip.text: tip
    }

    // One curve's part of the chart area (S155), laid out around the one
    // chart square the area keeps in place. Round 8: nothing moves between
    // Basic and Advanced. Both always show, the one not in use grey: Start
    // from above the editor's curve-type row, the Response Curve action's
    // own editor (Chosen Point left of the square, the square, Deadzone
    // under it) and Fine-tune under the readouts. Advanced: the curve's
    // editor, usable, its grid on the square. Basic: the model's placeholder
    // curve in the same editor, grey with no grid (the window's graph draws
    // the Basic chart in the square).
    component CurvePart: Item {
        id: _curve

        // "normal" or "precision"
        property string which: "normal"
        property string kind: "basic"
        property int curvature: 0
        property int outputRange: 100
        property string pick: ""
        property var editor: null
        property color tint: Style.accent

        readonly property bool advanced: kind === "advanced"

        // The Start from row's height: the area keeps this much room above
        // the editor.
        readonly property real startRowHeight: _startRow.implicitHeight
        readonly property real fineTuneHeight: _fineTune.implicitHeight
        // Where the editor's grid square sits in it, and the editor's height
        // under the square, once laid out (0 until then).
        readonly property real gridX: _editorLoader.gridX
        readonly property real gridY: _editorLoader.gridY
        readonly property real gridBelow: _editorLoader.gridBelow

        readonly property string curvatureTip: _model.shape === "one-end"
            ? "0 is unchanged. Above 0: gentler near the gentle end, quicker at the other end. "
              + "Below 0: quicker near the gentle end. ±100 is the strongest."
            : "0 is unchanged. Above 0: gentler near the center, quicker at the edges. "
              + "Below 0: quicker near the center. ±100 is the strongest."
        readonly property string outputTip: _model.shape === "one-end"
            ? "Full throttle gives this much output."
            : "Full stick gives this much output."

        // Basic: Start from, then Fine-tune (grey in Advanced, round 8).
        Item {
            objectName: "sensitivity_" + _curve.which + "Basic"
            anchors.fill: parent
            enabled: _root._editable && !_curve.advanced

            RowLayout {
                id: _startRow
                objectName: "sensitivity_" + _curve.which + "StartFrom"
                x: _chart.slotX
                y: 0
                // From the square's left edge to the area's right (wraps
                // only when even that is too narrow).
                width: Math.max(_chart.size + _chart.barsRoom, _chart.width - _chart.slotX)
                spacing: Style.dp(12)

                Label {
                    text: "Start from"
                    Layout.alignment: Qt.AlignVCenter
                    color: _startRow.enabled ? U.Universal.foreground : Style.fgDisabled
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: Style.dp(6)
                    Repeater {
                        model: ["Linear", "Gentle", "Very gentle", "Half speed"]
                        Button {
                            required property string modelData
                            objectName: "sensitivity_" + _curve.which + "Pick_" + modelData.replace(" ", "_")
                            text: modelData
                            // The pick these values match is lit.
                            highlighted: !_curve.advanced && _curve.pick === modelData
                            onClicked: {
                                _root._model.quickPick(_curve.which, modelData)
                                _root._commit()
                            }
                        }
                    }
                }
            }

            // Left, the area's full width, below the readouts (round 6,
            // item 6).
            ColumnLayout {
                id: _fineTune
                objectName: "sensitivity_" + _curve.which + "FineTune"
                x: 0
                y: _chart.fineTuneY
                width: _chart.width
                spacing: Style.dp(4)

                SectionHeading { text: "Fine-tune"; Layout.fillWidth: true }

                GridLayout {
                    Layout.fillWidth: true
                    columns: _root._narrow ? 1 : 3
                    columnSpacing: Style.dp(8)
                    rowSpacing: Style.dp(4)

                    // Curvature is always lit in Basic (round 6, 2026-12-06):
                    // moving it turns Gentle at on.
                    Label {
                        objectName: "sensitivity_" + _curve.which + "CurvatureLabel"
                        text: "Curvature"
                    }
                    Slider {
                        objectName: "sensitivity_" + _curve.which + "CurvatureSlider"
                        property string tip: _curve.curvatureTip
                        Layout.fillWidth: true
                        Layout.minimumWidth: Style.dp(60)
                        Layout.preferredWidth: Style.dp(160)
                        from: -100
                        to: 100
                        stepSize: 1
                        snapMode: Slider.SnapAlways
                        value: _curve.curvature
                        // A drag is one step, ended on release; a key press is one.
                        onMoved: {
                            _root._set(_curve.which + "Curvature", Math.round(value))
                            if (!pressed)
                                _root._commit()
                        }
                        onPressedChanged: if (!pressed) _root._commit()
                        ToolTip.visible: hovered && !pressed
                        ToolTip.text: tip
                    }
                    SpinBox {
                        objectName: "sensitivity_" + _curve.which + "CurvatureBox"
                        property string tip: _curve.curvatureTip
                        editable: true
                        from: -100
                        to: 100
                        value: _curve.curvature
                        validator: RegularExpressionValidator { regularExpression: /-?\d{0,4}/ }
                        // An arrow held down is one step, ended on release.
                        readonly property bool held: up.pressed || down.pressed
                        onValueModified: {
                            _root._set(_curve.which + "Curvature", value)
                            if (!held)
                                _root._commit()
                        }
                        onHeldChanged: if (!held) _root._commit()
                        ToolTip.visible: hovered
                        ToolTip.text: tip
                    }

                    Label { text: "Output range" }
                    Slider {
                        objectName: "sensitivity_" + _curve.which + "OutputSlider"
                        property string tip: _curve.outputTip
                        Layout.fillWidth: true
                        Layout.minimumWidth: Style.dp(60)
                        Layout.preferredWidth: Style.dp(160)
                        from: 10
                        to: 100
                        stepSize: 1
                        snapMode: Slider.SnapAlways
                        value: _curve.outputRange
                        onMoved: {
                            _root._set(_curve.which + "Output", Math.round(value))
                            if (!pressed)
                                _root._commit()
                        }
                        onPressedChanged: if (!pressed) _root._commit()
                        ToolTip.visible: hovered && !pressed
                        ToolTip.text: tip
                    }
                    RowLayout {
                        SpinBox {
                            objectName: "sensitivity_" + _curve.which + "OutputBox"
                            property string tip: _curve.outputTip
                            editable: true
                            from: 10
                            to: 100
                            value: _curve.outputRange
                            validator: RegularExpressionValidator { regularExpression: /-?\d{0,4}/ }
                            readonly property bool held: up.pressed || down.pressed
                            onValueModified: {
                                _root._set(_curve.which + "Output", value)
                                if (!held)
                                    _root._commit()
                            }
                            onHeldChanged: if (!held) _root._commit()
                            ToolTip.visible: hovered
                            ToolTip.text: tip
                        }
                        Label { text: "%" }
                    }
                }
            }
        }

        // The Response Curve action's own editor (one owner for curves:
        // action_plugins/response_curve), always there: Advanced on the
        // window's private copy, usable; Basic on the placeholder, grey.
        Item {
            objectName: "sensitivity_" + _curve.which + "Advanced"
            anchors.fill: parent
            enabled: _root._editable && _curve.advanced

            Loader {
                id: _editorLoader
                objectName: "sensitivity_" + _curve.which + "CurveEditor"
                // The editor's grid lands on the chart square.
                x: _chart.slotX - (gridX > 0 ? gridX : _chart.leftRoom)
                y: _chart.slotY - (gridY > 0 ? gridY : _chart.gridTop)
                width: (gridX > 0 ? gridX : _chart.leftRoom) + _chart.size + Style.dp(4)
                height: item ? item.implicitHeight : 0

                // Where the editor's grid sits inside it, and its height
                // under the grid (read once laid out).
                property real gridX: 0
                property real gridY: 0
                property real gridBelow: 0
                property var editor: _curve.advanced ? _curve.editor : _model.placeholderEditor
                onEditorChanged: _load()
                Component.onCompleted: _load()
                onLoaded: _measureLater.restart()

                // Created with its action set, as ActionNode does: the
                // editor reads action.deadzone as it is made.
                function _load() {
                    if (!editor || !editor.qmlPath) {
                        setSource("")
                        return
                    }
                    setSource(Qt.resolvedUrl(editor.qmlPath), { action: editor })
                }

                function _find(item, name) {
                    if (!item)
                        return null
                    if (item.objectName === name)
                        return item
                    for (let i = 0; i < item.children.length; ++i) {
                        const got = _find(item.children[i], name)
                        if (got)
                            return got
                    }
                    return null
                }

                // The editor's grid square: its gridRect (the host anchor),
                // else the grid image's place.
                function _measure() {
                    if (!item)
                        return
                    let r = null
                    if (item.gridRect !== undefined && item.gridRect.width > 0) {
                        r = item.gridRect
                    } else {
                        const grid = _find(item, "responseCurveGrid")
                        if (!grid)
                            return
                        const p = grid.mapToItem(item, 0, 0)
                        r = Qt.rect(p.x, p.y, grid.width, grid.height)
                    }
                    gridX = r.x
                    gridY = r.y
                    gridBelow = Math.max(0, item.implicitHeight - r.y - r.height)
                }

                Timer {
                    id: _measureLater
                    interval: 1
                    onTriggered: _editorLoader._measure()
                }
                Connections {
                    target: _editorLoader.item
                    ignoreUnknownSignals: true
                    function onImplicitHeightChanged() { _measureLater.restart() }
                    function onWidthChanged() { _measureLater.restart() }
                    function onGridRectChanged() { _measureLater.restart() }
                }
                Connections {
                    target: _chart
                    function onSizeChanged() { _measureLater.restart() }
                }
            }

            // RestoreNone: the editor is replaced as a whole, so there is
            // nothing to restore, and restoring wrote the property "from
            // elsewhere" (a qt.qml.binding.removal notice at every open).
            // Chosen Point left of the square (round 8); no grid in Basic
            // (the window's graph draws the chart there).
            Binding {
                target: _editorLoader.item
                property: "pointBoxesLeft"
                restoreMode: Binding.RestoreNone
                value: true
                when: !!_editorLoader.item && _editorLoader.item.pointBoxesLeft !== undefined
            }
            Binding {
                target: _editorLoader.item
                property: "showGrid"
                restoreMode: Binding.RestoreNone
                value: _curve.advanced
                when: !!_editorLoader.item && _editorLoader.item.showGrid !== undefined
            }

            // The window's menu rows after the editor's own (A30), and a
            // finished edit ends one Undo step.
            Binding {
                target: _editorLoader.item
                property: "extraActions"
                restoreMode: Binding.RestoreNone
                value: _root._windowActions
                when: !!_editorLoader.item && _editorLoader.item.extraActions !== undefined
            }
            Connections {
                target: _editorLoader.item
                ignoreUnknownSignals: true
                function onEditFinished() { _root._commit() }
            }

            // The chart's size, so it is the same in Basic and Advanced.
            Binding {
                target: _editorLoader.item
                property: "fixedSize"
                restoreMode: Binding.RestoreNone
                value: _chart.size
                when: !!_editorLoader.item && _editorLoader.item.fixedSize !== undefined
            }
        }
    }

    // +---------------------------------------------------------------------
    // | Layout

    ColumnLayout {
        id: _page
        objectName: "sensitivityPage"
        anchors.fill: parent
        anchors.margins: _root._margin
        spacing: Style.dp(8)

        // Right-click anywhere (A29); text boxes and the Response Curve
        // editor's chart keep their own menus (the nearest one opens).
        ContextMenu.menu: _menu

        // Editing waits while the profile runs (06 S13); the window can be
        // read. No note line (round 7): the controls are grey and Save's
        // tooltip says why.

        // The device's axes on the left (opened from the input module card,
        // 05 S155; to-do 159 answer 2a), the axis's settings on the right.
        RowLayout {
            id: _body
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Style.dp(12)

            // Every axis of the device, a dot on the ones with sensitivity;
            // a click shows that axis. Each axis keeps its edits until Save
            // or Cancel (answer 3a). Only when opened for the whole device.
            ColumnLayout {
                id: _axisList
                objectName: "sensitivityAxisList"
                visible: _root.deviceWide
                Layout.fillHeight: true
                Layout.preferredWidth: _root._axisListWidth
                Layout.maximumWidth: _root._axisListWidth
                spacing: Style.dp(4)

                Label {
                    text: "Axes"
                    font.bold: true
                }
                ListView {
                    id: _axisView
                    objectName: "sensitivityAxes"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    model: _model.axes
                    ScrollBar.vertical: ScrollBar {}
                    delegate: ItemDelegate {
                        required property var modelData
                        objectName: "sensitivityAxis_" + modelData.key
                        width: ListView.view.width
                        highlighted: modelData.key === _model.inputKey
                        enabled: !_pressPopup.opened
                        onClicked: _root._pickAxis(modelData.key)
                        contentItem: RowLayout {
                            spacing: Style.dp(8)
                            // Unsaved edits (D-NF2-UNSAVED-MARK): the name in
                            // italics and the word "edited" after it.
                            Label {
                                Layout.fillWidth: true
                                text: modelData.name
                                font.italic: !!modelData.edited
                                elide: Text.ElideRight
                            }
                            Label {
                                objectName: "sensitivityAxisEdited_" + modelData.key
                                visible: !!modelData.edited
                                text: "edited"
                                font.italic: true
                                color: Style.fgSoft
                            }
                            Rectangle {
                                objectName: "sensitivityAxisDot_" + modelData.key
                                visible: !!modelData.has
                                implicitWidth: Style.dp(8)
                                implicitHeight: Style.dp(8)
                                radius: width / 2
                                color: Style.accent
                            }
                        }
                    }
                }
                // The key to the dot.
                RowLayout {
                    spacing: Style.dp(6)
                    Rectangle {
                        implicitWidth: Style.dp(8)
                        implicitHeight: Style.dp(8)
                        radius: width / 2
                        color: Style.accent
                    }
                    Label {
                        objectName: "sensitivityAxisKey"
                        text: "has sensitivity"
                        color: Style.fgSoft
                    }
                }
                Label {
                    objectName: "sensitivityAxisEditedKey"
                    text: "<i>edited</i>: changes not saved yet"
                    textFormat: Text.StyledText
                    color: Style.fgSoft
                }
            }

            ScrollView {
                id: _scroll
                objectName: "sensitivityScroll"
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    id: _content
                    width: _scroll.availableWidth
                    spacing: Style.dp(8)

                    // The rows above the chart.
                    ColumnLayout {
                        id: _top
                        objectName: "sensitivityTop"
                        Layout.fillWidth: true
                        spacing: _root._topSpacing

                        // Control style and Gentle at (always shown, round 7).
                        Column {
                            Layout.fillWidth: true
                            spacing: Style.dp(4)

                            Flow {
                                objectName: "sensitivityControlStyle"
                                width: parent.width
                                enabled: _root._editable
                                RowLabel { id: _styleLabel; text: "Control style"; off: !parent.enabled }
                                Choice {
                                    id: _centerRadio
                                    objectName: "sensitivityShapeCenter"
                                    firstColumn: true
                                    text: "Center (sticks)"
                                    checked: _model.shape === "center"
                                    onClicked: _root._choose("shape", "center")
                                }
                                Choice {
                                    objectName: "sensitivityShapeOneEnd"
                                    text: "One end (throttles)"
                                    checked: _model.shape === "one-end"
                                    onClicked: _root._choose("shape", "one-end")
                                }
                            }
                            // Gentle at None / Center / Start / End (round 7): None
                            // in the first choice column, the rest evenly spaced
                            // after it; Center is for Center style, Start and End
                            // for One end; None (no curvature) for either.
                            Flow {
                                id: _gentleRow
                                objectName: "sensitivityGentleAt"
                                width: parent.width
                                enabled: _root._editable
                                RowLabel { id: _gentleLabel; text: "Gentle at"; off: !parent.enabled }
                                Repeater {
                                    model: [
                                        { key: "none", text: "None", style: "" },
                                        { key: "center", text: "Center", style: "center" },
                                        { key: "start", text: "Start", style: "one-end" },
                                        { key: "end", text: "End", style: "one-end" }
                                    ]
                                    Choice {
                                        required property var modelData
                                        required property int index
                                        objectName: "sensitivityGentle"
                                            + modelData.text
                                        // The same gap after each choice.
                                        width: _root._narrow
                                            ? Math.min(implicitWidth, _gentleRow.width)
                                            : implicitWidth + (index < 3 ? _root._colGap : 0)
                                        text: modelData.text
                                        enabled: modelData.style === "" || modelData.style === _model.shape
                                        checked: _model.gentle === modelData.key
                                        onClicked: {
                                            _root._model.setGentle(modelData.key)
                                            _root._commit()
                                        }
                                    }
                                }
                            }
                        }

                        // Precision mode: switch, Precision button [box] [Press…], Hold / Toggle.
                        Flow {
                            id: _precisionRow
                            objectName: "sensitivityPrecisionRow"
                            Layout.fillWidth: true
                            spacing: Style.dp(12)

                            readonly property string switchTip:
                                "Optional. A second curve, used while the precision button is on."

                            Switch {
                                id: _precisionSwitch
                                objectName: "sensitivityPrecisionSwitch"
                                property string tip: _precisionRow.switchTip
                                enabled: _root._editable
                                height: _root._precisionRowHeight
                                checked: _model.precisionOn
                                onToggled: _root._choose("precisionOn", checked)
                                ToolTip.visible: hovered
                                ToolTip.text: tip
                            }
                            Label {
                                id: _precisionLabel
                                objectName: "sensitivityPrecisionLabel"
                                property string tip: _precisionRow.switchTip
                                height: _root._precisionRowHeight
                                verticalAlignment: Text.AlignVCenter
                                font.bold: true
                                color: _precisionSwitch.enabled ? U.Universal.foreground : Style.fgDisabled
                                text: "Precision mode"
                                HoverHandler { id: _precisionLabelHover }
                                ToolTip.visible: _precisionLabelHover.hovered
                                ToolTip.text: tip
                            }

                            // S155: always shown, grey while Precision mode is off
                            // (round 7).
                            Flow {
                                id: _precisionSection
                                objectName: "sensitivityPrecisionSection"
                                enabled: _root._precisionUsable
                                width: Math.min(naturalWidth, _precisionRow.width)
                                spacing: Style.dp(12)

                                readonly property real naturalWidth: _buttonLabel.implicitWidth
                                    + Style.dp(240) + _pressButton.implicitWidth
                                    + _holdRadio.implicitWidth + _toggleRadio.implicitWidth + 4 * spacing

                                Label {
                                    id: _buttonLabel
                                    leftPadding: Style.dp(16)
                                    height: _root._precisionRowHeight
                                    verticalAlignment: Text.AlignVCenter
                                    color: _precisionSection.enabled ? U.Universal.foreground : Style.fgDisabled
                                    text: "Precision button"
                                }
                                Rectangle {
                                    id: _buttonBox
                                    width: Math.min(Style.dp(240), _precisionRow.width)
                                    height: _root._precisionRowHeight
                                    color: "transparent"
                                    border.color: _precisionSection.enabled ? Style.lineStrong : Style.line
                                    border.width: Style.dp(1)
                                    Label {
                                        objectName: "sensitivityButtonText"
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        anchors.margins: Style.dp(8)
                                        elide: Text.ElideRight
                                        text: _model.buttonText.length ? _model.buttonText : "None"
                                        color: !_precisionSection.enabled ? Style.fgDisabled
                                            : _model.buttonText.length ? Style.fg : Style.fgMuted
                                    }
                                }
                                Button {
                                    id: _pressButton
                                    objectName: "sensitivityPressButton"
                                    text: "Press…"
                                    // Lit while the missing button keeps Save off.
                                    highlighted: _root._needsButton
                                    onClicked: _pressPopup.open()
                                }
                                // Hold / Toggle: no label (as Pause/Resume), a tooltip.
                                Choice {
                                    id: _holdRadio
                                    objectName: "sensitivityWorksHeld"
                                    height: _root._precisionRowHeight
                                    tip: "Hold: precision while the button is down. Toggle: one press on, the next press off."
                                    text: "Hold"
                                    checked: _model.works === "held"
                                    onClicked: _root._choose("works", "held")
                                }
                                Choice {
                                    id: _toggleRadio
                                    objectName: "sensitivityWorksSwitched"
                                    height: _root._precisionRowHeight
                                    tip: _holdRadio.tip
                                    text: "Toggle"
                                    checked: _model.works === "switched"
                                    onClicked: _root._choose("works", "switched")
                                }
                            }
                        }

                        Rectangle {
                            objectName: "sensitivityRule"
                            Layout.fillWidth: true
                            implicitHeight: 1
                            color: Style.line
                        }

                        // Normal/Precision (grey on Normal while Precision mode is
                        // off, round 7; usable while the profile runs: it only
                        // picks what is shown) and Curve.
                        Column {
                            Layout.fillWidth: true
                            spacing: Style.dp(4)

                            Flow {
                                objectName: "sensitivityCurveChoice"
                                width: parent.width
                                enabled: _model.precisionOn
                                readonly property string tip:
                                    "Which curve the settings below change. Or click a curve on the chart."
                                RowLabel { id: _choiceLabel; text: "Normal/Precision"; off: !parent.enabled }
                                Choice {
                                    id: _normalRadio
                                    objectName: "sensitivityEditNormal"
                                    firstColumn: true
                                    tip: parent.tip
                                    text: "Normal"
                                    font.bold: checked
                                    U.Universal.foreground: Style.accent
                                    checked: _root._which === "normal"
                                    onClicked: _root.editing = "normal"
                                }
                                Choice {
                                    objectName: "sensitivityEditPrecision"
                                    tip: parent.tip
                                    text: "Precision"
                                    font.bold: checked
                                    U.Universal.foreground: _root._precisionColor
                                    checked: _root._which === "precision"
                                    onClicked: _root.editing = "precision"
                                }
                            }
                            Flow {
                                objectName: "sensitivityCurveKind"
                                width: parent.width
                                enabled: _root._editable
                                readonly property string kind: _root._which === "precision"
                                    ? _model.precisionKind : _model.normalKind
                                RowLabel { id: _curveLabel; text: "Curve"; off: !parent.enabled }
                                Choice {
                                    id: _basicRadio
                                    objectName: "sensitivityKindBasic"
                                    firstColumn: true
                                    tip: "Curvature and Output range, or a Start from pick."
                                    text: "Basic"
                                    checked: parent.kind !== "advanced"
                                    onClicked: _root._setKind(_root._which, "basic")
                                }
                                Choice {
                                    objectName: "sensitivityKindAdvanced"
                                    tip: "Your own points, curve type and deadzone."
                                    text: "Advanced (Response Curve)"
                                    checked: parent.kind === "advanced"
                                    onClicked: _root._setKind(_root._which, "advanced")
                                }
                            }
                        }
                    }

                    // The one chart area (round 3, A7 / A8; round 8): above the
                    // square Start from, then the Response Curve editor's
                    // curve-type row; Chosen Point on its left; the Stick and
                    // Output bars right next to it; Deadzone under it; then the
                    // readouts, centred on the square, and Fine-tune. Every part
                    // shows in Basic and Advanced (the one not in use grey), so
                    // nothing moves between them or between the curves. The
                    // block (Chosen Point, square, bars) is centred left-right.
                    Item {
                        id: _chart
                        objectName: "sensitivityChartArea"
                        Layout.fillWidth: true
                        implicitHeight: fineTuneY + fineTuneHeight

                        readonly property real gap: Style.dp(8)
                        // The bars' room right of the square (none when stacked).
                        readonly property real barsRoom: _root._narrow ? 0
                            : _graph.barsGap + _graph.barsWidth
                        // The editor's grid square inside it, measured (the same
                        // editor for both curves, Basic or Advanced): its left
                        // room (Chosen Point) and top (the curve-type row), and
                        // its height under the square (Deadzone).
                        readonly property real leftRoom: Math.max(_normalPart.gridX, _precisionPart.gridX)
                        readonly property real gridTop: Math.max(_normalPart.gridY, _precisionPart.gridY) || Style.dp(48)
                        readonly property real deadzoneRoom: Math.max(_normalPart.gridBelow,
                            _precisionPart.gridBelow) || Style.dp(112)
                        // The chart block: Chosen Point, the square, the bars.
                        readonly property real blockWidth: leftRoom + size + barsRoom
                        // Kept for the fit-on-open check (round 6): one block now.
                        readonly property real basicBlockWidth: blockWidth
                        readonly property real advancedBlockWidth: blockWidth
                        // The readouts' own width: the Stick at table or the key,
                        // whichever is wider.
                        readonly property real readoutsWidth: Math.max(
                            _stickTable.implicitWidth, _key.naturalWidth)
                        readonly property real fineTuneHeight: Math.max(
                            _normalPart.fineTuneHeight, _precisionPart.fineTuneHeight)
                        // Under the square: the editor's Deadzone rows beside the
                        // bars' labels (wide) or above the stacked bars (narrow).
                        readonly property real belowChart: _root._narrow
                            ? deadzoneRoom + Style.dp(16) + Style.dp(80) + _graph.labelsHeight
                            : Math.max(deadzoneRoom, _graph.labelsHeight)
                        // Room under the square (for the size and the fit): the
                        // above, the readouts, then Fine-tune.
                        readonly property real belowRoom: belowChart + Style.dp(16)
                            + _readouts.implicitHeight + Style.dp(12) + fineTuneHeight
                        readonly property real _byWidth: _root._narrow
                            ? width - leftRoom - Style.dp(4)
                            : width - leftRoom - barsRoom
                        // The window's free height: what the scroll area shows
                        // less everything above and below the chart.
                        readonly property real _byHeight: _scroll.availableHeight
                            - _top.implicitHeight - _bottomBlock.fitHeight
                            - _root._contentGaps - slotY - belowRoom
                        readonly property real size: Math.round(Math.max(Style.dp(100), Math.min(
                            _byWidth, Style.dp(560), Math.max(Style.dp(300), _byHeight))))
                        // The block's left edge, centred; the square past Chosen
                        // Point.
                        readonly property real blockX: Math.round(Math.max(0, (width - blockWidth) / 2))
                        readonly property real slotX: blockX + leftRoom
                        // Start from, a gap, then the editor down to its grid.
                        readonly property real startRowHeight: Math.max(
                            _normalPart.startRowHeight, _precisionPart.startRowHeight)
                        readonly property real slotY: startRowHeight + gap + gridTop
                        readonly property real readoutsY: slotY + size + belowChart + Style.dp(16)
                        readonly property real fineTuneY: readoutsY + _readouts.implicitHeight + Style.dp(12)

                        readonly property string which: _root._which
                        readonly property string _kind: which === "precision" ? _model.precisionKind : _model.normalKind

                        // The block's place (for checks; draws nothing).
                        Item {
                            objectName: "sensitivityChartBlock"
                            x: _chart.blockX
                            width: _chart.blockWidth
                            height: _chart.slotY + _chart.size
                        }

                        SensitivityWindowGraph {
                            id: _graph
                            objectName: "sensitivityGraphPart"
                            x: _chart.slotX
                            y: _chart.slotY
                            size: _chart.size
                            stacked: _root._narrow
                            stackedBarsY: _chart.size + _chart.deadzoneRoom + Style.dp(16)
                            normalValues: _model.graphNormal
                            precisionValues: _model.graphPrecision
                            showPrecision: _model.precisionOn
                            editing: _chart.which
                            chartShown: _chart._kind !== "advanced"
                            liveValue: _model.liveValue
                            outputValue: _model.outputNow
                            shape: _model.shape
                            dotOnPrecision: _model.precisionLive === "on"
                            barsTip: _root._previewTip
                            outputTip: _model.outputTip
                            dotTip: _root._dotTip
                            // Round 4, item 3: a click on the faint curve edits it.
                            onCurveClicked: function(which) { _root.editing = which }
                        }

                        CurvePart {
                            id: _normalPart
                            objectName: "sensitivityNormal"
                            anchors.fill: parent
                            visible: _chart.which === "normal"
                            which: "normal"
                            kind: _model.normalKind
                            curvature: _model.normalCurvature
                            outputRange: _model.normalOutput
                            pick: _model.normalPick
                            editor: _model.normalCurveEditor
                            tint: Style.accent
                        }
                        CurvePart {
                            id: _precisionPart
                            objectName: "sensitivityPrecision"
                            anchors.fill: parent
                            visible: _chart.which === "precision"
                            which: "precision"
                            kind: _model.precisionKind
                            curvature: _model.precisionCurvature
                            outputRange: _model.precisionOutput
                            pick: _model.precisionPick
                            editor: _model.precisionCurveEditor
                            tint: _root._precisionColor
                        }

                        // Under the chart block, centred on the square (round 8):
                        // the Stick at table, then the key. Narrow: full width.
                        ColumnLayout {
                            id: _readouts
                            objectName: "sensitivityReadouts"
                            x: _root._narrow ? 0 : Math.max(0, Math.round(
                                _chart.slotX + (_chart.size - width) / 2))
                            y: _chart.readoutsY
                            width: _root._narrow ? _chart.width : Math.min(_chart.readoutsWidth, _chart.width)
                            spacing: Style.dp(8)

                            // S155: output at 25/50/75/100 % of the stick, per curve.
                            GridLayout {
                                id: _stickTable
                                objectName: "sensitivityStickTable"
                                Layout.alignment: Qt.AlignHCenter
                                visible: !_root._narrow
                                columns: 5
                                columnSpacing: Style.dp(24)
                                rowSpacing: Style.dp(4)

                                Label { text: "Stick at"; color: Style.fgMuted }
                                Repeater {
                                    model: ["25 %", "50 %", "75 %", "100 %"]
                                    Label {
                                        required property string modelData
                                        color: Style.fgMuted
                                        text: modelData
                                    }
                                }
                                Repeater {
                                    model: _root._stickCells
                                    Label {
                                        required property var modelData
                                        objectName: modelData.name
                                        enabled: !modelData.off
                                        // Grey (round 7): the name keeps a faint tint.
                                        color: !modelData.off ? modelData.tint
                                            : modelData.tint === Style.fg ? Style.fgDisabled
                                            : Qt.rgba(modelData.tint.r, modelData.tint.g, modelData.tint.b, 0.45)
                                        text: modelData.text
                                    }
                                }
                            }

                            // Narrow: the same, one wrapped line per curve.
                            ColumnLayout {
                                objectName: "sensitivityStickList"
                                Layout.fillWidth: true
                                Layout.topMargin: Style.dp(4)
                                visible: _root._narrow
                                spacing: Style.dp(2)
                                Label {
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
                                    color: Style.fgMuted
                                    text: "Stick at 25 % · 50 % · 75 % · 100 %"
                                }
                                Repeater {
                                    model: _model.stickTable
                                    Label {
                                        required property var modelData
                                        readonly property bool off: modelData.curve === "precision" && !_model.precisionOn
                                        Layout.fillWidth: true
                                        wrapMode: Text.WordWrap
                                        enabled: !off
                                        opacity: off ? 0.45 : 1
                                        color: modelData.curve === "precision" ? _root._precisionColor : Style.accent
                                        text: modelData.name + ": " + modelData.values.map(
                                            function(v) { return v + " %" }).join(" · ")
                                    }
                                }
                            }

                            // The key, below the table (round 4, item 11).
                            Flow {
                                id: _key
                                objectName: "sensitivityGraphKey"
                                property string tip: _root._dotTip
                                Layout.alignment: Qt.AlignHCenter
                                Layout.preferredWidth: Math.min(naturalWidth + 1, _readouts.width)
                                Layout.topMargin: Style.dp(8)
                                spacing: Style.dp(14)
                                HoverHandler { id: _keyHover }
                                ToolTip.visible: _keyHover.hovered
                                ToolTip.text: tip

                                readonly property real naturalWidth: _keyNormal.implicitWidth
                                    + _keyPrecision.implicitWidth + _keyUnchanged.implicitWidth + 2 * spacing

                                Row {
                                    id: _keyNormal
                                    spacing: Style.dp(6)
                                    Rectangle {
                                        width: Style.dp(18); height: Style.dp(2)
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: _graph.normalColor
                                    }
                                    Label { text: "Normal"; color: Style.fgSoft }
                                }
                                // Always there, grey while Precision mode is off (round 7).
                                Row {
                                    id: _keyPrecision
                                    objectName: "sensitivityKeyPrecision"
                                    enabled: _model.precisionOn
                                    spacing: Style.dp(6)
                                    Rectangle {
                                        width: Style.dp(18); height: Style.dp(2)
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: _graph.precisionColor
                                        opacity: _keyPrecision.enabled ? 1 : 0.45
                                    }
                                    Label {
                                        objectName: "sensitivityKeyPrecisionText"
                                        text: "Precision"
                                        color: _keyPrecision.enabled ? Style.fgSoft : Style.fgDisabled
                                    }
                                }
                                Row {
                                    id: _keyUnchanged
                                    spacing: Style.dp(6)
                                    Rectangle {
                                        width: Style.dp(18); height: Style.dp(1)
                                        anchors.verticalCenter: parent.verticalCenter
                                        color: Style.fgMuted
                                    }
                                    Label { text: "Unchanged"; color: Style.fgSoft }
                                }
                            }
                        }
                    }

                    // Apply to other axes on <device> (S155, S156): the words on
                    // one line (wrapped if long), the axes on the next (round 6,
                    // item 7). Left, full width.
                    // Always shown (round 7): grey, with "no other axes" on its
                    // second line, when the device has no other axis.
                    ColumnLayout {
                        id: _bottomBlock
                        objectName: "sensitivityAlsoUseFor"
                        Layout.fillWidth: true
                        enabled: _root._editable && _model.alsoAxes.length > 0
                        spacing: Style.dp(4)

                        // Its height (for the default size): the same with or
                        // without other axes (a line is as tall as a tick box).
                        readonly property real fitHeight: _applyLabel.implicitHeight + spacing
                            + Math.max(_alsoAxes.implicitHeight, _tickProbe.implicitHeight)

                        Label {
                            id: _applyLabel
                            objectName: "sensitivityApplyLabel"
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            color: _bottomBlock.enabled ? U.Universal.foreground : Style.fgDisabled
                            text: "Apply to other axes on "
                                + (_root.deviceName.length ? _root.deviceName : "this device") + ":"
                        }
                        // Measures a tick box's height; never shown.
                        CheckBox {
                            id: _tickProbe
                            visible: false
                            Layout.preferredHeight: 0
                            text: "Y"
                        }
                        Label {
                            objectName: "sensitivityNoOtherAxes"
                            visible: _model.alsoAxes.length === 0
                            Layout.preferredHeight: _tickProbe.implicitHeight
                            verticalAlignment: Text.AlignVCenter
                            color: Style.fgDisabled
                            text: "no other axes"
                        }
                        Flow {
                            id: _alsoAxes
                            objectName: "sensitivityAlsoAxes"
                            Layout.fillWidth: true
                            visible: _model.alsoAxes.length > 0
                            spacing: Style.dp(16)
                            Repeater {
                                model: _model.alsoAxes
                                CheckBox {
                                    required property var modelData
                                    objectName: "sensitivityAlso_" + modelData.key
                                    text: modelData.name
                                    checked: !!modelData.ticked
                                    onToggled: {
                                        // The model change rebuilds this row (and
                                        // its context), so keep the window first.
                                        const win = _root
                                        win._model.setAlsoAxis(modelData.key, checked)
                                        win._commit()
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // The buttons wrap at narrow sizes. Why Save is off (S156, S158),
        // or why a Save was refused, is Save's tooltip (round 6, item 2): a
        // grey button takes no hover, so its frame reads it.
        Flow {
            id: _buttons
            Layout.fillWidth: true
            spacing: Style.dp(8)
            layoutDirection: Qt.RightToLeft

            readonly property real fitHeight: _saveButton.implicitHeight

            Item {
                id: _saveFrame
                objectName: "sensitivitySaveFrame"
                property string tip: _root._saveTip
                implicitWidth: _saveButton.implicitWidth
                implicitHeight: _saveButton.implicitHeight
                width: implicitWidth
                height: implicitHeight
                HoverHandler { id: _saveHover }
                ToolTip.visible: _saveHover.hovered && tip.length > 0
                ToolTip.text: tip

                Button {
                    id: _saveButton
                    objectName: "sensitivitySave"
                    anchors.fill: parent
                    text: "Save"
                    highlighted: true
                    enabled: _model.canSave && !_model.running
                    onClicked: _root._save()
                }
            }
            Button {
                objectName: "sensitivityCancel"
                text: "Cancel"
                onClicked: {
                    _model.traceCancel()
                    _root.close()
                }
            }
            Item { width: Style.dp(40); height: 1 }
            // Always shown (round 7); grey when the axis has no saved
            // sensitivity or the profile runs.
            DangerButton {
                id: _removeButton
                objectName: "sensitivityRemove"
                enabled: _model.hasSensitivity && !_model.running
                text: "Remove"
                onClicked: _root._askRemove()
            }
        }
    }

    // +---------------------------------------------------------------------
    // | Press… (S158): the next press of a stick button or key the input
    // | modules read (an unticked button isn't heard); a held Esc cancels.

    Connections {
        target: _root._model
        function onCaptureDone(ok) {
            _pressPopup.close()
            if (ok)
                _root._commit()
        }
    }

    Popup {
        id: _pressPopup
        objectName: "sensitivityPressPopup"
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        width: Math.min(Style.dp(360), _root.width - Style.dp(24))
        dim: true
        modal: true
        focus: true
        closePolicy: Popup.NoAutoClose
        onAboutToShow: _root._model.startCapture()
        onOpened: _escCatcher.forceActiveFocus()
        // Closed some other way (the window closing): stop listening.
        onClosed: {
            _escHold.stop()
            if (_root._model.capturing)
                _root._model.cancelCapture()
        }

        // Esc held 1 s cancels (a tap does nothing; auto-repeat is ignored).
        // Read through the window's focus: the model hears only the input
        // modules' claimed buttons and keys.
        Timer {
            id: _escHold
            objectName: "sensitivityEscHold"
            interval: 1000
            repeat: false
            onTriggered: {
                if (_root._model.capturing)
                    _root._model.cancelCapture()
                _pressPopup.close()
            }
        }

        contentItem: Item {
            id: _escCatcher
            objectName: "sensitivityEscCatcher"
            focus: true
            implicitWidth: _prompt.implicitWidth
            implicitHeight: _prompt.implicitHeight

            Keys.onPressed: function(event) {
                if (event.key !== Qt.Key_Escape)
                    return
                event.accepted = true
                if (!event.isAutoRepeat && !_escHold.running)
                    _escHold.start()
            }
            Keys.onReleased: function(event) {
                if (event.key !== Qt.Key_Escape)
                    return
                event.accepted = true
                if (!event.isAutoRepeat)
                    _escHold.stop()
            }
            Label {
                id: _prompt
                objectName: "sensitivityPressPrompt"
                width: parent.width
                wrapMode: Text.WordWrap
                text: "Press a stick button or key. Hold Esc to cancel."
            }
        }
    }
}
