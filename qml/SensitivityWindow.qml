// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Device
import Gremlin.Style
import Gremlin.UI
import "helpers.js" as Helpers
import "confirm.js" as Confirm

// The Sensitivity window (05 S155-S160): one axis's Normal curve and an
// optional Precision curve chosen by a stick button or key; each curve
// Basic or Advanced (Response Curve). Rows on shared columns (Control
// style; Precision mode; Normal/Precision; Curve), then one chart area whose
// square keeps its place and size in Basic and Advanced and for both curves
// (round 3, A7 / A8; round 4, A28 / A20). The chart previews the stick live,
// Run on or off (S160). Opened from an axis row's Sensitivity… on Device
// Bindings (S126); one window, re-used, as History. Save and Remove write
// through the page's model, one Undo step per axis (S127). No Escape-closes:
// Press… listens for a held Esc, and some sticks send Esc.
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _root
    objectName: "sensitivityWindow"

    // The default size is the content's own size with Precision mode on
    // (round 4, item 12): no empty space right or below.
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
    title: _model.title.length
        ? _model.title
        : "Sensitivity — " + deviceName + " · " + inputTitle

    // Set by the Device Bindings page (openSensitivity), then load().
    property string deviceGuid: ""
    property string deviceName: ""
    property string inputKey: ""
    property string inputTitle: ""
    property string mode: "Default"
    property var layoutModel: null

    // Made by ModelFactory (PYSIDE-1407); it lives as long as this window.
    readonly property SensitivityWindowModel _model: ModelFactory.create("SensitivityWindowModel", _root)

    // The curve the settings below the rule change ("normal" or
    // "precision"): the Normal/Precision row, or a click on a curve.
    property string editing: "normal"
    readonly property string _which: _model.precisionOn && editing === "precision"
        ? "precision" : "normal"

    // A Press… still listening stops with the window.
    onClosing: if (_model.capturing) _model.cancelCapture()

    readonly property bool _wide: width >= Style.dp(760)
    // Labels go above their controls in a narrow window (or at a large UI scale).
    readonly property bool _narrow: width < Style.dp(520)

    readonly property color _precisionColor: Style.series[3]

    // Reads the axis (S157); asked again, it reads it again.
    function load() {
        editing = "normal"
        _model.layout = layoutModel
        _model.open(inputKey)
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
        if (!_model.dirty) {
            go()
            return
        }
        Confirm.ask(_root, {
            title: "Discard your changes to " + (inputTitle.length ? inputTitle : "this axis") + "?",
            text: "The window has changes that aren't saved.",
            action: "Discard",
            onAccept: go
        })
    }

    // One place for the model's setters.
    function _set(name, value) {
        _model[name] = value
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
                + (inputTitle.length ? "the " + inputTitle : "this axis") + "?",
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

    // Basic → Advanced at once; Advanced → Basic asks first only when the
    // Advanced curve was changed (round 4, item 2).
    function _setKind(which, kind) {
        if (kind === _model[which + "Kind"])
            return
        if (kind === "advanced" || !_model.advancedEdited(which)) {
            _model.setKind(which, kind)
            return
        }
        Confirm.ask(_root, {
            title: "Replace your custom curve?",
            text: "Your custom curve will be replaced by the Basic curve.",
            action: "Replace",
            onAccept: function() { _root._model.setKind(which, kind) }
        })
    }

    // The precision button is what keeps Save off (S156): Press… is lit.
    readonly property bool _needsButton: !_model.running && _model.precisionOn
        && _model.buttonText.length === 0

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
                text: row.name
            })
            for (var i = 0; i < row.values.length; ++i)
                cells.push({
                    name: "sensitivityStick_" + row.curve + "_" + i,
                    tint: Style.fg,
                    text: row.values[i] + " %"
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
        _gentleStartRadio.implicitWidth, _normalRadio.implicitWidth,
        _basicRadio.implicitWidth) + _colGap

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
    readonly property real _topFitHeight: _rowHeight
        + (_model.shape === "one-end" ? _rowHeight + Style.dp(4) : 0)
        + _precisionRowHeight + 1 + 2 * _rowHeight + Style.dp(4)
        + 3 * _topSpacing
    readonly property real _fitWidth: Math.ceil(2 * _margin + Style.dp(4) + Math.max(
        _precisionRowWidth,
        _graph.chartX + _defaultChart + _chart.xyWidth + _chart.readoutsGap + _chart.readoutsWidth,
        _applyLabel.implicitWidth + Style.dp(16) + Style.dp(240)))
    readonly property real _fitHeight: Math.ceil(2 * _margin + _topFitHeight
        + 2 * _content.spacing + _chart.slotY + _defaultChart + _chart.belowRoom
        + _bottomBlock.fitHeight + Style.dp(8) + _buttons.fitHeight)

    // +---------------------------------------------------------------------
    // | Pieces

    // A row's name in the label column (above its choices when narrow).
    component RowLabel: Label {
        width: _root._narrow ? (parent ? parent.width : implicitWidth) : _root._labelWidth
        height: _root._rowHeight
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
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
    // chart square the area keeps in place. Basic: Start from above the
    // square, Fine-tune below it (the window's graph draws the chart).
    // Advanced: the Response Curve action's own editor, placed so its grid
    // lies exactly on the square (its type row above, X / Y to the right,
    // Deadzone below).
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

        // The Start from row's height: the area keeps this much room above
        // the square.
        readonly property real startRowHeight: _startRow.implicitHeight
        // Where this part ends, in the chart area.
        readonly property real partBottom: kind === "advanced"
            ? _editorLoader.y + _editorLoader.height
            : _fineTune.y + _fineTune.implicitHeight

        readonly property string curvatureTip: _model.shape === "one-end"
            ? "0 is unchanged. Above 0: gentler near the gentle end, quicker at the other end. "
              + "Below 0: quicker near the gentle end. ±100 is the strongest."
            : "0 is unchanged. Above 0: gentler near the center, quicker at the edges. "
              + "Below 0: quicker near the center. ±100 is the strongest."
        readonly property string outputTip: _model.shape === "one-end"
            ? "Full throttle gives this much output."
            : "Full stick gives this much output."

        // Basic: Start from, then Fine-tune.
        Item {
            objectName: "sensitivity_" + _curve.which + "Basic"
            anchors.fill: parent
            visible: _curve.kind !== "advanced"

            RowLayout {
                id: _startRow
                objectName: "sensitivity_" + _curve.which + "StartFrom"
                x: _chart.slotX
                y: _chart.slotY - _chart.gap - height
                width: _chart.rightOfChart - _chart.slotX
                spacing: Style.dp(12)

                Label { text: "Start from"; Layout.alignment: Qt.AlignVCenter }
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
                            highlighted: _curve.pick === modelData
                            onClicked: _root._model.quickPick(_curve.which, modelData)
                        }
                    }
                }
            }

            ColumnLayout {
                id: _fineTune
                objectName: "sensitivity_" + _curve.which + "FineTune"
                x: _chart.slotX
                y: _chart.slotY + _chart.size + Style.dp(10)
                width: _chart.rightOfChart - _chart.slotX
                spacing: Style.dp(4)

                SectionHeading { text: "Fine-tune"; Layout.fillWidth: true }

                GridLayout {
                    Layout.fillWidth: true
                    columns: _root._narrow ? 1 : 3
                    columnSpacing: Style.dp(8)
                    rowSpacing: Style.dp(4)

                    Label { text: "Curvature" }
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
                        onMoved: _root._set(_curve.which + "Curvature", Math.round(value))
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
                        onValueModified: _root._set(_curve.which + "Curvature", value)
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
                        onMoved: _root._set(_curve.which + "Output", Math.round(value))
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
                            onValueModified: _root._set(_curve.which + "Output", value)
                            ToolTip.visible: hovered
                            ToolTip.text: tip
                        }
                        Label { text: "%" }
                    }
                }
            }
        }

        // Advanced: the Response Curve action's own editor on the window's
        // private copy (one owner for curves: action_plugins/response_curve).
        Item {
            objectName: "sensitivity_" + _curve.which + "Advanced"
            anchors.fill: parent
            visible: _curve.kind === "advanced"

            Loader {
                id: _editorLoader
                objectName: "sensitivity_" + _curve.which + "CurveEditor"
                // The editor's grid lands on the chart square.
                x: _chart.slotX - gridX
                y: _chart.slotY - gridY
                width: _chart.rightOfChart - _chart.slotX + gridX
                height: item ? item.implicitHeight : 0

                // Where the editor's grid sits inside it (read once laid out).
                property real gridX: 0
                property real gridY: 0
                property var editor: _curve.kind === "advanced" ? _curve.editor : null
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

                function _measure() {
                    const grid = _find(item, "responseCurveGrid")
                    if (!grid)
                        return
                    const p = grid.mapToItem(item, 0, 0)
                    gridX = p.x
                    gridY = p.y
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
                }
                Connections {
                    target: _chart
                    function onSizeChanged() { _measureLater.restart() }
                }
            }

            // The chart's size, so it is the same in Basic and Advanced.
            Binding {
                target: _editorLoader.item
                property: "fixedSize"
                value: _chart.size
                when: !!_editorLoader.item && _editorLoader.item.fixedSize !== undefined
            }
        }
    }

    // +---------------------------------------------------------------------
    // | Layout

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: _root._margin
        spacing: Style.dp(8)

        // Editing waits while the profile runs (06 S13); the window can be read.
        Label {
            objectName: "sensitivityRunningNote"
            Layout.fillWidth: true
            visible: _model.running
            wrapMode: Text.WordWrap
            color: Style.warn
            text: "Profile running: stop it to edit"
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

                    // Control style (and Gentle at for One end).
                    Column {
                        Layout.fillWidth: true
                        spacing: Style.dp(4)

                        Flow {
                            objectName: "sensitivityControlStyle"
                            width: parent.width
                            RowLabel { id: _styleLabel; text: "Control style" }
                            Choice {
                                id: _centerRadio
                                objectName: "sensitivityShapeCenter"
                                firstColumn: true
                                text: "Center (sticks)"
                                checked: _model.shape === "center"
                                onClicked: _root._set("shape", "center")
                            }
                            Choice {
                                objectName: "sensitivityShapeOneEnd"
                                text: "One end (throttles)"
                                checked: _model.shape === "one-end"
                                onClicked: _root._set("shape", "one-end")
                            }
                        }
                        Flow {
                            objectName: "sensitivityGentleAt"
                            width: parent.width
                            visible: _model.shape === "one-end"
                            RowLabel { id: _gentleLabel; text: "Gentle at" }
                            Choice {
                                id: _gentleStartRadio
                                objectName: "sensitivityGentleStart"
                                firstColumn: true
                                text: "Start"
                                checked: _model.gentleEnd === "start"
                                onClicked: _root._set("gentleEnd", "start")
                            }
                            Choice {
                                objectName: "sensitivityGentleEnd"
                                text: "End"
                                checked: _model.gentleEnd === "end"
                                onClicked: _root._set("gentleEnd", "end")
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
                            height: _root._precisionRowHeight
                            checked: _model.precisionOn
                            onToggled: _root._set("precisionOn", checked)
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
                            text: "Precision mode"
                            HoverHandler { id: _precisionLabelHover }
                            ToolTip.visible: _precisionLabelHover.hovered
                            ToolTip.text: tip
                        }

                        // S155: shown while Precision mode is on.
                        Flow {
                            id: _precisionSection
                            objectName: "sensitivityPrecisionSection"
                            visible: _model.precisionOn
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
                                text: "Precision button"
                            }
                            Rectangle {
                                id: _buttonBox
                                width: Math.min(Style.dp(240), _precisionRow.width)
                                height: _root._precisionRowHeight
                                color: "transparent"
                                border.color: Style.lineStrong
                                border.width: Style.dp(1)
                                Label {
                                    objectName: "sensitivityButtonText"
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.margins: Style.dp(8)
                                    elide: Text.ElideRight
                                    text: _model.buttonText.length ? _model.buttonText : "None"
                                    color: _model.buttonText.length ? Style.fg : Style.fgMuted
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
                                onClicked: _root._set("works", "held")
                            }
                            Choice {
                                id: _toggleRadio
                                objectName: "sensitivityWorksSwitched"
                                height: _root._precisionRowHeight
                                tip: _holdRadio.tip
                                text: "Toggle"
                                checked: _model.works === "switched"
                                onClicked: _root._set("works", "switched")
                            }
                        }
                    }

                    Rectangle {
                        objectName: "sensitivityRule"
                        Layout.fillWidth: true
                        implicitHeight: 1
                        color: Style.line
                    }

                    // Normal/Precision (with Precision mode on) and Curve.
                    Column {
                        Layout.fillWidth: true
                        spacing: Style.dp(4)

                        Flow {
                            objectName: "sensitivityCurveChoice"
                            width: parent.width
                            visible: _model.precisionOn
                            readonly property string tip:
                                "Which curve the settings below change. Or click a curve on the chart."
                            RowLabel { id: _choiceLabel; text: "Normal/Precision" }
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
                            readonly property string kind: _root._which === "precision"
                                ? _model.precisionKind : _model.normalKind
                            RowLabel { id: _curveLabel; text: "Curve" }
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

                // The one chart area (round 3, A7 / A8): the Stick and Output
                // bars, the chart square, the curve's own controls around it
                // and the readouts on the right. The square's place and size
                // are the same in Basic and Advanced and for both curves.
                Item {
                    id: _chart
                    objectName: "sensitivityChartArea"
                    Layout.fillWidth: true
                    implicitHeight: Math.max(
                        _graph.y + _graph.implicitHeight,
                        _currentPart.partBottom,
                        _readouts.y + _readouts.implicitHeight)

                    readonly property real gap: Style.dp(8)
                    // Room the Response Curve editor's X / Y column takes right
                    // of its grid; the readouts start past it in both modes.
                    readonly property real xyWidth: _root._narrow ? 0 : Style.dp(190)
                    readonly property real readoutsGap: Style.dp(24)
                    // The readouts' own width: the Stick at table, the key
                    // and the Output now line, whichever is widest.
                    readonly property real readoutsWidth: Math.max(Style.dp(200),
                        _stickTable.implicitWidth, _key.naturalWidth, _nowLine.naturalWidth)
                    // Room under the square for Fine-tune or the editor's
                    // Deadzone rows (the same in both, so the size is too).
                    readonly property real belowRoom: Style.dp(112)
                    readonly property real _byWidth: _root._wide
                        ? width - _graph.chartX - xyWidth - readoutsGap - readoutsWidth
                        : width - _graph.chartX - xyWidth - Style.dp(4)
                    // The window's free height: what the scroll area shows
                    // less everything above and below the chart.
                    readonly property real _byHeight: _scroll.availableHeight
                        - _top.implicitHeight - _bottomBlock.implicitHeight
                        - 2 * _content.spacing - slotY - belowRoom
                    readonly property real size: Math.round(Math.max(Style.dp(100), Math.min(
                        _byWidth, Style.dp(560), Math.max(Style.dp(300), _byHeight))))
                    // The square's top-left in the area, and the right edge of
                    // the curve's own controls.
                    readonly property real slotX: _graph.x + _graph.chartX
                    readonly property real slotY: Math.max(Style.dp(40),
                        _normalPart.startRowHeight, _precisionPart.startRowHeight) + gap
                    readonly property real rightOfChart: slotX + size + xyWidth

                    readonly property string which: _root._which
                    readonly property var _currentPart: which === "precision" ? _precisionPart : _normalPart
                    readonly property string _kind: which === "precision" ? _model.precisionKind : _model.normalKind

                    SensitivityWindowGraph {
                        id: _graph
                        objectName: "sensitivityGraphPart"
                        x: 0
                        y: _chart.slotY
                        size: _chart.size
                        stacked: _root._narrow
                        stackedBarsY: _chart._currentPart.partBottom - _chart.slotY + Style.dp(16)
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

                    // Right of the chart (below it in a narrow window):
                    // Output now / Precision, Stick at, then the key.
                    ColumnLayout {
                        id: _readouts
                        objectName: "sensitivityReadouts"
                        x: _root._wide ? _chart.rightOfChart + _chart.readoutsGap : 0
                        y: _root._wide ? _chart.slotY
                            : Math.max(_chart._currentPart.partBottom, _graph.y + _graph.implicitHeight) + Style.dp(16)
                        width: _root._wide ? Math.max(Style.dp(160), _chart.width - x) : _chart.width
                        spacing: Style.dp(8)

                        // S160 (round 4, item 13): grey headings, bold values;
                        // no colons or dot. How the button works is a tooltip.
                        Flow {
                            id: _nowLine
                            objectName: "sensitivityNowLine"
                            Layout.fillWidth: true
                            spacing: Style.dp(8)

                            readonly property real naturalWidth: _nowHeading.implicitWidth
                                + _nowValue.implicitWidth + _precisionHeading.implicitWidth
                                + _precisionValue.implicitWidth + 3 * spacing + Style.dp(16)

                            Row {
                                objectName: "sensitivityOutputNow"
                                property string tip: _root._previewTip
                                visible: !isNaN(_model.outputNow)
                                spacing: Style.dp(8)
                                HoverHandler { id: _nowHover }
                                ToolTip.visible: _nowHover.hovered && tip.length > 0
                                ToolTip.text: tip
                                Label { id: _nowHeading; text: "Output now"; color: Style.fgMuted }
                                Label {
                                    id: _nowValue
                                    objectName: "sensitivityOutputNowValue"
                                    font.bold: true
                                    text: isNaN(_model.outputNow) ? "" : Math.round(_model.outputNow * 100) + " %"
                                }
                                Label {
                                    objectName: "sensitivityOutputNowAfter"
                                    visible: _model.leftOut.length > 0
                                    color: Style.fgMuted
                                    text: "(before " + _model.leftOut.join(", ") + ")"
                                }
                            }
                            Row {
                                objectName: "sensitivityPrecisionNow"
                                property string tip: _model.precisionTip
                                visible: _model.precisionLive.length > 0
                                leftPadding: Style.dp(16)
                                spacing: Style.dp(8)
                                HoverHandler { id: _precisionNowHover }
                                ToolTip.visible: _precisionNowHover.hovered && tip.length > 0
                                ToolTip.text: tip
                                Label { id: _precisionHeading; text: "Precision"; color: Style.fgMuted }
                                Label {
                                    id: _precisionValue
                                    objectName: "sensitivityPrecisionLive"
                                    font.bold: true
                                    color: _model.precisionLive === "on" ? _root._precisionColor : Style.fg
                                    text: _model.precisionLive
                                }
                            }
                        }

                        // S155: output at 25/50/75/100 % of the stick, per curve.
                        GridLayout {
                            id: _stickTable
                            objectName: "sensitivityStickTable"
                            Layout.topMargin: Style.dp(8)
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
                                    color: modelData.tint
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
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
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
                            Layout.fillWidth: true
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
                            Row {
                                id: _keyPrecision
                                visible: _model.precisionOn
                                spacing: Style.dp(6)
                                Rectangle {
                                    width: Style.dp(18); height: Style.dp(2)
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: _graph.precisionColor
                                }
                                Label { text: "Precision"; color: Style.fgSoft }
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

                // Apply to other axes on this device (S155, S156).
                ColumnLayout {
                    id: _bottomBlock
                    Layout.fillWidth: true
                    spacing: Style.dp(4)

                    // The row's height, shown or not (for the default size).
                    readonly property real fitHeight: Math.max(_applyLabel.implicitHeight, Style.dp(32))

                    Flow {
                        objectName: "sensitivityAlsoUseFor"
                        Layout.fillWidth: true
                        visible: _model.alsoAxes.length > 0
                        spacing: Style.dp(16)
                        Label {
                            id: _applyLabel
                            width: Math.min(implicitWidth, parent.width)
                            height: Math.max(implicitHeight, Style.dp(32))
                            verticalAlignment: Text.AlignVCenter
                            wrapMode: Text.WordWrap
                            text: "Apply to other axes on this device"
                        }
                        Repeater {
                            model: _model.alsoAxes
                            CheckBox {
                                required property var modelData
                                objectName: "sensitivityAlso_" + modelData.key
                                text: modelData.name
                                checked: !!modelData.ticked
                                onToggled: _root._model.setAlsoAxis(modelData.key, checked)
                            }
                        }
                    }
                }
            }
        }

        // The buttons wrap at narrow sizes; why Save is off (S156, S158)
        // sits right beside it, in amber.
        Flow {
            id: _buttons
            Layout.fillWidth: true
            spacing: Style.dp(8)
            layoutDirection: Qt.RightToLeft

            readonly property real fitHeight: _saveButton.implicitHeight

            Button {
                id: _saveButton
                objectName: "sensitivitySave"
                text: "Save"
                highlighted: true
                enabled: _model.canSave && !_model.running
                onClicked: _root._save()
            }
            Label {
                objectName: "sensitivitySaveProblem"
                width: Math.min(implicitWidth, parent.width)
                height: Math.max(implicitHeight, Style.dp(36))
                visible: !_model.running && _model.saveProblem.length > 0
                verticalAlignment: Text.AlignVCenter
                wrapMode: Text.WordWrap
                color: Style.warn
                text: _model.saveProblem
            }
            Button {
                objectName: "sensitivityCancel"
                text: "Cancel"
                onClicked: _root.close()
            }
            Item { width: Style.dp(40); height: 1; visible: _removeButton.visible }
            DangerButton {
                id: _removeButton
                objectName: "sensitivityRemove"
                visible: _model.hasSensitivity
                enabled: !_model.running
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
