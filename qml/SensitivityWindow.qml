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
// optional Precision curve chosen by a stick button or key, on the tabs
// Normal | Precision mode; each curve Basic or Advanced (Response Curve).
// The graph previews the stick live, Run on or off (S160). Opened from an
// axis row's Sensitivity… on Device Bindings (S126); one window, re-used,
// as History. Save and Remove write through the page's model, one Undo step
// per axis (S127). No Escape-closes: Press… listens for a held Esc, and
// some sticks send Esc.
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _root
    objectName: "sensitivityWindow"

    ToolWindowMemory {
        host: _root
        name: "sensitivity"
        defaultWidth: Style.fitWidth(Style.dp(1100), Screen)
        defaultHeight: Style.fitHeight(Style.dp(860), Screen)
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

    // A Press… still listening stops with the window.
    onClosing: if (_model.capturing) _model.cancelCapture()

    readonly property bool _wide: width >= Style.dp(760)
    // Labels go above their controls in a narrow window (or at a large UI scale).
    readonly property bool _narrow: width < Style.dp(520)

    // Reads the axis (S157); asked again, it reads it again.
    function load() {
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

    function _askRemove() {
        Confirm.ask(_root, {
            title: "Remove sensitivity from " + (inputTitle.length ? inputTitle : "this axis") + "?",
            text: "Its Condition and Axis Sensitivity actions go; the axis's other actions stay.",
            undoable: true,
            action: "Remove sensitivity",
            onAccept: function() {
                Helpers.closeActionPanes(function() {
                    if (_model.remove())
                        _root.close()
                })
            }
        })
    }

    // Basic → Advanced at once; Advanced → Basic asks first (round 2, answer 5a).
    function _setKind(which, kind) {
        if (kind === _model[which + "Kind"])
            return
        if (kind === "advanced") {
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
                tint: row.curve === "precision" ? Style.series[3] : Style.accent,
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

    // +---------------------------------------------------------------------
    // | Pieces

    // A field's name: beside it, or above it and wrapped in a narrow window.
    component FieldLabel: Label {
        Layout.fillWidth: _root._narrow
        wrapMode: Text.WordWrap
    }

    // A heading with the curve's colour on its left, as in the graph key.
    component CurveHeading: RowLayout {
        property alias text: _heading.text
        property color tint: Style.accent
        Layout.fillWidth: true
        spacing: Style.dp(8)
        Rectangle {
            Layout.preferredWidth: Style.dp(4)
            Layout.fillHeight: true
            color: parent.tint
        }
        SectionHeading {
            id: _heading
            Layout.fillWidth: true
        }
    }

    // A tab of the bar (as Screen Saver Mode's tabs, S28); the bar gives
    // its two tabs half its width each.
    component HalfTab: TabButton {
        id: _tab
        contentItem: Text {
            text: _tab.text
            font.pixelSize: _tab.checked ? Style.dp(17) : Style.dp(14)
            font.bold: _tab.checked
            color: _tab.checked ? Style.fgStrong : Style.fg
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        background: Rectangle {
            implicitHeight: Style.dp(42)
            color: _tab.checked ? Style.bgSelected
                 : _tab.hovered ? Style.bgHover : Style.backgroundShade
            border.width: _tab.visualFocus ? 2 : 1
            border.color: _tab.visualFocus ? Style.accent : Style.line
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: Style.dp(3)
                visible: _tab.checked
                color: Style.accent
            }
        }
    }

    // One curve's settings (S155): Curve Basic / Advanced; Basic has Start
    // from and Fine-tune, Advanced the Response Curve editor itself.
    component CurveEditor: ColumnLayout {
        id: _curve

        // "normal" or "precision"
        property string which: "normal"
        property string kind: "basic"
        property int curvature: 0
        property int outputRange: 100
        property string pick: ""
        property var editor: null
        property color tint: Style.accent

        Layout.fillWidth: true
        spacing: Style.dp(10)

        GridLayout {
            Layout.fillWidth: true
            columns: _root._narrow ? 1 : 2
            columnSpacing: Style.dp(12)
            rowSpacing: Style.dp(2)

            FieldLabel { text: "Curve" }
            Flow {
                Layout.fillWidth: true
                spacing: Style.dp(8)
                RadioButton {
                    objectName: "sensitivity_" + _curve.which + "KindBasic"
                    autoExclusive: false
                    // Elided, not past the window, at narrow sizes.
                    width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                    checkable: false
                    text: "Basic"
                    checked: _curve.kind !== "advanced"
                    onClicked: _root._setKind(_curve.which, "basic")
                }
                RadioButton {
                    objectName: "sensitivity_" + _curve.which + "KindAdvanced"
                    autoExclusive: false
                    // Elided, not past the window, at narrow sizes.
                    width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                    checkable: false
                    text: "Advanced (Response Curve)"
                    checked: _curve.kind === "advanced"
                    onClicked: _root._setKind(_curve.which, "advanced")
                }
            }
            Item { visible: !_root._narrow; implicitWidth: 1 }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: Style.fgMuted
                text: "Your own points, curve type and deadzone."
            }
        }

        // Basic: Start from, then Fine-tune.
        ColumnLayout {
            objectName: "sensitivity_" + _curve.which + "Basic"
            Layout.fillWidth: true
            visible: _curve.kind !== "advanced"
            spacing: Style.dp(10)

            GridLayout {
                Layout.fillWidth: true
                columns: _root._narrow ? 1 : 2
                columnSpacing: Style.dp(12)

                FieldLabel { text: "Start from" }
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

            CurveHeading { text: "Fine-tune"; tint: _curve.tint }

            GridLayout {
                Layout.fillWidth: true
                columns: _root._narrow ? 1 : 3
                columnSpacing: Style.dp(8)
                rowSpacing: Style.dp(4)

                FieldLabel { text: "Curvature" }
                Slider {
                    objectName: "sensitivity_" + _curve.which + "CurvatureSlider"
                    Layout.fillWidth: true
                    Layout.minimumWidth: Style.dp(60)
                    Layout.preferredWidth: Style.dp(160)
                    from: -50
                    to: 90
                    stepSize: 1
                    snapMode: Slider.SnapAlways
                    value: _curve.curvature
                    onMoved: _root._set(_curve.which + "Curvature", Math.round(value))
                }
                SpinBox {
                    objectName: "sensitivity_" + _curve.which + "CurvatureBox"
                    editable: true
                    from: -50
                    to: 90
                    value: _curve.curvature
                    validator: RegularExpressionValidator { regularExpression: /-?\d{0,4}/ }
                    onValueModified: _root._set(_curve.which + "Curvature", value)
                }
                Label {
                    objectName: "sensitivity_" + _curve.which + "CurvatureHelp"
                    Layout.columnSpan: _root._narrow ? 1 : 3
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    color: Style.fgMuted
                    text: _model.shape === "one-end"
                        ? "0 is unchanged. Higher: gentler near the gentle end, quicker at the other end."
                        : "0 is unchanged. Higher: gentler near the center, quicker at the edges."
                }

                FieldLabel { text: "Output range" }
                Slider {
                    objectName: "sensitivity_" + _curve.which + "OutputSlider"
                    Layout.fillWidth: true
                    Layout.minimumWidth: Style.dp(60)
                    Layout.preferredWidth: Style.dp(160)
                    from: 10
                    to: 100
                    stepSize: 1
                    snapMode: Slider.SnapAlways
                    value: _curve.outputRange
                    onMoved: _root._set(_curve.which + "Output", Math.round(value))
                }
                RowLayout {
                    SpinBox {
                        objectName: "sensitivity_" + _curve.which + "OutputBox"
                        editable: true
                        from: 10
                        to: 100
                        value: _curve.outputRange
                        validator: RegularExpressionValidator { regularExpression: /-?\d{0,4}/ }
                        onValueModified: _root._set(_curve.which + "Output", value)
                    }
                    Label { text: "%" }
                }
                Label {
                    objectName: "sensitivity_" + _curve.which + "OutputHelp"
                    Layout.columnSpan: _root._narrow ? 1 : 3
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    color: Style.fgMuted
                    text: _model.shape === "one-end"
                        ? "Full throttle gives this much output."
                        : "Full stick gives this much output."
                }
            }
        }

        // Advanced: the Response Curve action's own editor on the window's
        // private copy (one owner for curves: action_plugins/response_curve).
        ColumnLayout {
            objectName: "sensitivity_" + _curve.which + "Advanced"
            Layout.fillWidth: true
            visible: _curve.kind === "advanced"
            spacing: Style.dp(10)

            CurveHeading { text: "Response Curve"; tint: _curve.tint }

            Loader {
                id: _editorLoader
                objectName: "sensitivity_" + _curve.which + "CurveEditor"
                Layout.fillWidth: true
                Layout.preferredHeight: item ? item.implicitHeight : 0

                property var editor: _curve.kind === "advanced" ? _curve.editor : null
                onEditorChanged: _load()
                Component.onCompleted: _load()

                // Created with its action set, as ActionNode does: the
                // editor reads action.deadzone as it is made.
                function _load() {
                    if (!editor || !editor.qmlPath) {
                        setSource("")
                        return
                    }
                    setSource(Qt.resolvedUrl(editor.qmlPath), { action: editor })
                }
            }
        }
    }

    // +---------------------------------------------------------------------
    // | Layout

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(12)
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
                spacing: Style.dp(12)

                // Top: Shape around (and Gentle at for One end).
                GridLayout {
                    Layout.fillWidth: true
                    columns: _root._narrow ? 1 : 2
                    columnSpacing: Style.dp(12)

                    FieldLabel { text: "Shape around" }
                    Flow {
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
                        RadioButton {
                            objectName: "sensitivityShapeCenter"
                            autoExclusive: false
                            // Elided, not past the window, at narrow sizes.
                            width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                            checkable: false
                            text: "Center (sticks)"
                            checked: _model.shape === "center"
                            onClicked: _root._set("shape", "center")
                        }
                        RadioButton {
                            objectName: "sensitivityShapeOneEnd"
                            autoExclusive: false
                            // Elided, not past the window, at narrow sizes.
                            width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                            checkable: false
                            text: "One end (throttles)"
                            checked: _model.shape === "one-end"
                            onClicked: _root._set("shape", "one-end")
                        }
                    }

                    FieldLabel {
                        visible: _model.shape === "one-end"
                        text: "Gentle at"
                    }
                    Flow {
                        objectName: "sensitivityGentleAt"
                        visible: _model.shape === "one-end"
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
                        RadioButton {
                            objectName: "sensitivityGentleStart"
                            autoExclusive: false
                            // Elided, not past the window, at narrow sizes.
                            width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                            checkable: false
                            text: "Start"
                            checked: _model.gentleEnd === "start"
                            onClicked: _root._set("gentleEnd", "start")
                        }
                        RadioButton {
                            objectName: "sensitivityGentleEnd"
                            autoExclusive: false
                            // Elided, not past the window, at narrow sizes.
                            width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                            checkable: false
                            text: "End"
                            checked: _model.gentleEnd === "end"
                            onClicked: _root._set("gentleEnd", "end")
                        }
                    }
                }

                GridLayout {
                    Layout.fillWidth: true
                    columns: _root._wide ? 2 : 1
                    columnSpacing: Style.dp(24)
                    rowSpacing: Style.dp(12)

                    // Left (or top): the graph and what the stick does now.
                    ColumnLayout {
                        id: _left
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: !_root._wide
                        spacing: Style.dp(8)

                        SensitivityWindowGraph {
                            id: _graph
                            objectName: "sensitivityGraphPart"
                            stacked: _root._narrow
                            size: Math.max(Style.dp(100), Math.min(Style.dp(340),
                                (_root._wide ? _scroll.availableWidth * 0.36
                                             : _scroll.availableWidth - Style.dp(4))
                                - barsWidth))
                            normalValues: _model.graphNormal
                            precisionValues: _model.graphPrecision
                            showPrecision: _model.precisionOn
                            liveValue: _model.liveValue
                            outputValue: _model.outputNow
                            shape: _model.shape
                            dotOnPrecision: _model.precisionLive === "on"
                        }

                        // S160: Output now · Precision on/off.
                        Flow {
                            Layout.fillWidth: true
                            Layout.maximumWidth: Math.max(_graph.size + _graph.barsWidth, Style.dp(200))
                            spacing: Style.dp(8)
                            Label {
                                objectName: "sensitivityOutputNow"
                                width: Math.min(implicitWidth, parent.width)
                                visible: !isNaN(_model.outputNow)
                                wrapMode: Text.WordWrap
                                text: "Output now: " + Math.round(_model.outputNow * 100) + " %"
                                    + (_model.leftOut.length
                                        ? " (before " + _model.leftOut.join(", ") + ")" : "")
                            }
                            Label {
                                visible: !isNaN(_model.outputNow) && _model.precisionLive.length > 0
                                color: Style.fgMuted
                                text: "·"
                            }
                            Label {
                                objectName: "sensitivityPrecisionLive"
                                width: Math.min(implicitWidth, parent.width)
                                visible: _model.precisionLive.length > 0
                                wrapMode: Text.WordWrap
                                color: _model.precisionLive === "on" ? Style.okText : Style.fg
                                text: "Precision: " + _model.precisionLive
                                    + (_model.precisionLive === "on" && _model.buttonText.length
                                        ? " (" + _model.buttonText
                                          + (_model.works === "switched" ? " switched on)" : " held)")
                                        : "")
                            }
                        }

                        Label {
                            objectName: "sensitivityPreviewOnly"
                            Layout.fillWidth: true
                            Layout.maximumWidth: Math.max(_graph.size + _graph.barsWidth, Style.dp(200))
                            visible: _model.previewing || !_model.running
                            wrapMode: Text.WordWrap
                            color: Style.fgMuted
                            text: "Preview only: nothing is sent to vJoy until Run."
                        }

                        // S155: output at 25/50/75/100 % of the stick, per curve.
                        GridLayout {
                            objectName: "sensitivityStickTable"
                            Layout.topMargin: Style.dp(4)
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
                                    color: modelData.curve === "precision" ? Style.series[3] : Style.accent
                                    text: modelData.name + ": " + modelData.values.map(
                                        function(v) { return v + " %" }).join(" · ")
                                }
                            }
                        }
                    }

                    // Right (or below): Normal | Precision mode.
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        spacing: Style.dp(10)

                        TabBar {
                            id: _tabs
                            objectName: "sensitivityTabs"
                            Layout.fillWidth: true
                            spacing: 0
                            HalfTab { objectName: "sensitivityTabNormal"; text: "Normal" }
                            HalfTab { objectName: "sensitivityTabPrecision"; text: "Precision mode" }
                        }

                        StackLayout {
                            Layout.fillWidth: true
                            currentIndex: _tabs.currentIndex

                            // Normal.
                            ColumnLayout {
                                objectName: "sensitivityNormalTab"
                                Layout.fillWidth: true
                                spacing: Style.dp(10)

                                Label {
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
                                    color: Style.fgMuted
                                    text: "Used when the precision button is not on."
                                }
                                CurveEditor {
                                    objectName: "sensitivityNormal"
                                    which: "normal"
                                    kind: _model.normalKind
                                    curvature: _model.normalCurvature
                                    outputRange: _model.normalOutput
                                    pick: _model.normalPick
                                    editor: _model.normalCurveEditor
                                    tint: Style.accent
                                }
                                Item { Layout.fillHeight: true }
                            }

                            // Precision mode.
                            ColumnLayout {
                                objectName: "sensitivityPrecisionTab"
                                Layout.fillWidth: true
                                spacing: Style.dp(10)

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: Style.dp(12)
                                    Switch {
                                        id: _precisionSwitch
                                        objectName: "sensitivityPrecisionSwitch"
                                        Layout.alignment: Qt.AlignTop
                                        checked: _model.precisionOn
                                        onToggled: _root._set("precisionOn", checked)
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: Style.dp(2)
                                        Label {
                                            Layout.fillWidth: true
                                            wrapMode: Text.WordWrap
                                            font.bold: true
                                            text: "Use a Precision curve"
                                        }
                                        Label {
                                            Layout.fillWidth: true
                                            wrapMode: Text.WordWrap
                                            color: Style.fgMuted
                                            text: "Optional. A second curve, used while the button below is on."
                                        }
                                    }
                                }

                                // S155: shown while Precision mode is on.
                                ColumnLayout {
                                    objectName: "sensitivityPrecisionSection"
                                    Layout.fillWidth: true
                                    visible: _model.precisionOn
                                    spacing: Style.dp(10)

                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: _root._narrow ? 1 : 2
                                        columnSpacing: Style.dp(12)

                                        FieldLabel { text: "Precision button" }
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: Style.dp(8)
                                            Rectangle {
                                                Layout.fillWidth: true
                                                Layout.minimumWidth: Style.dp(60)
                                                implicitHeight: _buttonText.implicitHeight + Style.dp(14)
                                                color: "transparent"
                                                border.color: Style.lineStrong
                                                border.width: Style.dp(1)
                                                Label {
                                                    id: _buttonText
                                                    objectName: "sensitivityButtonText"
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    anchors.margins: Style.dp(8)
                                                    wrapMode: Text.WordWrap
                                                    text: _model.buttonText.length ? _model.buttonText : "None"
                                                    color: _model.buttonText.length ? Style.fg : Style.fgMuted
                                                }
                                            }
                                            Button {
                                                objectName: "sensitivityPressButton"
                                                text: "Press…"
                                                // Lit while the missing button keeps Save off.
                                                highlighted: _root._needsButton
                                                onClicked: _pressPopup.open()
                                            }
                                        }

                                        FieldLabel { text: "Works" }
                                        Flow {
                                            Layout.fillWidth: true
                                            spacing: Style.dp(8)
                                            RadioButton {
                                                objectName: "sensitivityWorksHeld"
                                                autoExclusive: false
                                                // Elided, not past the window, at narrow sizes.
                                                width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                                                checkable: false
                                                text: "While held"
                                                checked: _model.works === "held"
                                                onClicked: _root._set("works", "held")
                                            }
                                            RadioButton {
                                                objectName: "sensitivityWorksSwitched"
                                                autoExclusive: false
                                                // Elided, not past the window, at narrow sizes.
                                                width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                                                checkable: false
                                                text: "Press on, press off"
                                                checked: _model.works === "switched"
                                                onClicked: _root._set("works", "switched")
                                            }
                                        }
                                    }

                                    CurveEditor {
                                        objectName: "sensitivityPrecision"
                                        which: "precision"
                                        kind: _model.precisionKind
                                        curvature: _model.precisionCurvature
                                        outputRange: _model.precisionOutput
                                        pick: _model.precisionPick
                                        editor: _model.precisionCurveEditor
                                        tint: Style.series[3]
                                    }
                                }
                                Item { Layout.fillHeight: true }
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 1
                    color: Style.line
                }

                // Also use for (S155, S156): the device's other axes.
                RowLayout {
                    objectName: "sensitivityAlsoUseFor"
                    Layout.fillWidth: true
                    visible: _model.alsoAxes.length > 0
                    spacing: Style.dp(16)
                    FieldLabel { text: "Also use for"; Layout.alignment: Qt.AlignTop }
                    Flow {
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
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

                // S157: what else is on the axis, kept.
                Label {
                    objectName: "sensitivityOtherActions"
                    Layout.fillWidth: true
                    visible: _model.otherActions.length > 0
                    wrapMode: Text.WordWrap
                    color: Style.fgMuted
                    text: "Also on this axis: " + _model.otherActions.join(", ")
                }

                // S155: what Save writes, one grey sentence.
                Label {
                    objectName: "sensitivityWrites"
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    color: Style.fgMuted
                    text: _model.writesSentence
                }
            }
        }

        // The buttons wrap at narrow sizes; why Save is off (S156, S158)
        // sits right beside it, in amber.
        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(8)
            layoutDirection: Qt.RightToLeft

            Button {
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
            DangerButton {
                objectName: "sensitivityRemove"
                visible: _model.hasSensitivity
                enabled: !_model.running
                text: "Remove sensitivity"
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
