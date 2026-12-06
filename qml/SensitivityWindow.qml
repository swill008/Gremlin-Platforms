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
// optional Precision curve chosen by a stick button or key. Opened from an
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
        defaultWidth: Style.fitWidth(Style.dp(980), Screen)
        defaultHeight: Style.fitHeight(Style.dp(780), Screen)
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

    // +---------------------------------------------------------------------
    // | Pieces

    // Curvature and Output range of one curve, with its Quick picks.
    component CurveRows: GridLayout {
        id: _curve

        // "normal" or "precision"
        property string which: "normal"
        property int curvature: 0
        property int outputRange: 100
        property color tint: Style.accent

        Layout.fillWidth: true
        columns: _root._narrow ? 1 : 3
        columnSpacing: Style.dp(8)
        rowSpacing: Style.dp(4)

        Label { text: "Curvature" }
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
            Layout.columnSpan: _root._narrow ? 1 : 3
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            text: "0 is unchanged. Above 0: gentler near the center (or the gentle end); below 0: quicker."
        }

        Label { text: "Output range" }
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
            Layout.columnSpan: _root._narrow ? 1 : 3
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Style.fgMuted
            text: "Full deflection gives this much output."
        }

        // Quick picks: fill in this curve's two values (S155).
        Label { text: "Quick picks" }
        Flow {
            Layout.columnSpan: _root._narrow ? 1 : 2
            Layout.fillWidth: true
            spacing: Style.dp(6)
            Repeater {
                model: ["Linear", "Gentle", "Very gentle", "Half speed"]
                Button {
                    required property string modelData
                    objectName: "sensitivity_" + _curve.which + "Pick_" + modelData.replace(" ", "_")
                    text: modelData
                    onClicked: _root._model.quickPick(_curve.which, modelData)
                }
            }
        }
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

            GridLayout {
                id: _content
                width: _scroll.availableWidth
                columns: _root._wide ? 2 : 1
                columnSpacing: Style.dp(24)
                rowSpacing: Style.dp(12)

                // Left (or top): the settings.
                ColumnLayout {
                    id: _settings
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredWidth: Style.dp(420)
                    spacing: Style.dp(10)

                    GridLayout {
                        Layout.fillWidth: true
                        columns: _root._narrow ? 1 : 2
                        columnSpacing: Style.dp(12)

                        Label { text: "Shape around" }
                        Flow {
                            Layout.fillWidth: true
                            spacing: Style.dp(8)
                            RadioButton {
                                objectName: "sensitivityShapeCenter"
                                autoExclusive: false
                                checkable: false
                                text: "Center"
                                checked: _model.shape === "center"
                                onClicked: _root._set("shape", "center")
                            }
                            RadioButton {
                                objectName: "sensitivityShapeOneEnd"
                                autoExclusive: false
                                checkable: false
                                text: "One end"
                                checked: _model.shape === "one-end"
                                onClicked: _root._set("shape", "one-end")
                            }
                        }

                        Label {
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
                                checkable: false
                                text: "Start"
                                checked: _model.gentleEnd === "start"
                                onClicked: _root._set("gentleEnd", "start")
                            }
                            RadioButton {
                                objectName: "sensitivityGentleEnd"
                                autoExclusive: false
                                checkable: false
                                text: "End"
                                checked: _model.gentleEnd === "end"
                                onClicked: _root._set("gentleEnd", "end")
                            }
                        }
                    }

                    CurveHeading { text: "Normal"; tint: Style.accent }
                    CurveRows {
                        objectName: "sensitivityNormal"
                        which: "normal"
                        curvature: _model.normalCurvature
                        outputRange: _model.normalOutput
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
                        Switch {
                            id: _precisionSwitch
                            objectName: "sensitivityPrecisionSwitch"
                            checked: _model.precisionOn
                            onToggled: _root._set("precisionOn", checked)
                        }
                        Label {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            font.bold: true
                            text: "Precision mode"
                        }
                    }

                    // Precision (S155): shown while Precision mode is on.
                    ColumnLayout {
                        objectName: "sensitivityPrecisionSection"
                        Layout.fillWidth: true
                        visible: _model.precisionOn
                        spacing: Style.dp(10)

                        CurveHeading { text: "Precision"; tint: Style.series[3] }
                        CurveRows {
                            objectName: "sensitivityPrecision"
                            which: "precision"
                            curvature: _model.precisionCurvature
                            outputRange: _model.precisionOutput
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: _root._narrow ? 1 : 2
                            columnSpacing: Style.dp(12)

                            Label { text: "Precision button" }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: Style.dp(8)
                                Label {
                                    objectName: "sensitivityButtonText"
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
                                    text: _model.buttonText.length ? _model.buttonText : "None"
                                    color: _model.buttonText.length ? Style.fg : Style.fgMuted
                                }
                                Button {
                                    objectName: "sensitivityPressButton"
                                    text: "Press…"
                                    onClicked: _pressPopup.open()
                                }
                            }

                            Label { text: "Works:" }
                            Flow {
                                Layout.fillWidth: true
                                spacing: Style.dp(8)
                                RadioButton {
                                    objectName: "sensitivityWorksHeld"
                                    autoExclusive: false
                                    checkable: false
                                    text: "While held"
                                    checked: _model.works === "held"
                                    onClicked: _root._set("works", "held")
                                }
                                RadioButton {
                                    objectName: "sensitivityWorksSwitched"
                                    autoExclusive: false
                                    checkable: false
                                    text: "Press on, press off"
                                    checked: _model.works === "switched"
                                    onClicked: _root._set("works", "switched")
                                }
                            }
                        }
                    }

                    // Also use for (S155, S156): the device's other axes.
                    ColumnLayout {
                        objectName: "sensitivityAlsoUseFor"
                        Layout.fillWidth: true
                        visible: _model.alsoAxes.length > 0
                        spacing: Style.dp(2)
                        Label { text: "Also use for" }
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

                    // S155: what Save writes.
                    ColumnLayout {
                        objectName: "sensitivityWrites"
                        Layout.fillWidth: true
                        spacing: Style.dp(2)
                        Label {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: "Saving writes these actions"
                        }
                        Repeater {
                            model: _model.writesLines
                            Label {
                                required property string modelData
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(12)
                                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                                font.family: Style.monoFont
                                color: Style.bindingText
                                text: modelData
                            }
                        }
                    }
                }

                // Right (or below): the graph, half-way readout, live precision.
                ColumnLayout {
                    Layout.fillWidth: !_root._wide
                    Layout.alignment: Qt.AlignTop | Qt.AlignHCenter
                    spacing: Style.dp(8)

                    SensitivityWindowGraph {
                        objectName: "sensitivityGraphPart"
                        Layout.alignment: Qt.AlignHCenter
                        size: Math.max(Style.dp(140), Math.min(Style.dp(320),
                            _root._wide ? _scroll.availableWidth * 0.4 : _scroll.availableWidth - Style.dp(8)))
                        normalValues: _model.graphNormal
                        precisionValues: _model.graphPrecision
                        showPrecision: _model.precisionOn
                        liveValue: _model.liveValue
                        dotOnPrecision: _model.precisionLive === "on"
                    }

                    Label {
                        objectName: "sensitivityHalfway"
                        Layout.fillWidth: true
                        Layout.maximumWidth: Style.dp(320)
                        Layout.alignment: Qt.AlignHCenter
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        color: Style.fgSoft
                        text: _model.halfwayText
                    }

                    // S160: live while the profile runs.
                    Label {
                        objectName: "sensitivityPrecisionLive"
                        Layout.alignment: Qt.AlignHCenter
                        visible: _model.running && _model.precisionLive.length > 0
                        font.bold: true
                        color: _model.precisionLive === "on" ? Style.okText : Style.fgSoft
                        text: "Precision: " + _model.precisionLive
                    }
                }
            }
        }

        // Why Save is off (S156, S158).
        Label {
            objectName: "sensitivitySaveProblem"
            Layout.fillWidth: true
            visible: !_model.running && _model.saveProblem.length > 0
            wrapMode: Text.WordWrap
            color: Style.dangerText
            text: _model.saveProblem
        }

        // The buttons wrap at narrow sizes.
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
