// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window
import Qt.labs.qmlmodels

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Compact as Compact
import Gremlin.Profile
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds
import "../../qml/helpers.js" as Helpers


Item {
    id: _root

    property MacroModel action

    Component.onCompleted: ActionKinds.attach(_root, "macro", [
        ActionKinds.toggle("editor.macro.set.exclusive", "Exclusive", "isExclusive"),
        ActionKinds.toggle("editor.macro.set.preEmptive", "Pre-Emptive", "isPreemptive"),
        ActionKinds.toggle("editor.macro.set.record.keyboard", "Keyboard", "recordKeyboard"),
        ActionKinds.toggle("editor.macro.set.record.mouse", "Mouse", "recordMouse"),
        ActionKinds.toggle("editor.macro.set.record.axis", "Axis", "recordJoystickAxis"),
        ActionKinds.toggle("editor.macro.set.record.button", "Button", "recordJoystickButton"),
        ActionKinds.toggle("editor.macro.set.record.hat", "Hat", "recordJoystickHat"),
        ActionKinds.toggle("editor.macro.set.record.timings", "Timings", "recordTimings"),
        ActionKinds.press("editor.macro.start.recording", "Start Recording",
            function(n, a) { n.action.startRecording() },
            { enabled: function(n) { return !n.action.isRecording },
              reason: function(n) { return "Recording has started already." } }),
        ActionKinds.press("editor.macro.stop.recording", "Stop Recording",
            function(n, a) { n.action.stopRecording() },
            { enabled: function(n) { return n.action.isRecording },
              reason: function(n) { return "Recording has not started." } }),
        ActionKinds.press("editor.macro.add.step", "Add Step",
            function(n, a) { n.addStep(a.kind) },
            { args: [{ name: "kind", type: "choice", required: false,
                       about: "The kind of step; the one shown in the list when left out.",
                       choices: function(n) { return n.stepKinds() } }] }),
        ActionKinds.press("editor.macro.remove.step", "Remove",
            function(n, a) { n.action.removeStep(a.row - 1) },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The step's number, counting from 1." }] }),
        ActionKinds.press("editor.macro.move.step", "Move step",
            function(n, a) {
                n.action.dropCallback(a.after > 0 ? a.after - 1 : 0, String(a.row - 1),
                    a.after > 0 ? "append" : "prepend")
            },
            { args: [{ name: "row", type: "int", required: true,
                       about: "The step to move, counting from 1." },
                     { name: "after", type: "int", required: true,
                       about: "The step it goes after, counting from 1; 0 puts it first." }] }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "macro")

    // The Add Step list, for the action's `kind`.
    function stepKinds() {
        var out = []
        for (var i = 0; i < _macroAction.count; i++)
            out.push(_macroAction.textAt(i))
        return out
    }

    function addStep(kind) {
        var at = kind === undefined ? _macroAction.currentIndex : _macroAction.find(kind)
        if (at < 0)
            throw new Error("No step kind '" + kind + "'.")
        _root.action.addAction(_macroAction.valueAt(at))
    }

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        // Macro repeat configuration settings.
        RowLayout {
            Layout.fillWidth: true

            Label {
                Layout.preferredWidth: Style.dp(125)

                text: "<b>Repeat Mode</b>"
            }

            ComboBox {
                objectName: "macroRepeatMode"
                id: _repeatMode

                textRole: "text"
                valueRole: "value"

                Component.onCompleted: () => {
                    currentIndex = indexOfValue(_root.action.repeatMode)
                }

                onActivated: () => { _root.action.repeatMode = currentValue }

                model: [
                    {value: "single", text: "Single"},
                    {value: "count", text: "Count"},
                    {value: "toggle", text: "Toggle"},
                    {value: "hold", text: "Hold"},
                ]
            }

            Label {
                visible: ["count", "toggle", "hold"].includes(_repeatMode.currentValue)
                text: "Delay (sec)"
            }

            FloatSpinBox {
                objectName: "macroRepeatDelay"
                visible: ["count", "toggle", "hold"].includes(_repeatMode.currentValue)

                value: _root.action.repeatDelay
                minValue: 0.0
                maxValue: 3600.0

                onValueModified: (newValue) => {
                    _root.action.repeatDelay = newValue
                }
            }

            Label {
                visible: _repeatMode.currentValue === "count"
                text: "Times"
            }

            JGSpinBox {
                objectName: "macroRepeatCount"
                visible: _repeatMode.currentValue === "count"

                value: _root.action.repeatCount
                from: 1
                to: 100

                onValueModified: () => { _root.action.repeatCount = value }
            }

            LayoutHorizontalSpacer {}

        }

        RowLayout {
            Layout.fillWidth: true

            Switch {
                text: "Exclusive"
                actionId: "editor.macro.set.exclusive"

                checked: _root.action.isExclusive
                onClicked: () => ActionKinds.run(_root, actionId, {value: checked})
            }

            Switch {
                text: "Pre-Emptive"

                actionId: "editor.macro.set.preEmptive"
                visible: _root.action.isExclusive
                checked: _root.action.isPreemptive
                onClicked: () => ActionKinds.run(_root, actionId, {value: checked})
            }
        }

        // Action recording configuration settings. One line when it fits;
        // when it does not, Hat, Timings and Start Recording go to a second
        // line (the cut-off button was gripe 62).
        GridLayout {
            id: _recordRow
            objectName: "macroRecordRow"
            Layout.fillWidth: true
            rowSpacing: Style.dp(4)
            // The row's own width at one line: the label, the six boxes, the
            // button and the gaps between them.
            readonly property real _oneLine: _recordLabel.Layout.preferredWidth
                + _recKeyboard.implicitWidth + _recMouse.implicitWidth + _recAxis.implicitWidth
                + _recButton.implicitWidth + _recHat.implicitWidth + _recTimings.implicitWidth
                + Math.max(_recStart.implicitWidth, _recStop.implicitWidth)
                + 8 * columnSpacing
            readonly property bool oneLine: width >= _oneLine
            columns: oneLine ? 9 : 5

            Label {
                id: _recordLabel
                Layout.preferredWidth: Style.dp(125)

                text: "<b>Record Inputs</b>"
            }

            CheckBox {
                id: _recKeyboard
                text: "Keyboard"
                actionId: "editor.macro.set.record.keyboard"
                checked: _root.action.recordKeyboard
                onToggled: () => ActionKinds.run(_root, actionId, {value: checked})
                enabled: !_root.action.isRecording
            }
            CheckBox {
                id: _recMouse
                text: "Mouse"
                actionId: "editor.macro.set.record.mouse"
                checked: _root.action.recordMouse
                onToggled: () => ActionKinds.run(_root, actionId, {value: checked})
                enabled: !_root.action.isRecording
            }
            CheckBox {
                id: _recAxis
                text: "Axis"
                actionId: "editor.macro.set.record.axis"
                checked: _root.action.recordJoystickAxis
                onToggled: () => ActionKinds.run(_root, actionId, {value: checked})
                enabled: !_root.action.isRecording
            }
            CheckBox {
                id: _recButton
                text: "Button"
                actionId: "editor.macro.set.record.button"
                checked: _root.action.recordJoystickButton
                onToggled: () => ActionKinds.run(_root, actionId, {value: checked})
                enabled: !_root.action.isRecording
            }
            CheckBox {
                id: _recHat
                text: "Hat"
                actionId: "editor.macro.set.record.hat"
                checked: _root.action.recordJoystickHat
                onToggled: () => ActionKinds.run(_root, actionId, {value: checked})
                enabled: !_root.action.isRecording
            }
            CheckBox {
                id: _recTimings
                text: "Timings"
                actionId: "editor.macro.set.record.timings"
                checked: _root.action.recordTimings
                onToggled: () => ActionKinds.run(_root, actionId, {value: checked})
                enabled: !_root.action.isRecording
            }

            LayoutHorizontalSpacer { visible: _recordRow.oneLine }

            Compact.RecordButton {
                id: _recStart
                objectName: "macroStartRecording"
                Layout.fillWidth: !_recordRow.oneLine
                Layout.columnSpan: _recordRow.oneLine ? 1 : 3
                Layout.alignment: Qt.AlignRight
                visible: !_root.action.isRecording
                description: "Start Recording"
                actionId: "editor.macro.start.recording"
                onClicked: () => ActionKinds.run(_root, actionId)
            }
            Compact.RecordButton {
                id: _recStop
                Layout.fillWidth: !_recordRow.oneLine
                Layout.columnSpan: _recordRow.oneLine ? 1 : 3
                Layout.alignment: Qt.AlignRight
                visible: _root.action.isRecording
                highlighted: true
                description: "Stop Recording"
                actionId: "editor.macro.stop.recording"
                onPressed: () => ActionKinds.run(_root, actionId)
            }
        }


        ActionDrop {
            targetIndex: 0
            insertionMode: "prepend"

            Layout.bottomMargin: -Style.dp(10)
        }

        ScrollView {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(_actionList.contentHeight, Style.dp(400))
            clip: true

            JGListView {
                id: _actionList

                width: parent.width
                spacing: Style.dp(2)
                scrollbarAlwaysVisible: true

                model: _root.action.actions
                delegate: _delegateChooser

                Connections {
                    target: _actionList.model

                    function onActionAdded() {
                        // Reposition the view at the bottom of the list when
                        // an action is added but not when deleted.
                        Qt.callLater(_actionList.positionViewAtEnd)
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(10)

            ComboBox {
                objectName: "macroAddKind"
                id: _macroAction

                Layout.preferredWidth: Style.dp(150)

                textRole: "text"
                valueRole: "value"

                model: [
                    {value: "joystick", text: "Joystick"},
                    {value: "key", text: "Keyboard"},
                    {value: "logical-device", text: "Logical Device"},
                    {value: "mouse-button", text: "Mouse Button"},
                    {value: "mouse-motion", text: "Mouse Motion"},
                    {value: "osc", text: "OSC"},
                    {value: "pause", text: "Pause"},
                    {value: "vjoy", text: "vJoy"}
                ]
            }

            Button {
                text: "Add Step"
                actionId: "editor.macro.add.step"

                onClicked: () => ActionKinds.run(_root, actionId, {kind: _macroAction.currentText})
            }

            LayoutHorizontalSpacer {}
        }
    }

    // Renders the correct delegate based on the action type
    DelegateChooser {
        id: _delegateChooser

        role: "actionType"

        // Joystick action.
        DelegateChoice {
            roleValue: "joystick"

            DraggableAction {
                icon_qrc: "qrc:/icons/physical_joystick"
                label: "Joystick"

                actionItem: RowLayout {
                    InputListener {
                        Layout.fillWidth: true

                        text: Helpers.safeText(
                            modelData.label, "Record Input"
                        )
                        callback: (inputs) => {
                            modelData.updateJoystick(inputs)
                        }
                        multipleInputs: false
                        eventTypes: ["axis", "button", "hat"]
                    }

                    // Show different components based on input
                    Compact.ButtonStateSelector {
                        visible: modelData.inputType === "button"

                        isPressed: modelData.isPressed
                        onStateModified: (isPressed) => {
                            modelData.isPressed = isPressed
                        }
                    }
                    Compact.FloatSpinBox {
                        objectName: "macroJoystickAxis_" + index
                        visible: modelData.inputType === "axis"

                        minValue: -1.0
                        maxValue: 1.0
                        decimals: Style.decimalsPrecise
                        value: modelData.axisValue

                        onValueModified: (newValue) => {
                            modelData.axisValue = newValue
                        }
                    }
                    Compact.ComboBox {
                        objectName: "macroJoystickHat_" + index
                        visible: modelData.inputType === "hat"

                        textRole: "text"
                        valueRole: "value"

                        model: [
                            {value: "center", text: "Center"},
                            {value: "north", text: "North"},
                            {value: "north-east", text: "North East"},
                            {value: "east", text: "East"},
                            {value: "south-east", text: "South East"},
                            {value: "south", text: "South"},
                            {value: "south-west", text: "South West"},
                            {value: "west", text: "West"},
                            {value: "north-west", text: "North West"}
                        ]

                        Component.onCompleted: () => {
                            currentIndex = Qt.binding(
                                () => indexOfValue(modelData.hatDirection)
                            )
                        }

                        onActivated: function () {
                            modelData.hatDirection = currentValue
                        }
                    }
                }
            }
        }

        // Key action.
        DelegateChoice {
            roleValue: "key"

            DraggableAction {
                icon: bsi.icons.icon_keyboard
                label: "Keyboard"

                actionItem: RowLayout {
                    InputListener {
                        Layout.fillWidth: true

                        text: Helpers.safeText(
                            modelData.key, "Record Input"
                        )
                        callback: (inputs) => { modelData.updateKey(inputs) }
                        multipleInputs: false
                        eventTypes: ["key"]
                    }

                    Compact.ButtonStateSelector {
                        isPressed: modelData.isPressed
                        onStateModified: (isPressed) => {
                            modelData.isPressed = isPressed
                        }
                    }
                }
            }
        }

        // Logical device action.
        DelegateChoice {
            roleValue: "logical-device"

            DraggableAction {
                icon: bsi.icons.icon_logical_device
                label: "Logical device"

                actionItem: RowLayout {
                    Label {
                        visible: modelData.needsControl
                        text: "Add a Logical Device control first."
                    }

                    LogicalDeviceSelector {
                        objectName: "macroLogicalInput_" + index
                        // The ordering is important, swapping it will result in the
                        // wrong item being displayed.
                        validTypes: ["axis", "button", "hat"]
                        logicalInputIdentifier: modelData.logicalInputIdentifier
                        useCompact: true

                        onLogicalInputSelected: (identifier) => {
                            modelData.logicalInputIdentifier = identifier
                        }
                    }

                    LayoutHorizontalSpacer {}

                    // Show different components based on input
                    Compact.ButtonStateSelector {
                        visible: modelData.inputType === "button"

                        isPressed: modelData.isPressed
                        onStateModified: (isPressed) => {
                            modelData.isPressed = isPressed
                        }
                    }
                    RowLayout {
                        visible: modelData.inputType === "axis"

                        Compact.FloatSpinBox {
                            objectName: "macroLogicalAxis_" + index
                            minValue: -1.0
                            maxValue: 1.0
                            decimals: Style.decimalsPrecise
                            value: modelData.axisValue

                            onValueModified: (newValue) => {
                                modelData.axisValue = newValue
                            }
                        }

                        Compact.ComboBox {
                            objectName: "macroLogicalAxisMode_" + index
                            model: ["Absolute", "Relative"]

                            Component.onCompleted: () => {
                                currentIndex = find(
                                    Helpers.capitalize(modelData.axisMode)
                                )
                            }

                            onActivated: () => {
                                modelData.axisMode = currentValue
                            }
                        }
                    }
                    Compact.ComboBox {
                        objectName: "macroLogicalHat_" + index
                        visible: modelData.inputType === "hat"

                        textRole: "text"
                        valueRole: "value"

                        model: [
                            {value: "center", text: "Center"},
                            {value: "north", text: "North"},
                            {value: "north-east", text: "North East"},
                            {value: "east", text: "East"},
                            {value: "south-east", text: "South East"},
                            {value: "south", text: "South"},
                            {value: "south-west", text: "South West"},
                            {value: "west", text: "West"},
                            {value: "north-west", text: "North West"}
                        ]

                        currentIndex: indexOfValue(modelData.hatDirection)
                        Component.onCompleted: () => {
                            currentIndex = Qt.binding(
                                () => {return indexOfValue(modelData.hatDirection)}
                            )
                        }

                        onActivated: () => {
                            modelData.hatDirection = currentValue
                        }
                    }
                }
            }
        }

        // OSC input (09 S159): picked by its address, kept by its id.
        DelegateChoice {
            roleValue: "osc"

            DraggableAction {
                icon: bsi.icons.icon_joystick
                label: "OSC"

                actionItem: RowLayout {
                    Label {
                        visible: modelData.needsInput
                        text: "Add an OSC input first."
                    }

                    Label {
                        visible: modelData.isMissing
                        text: "This OSC input is gone."
                    }

                    Compact.ComboBox {
                        objectName: "macroOscInput_" + index
                        visible: !modelData.needsInput
                        Layout.preferredWidth: Style.dp(220)

                        textRole: "text"
                        valueRole: "value"
                        model: modelData.inputChoices

                        currentIndex: indexOfValue(modelData.inputUid)
                        Component.onCompleted: () => {
                            currentIndex = Qt.binding(
                                () => {return indexOfValue(modelData.inputUid)}
                            )
                        }

                        onActivated: () => {
                            modelData.inputUid = currentValue
                        }
                    }

                    LayoutHorizontalSpacer {}

                    Compact.ButtonStateSelector {
                        visible: modelData.inputType === "button"

                        isPressed: modelData.isPressed
                        onStateModified: (isPressed) => {
                            modelData.isPressed = isPressed
                        }
                    }

                    Compact.FloatSpinBox {
                        objectName: "macroOscAxis_" + index
                        visible: modelData.inputType === "axis"

                        minValue: -1.0
                        maxValue: 1.0
                        decimals: Style.decimalsPrecise
                        value: modelData.axisValue

                        onValueModified: (newValue) => {
                            modelData.axisValue = newValue
                        }
                    }
                }
            }
        }

        // Mouse button.
        DelegateChoice {
            roleValue: "mouse-button"

            DraggableAction {
                icon: bsi.icons.icon_mouse
                label: "Mouse Button"

                actionItem: RowLayout {
                    InputListener {
                        Layout.fillWidth: true

                        text: Helpers.safeText(
                            modelData.button, "Record Input"
                        )
                        callback: (inputs) => { modelData.updateButton(inputs) }
                        multipleInputs: false
                        eventTypes: ["mouse"]
                    }

                    LayoutHorizontalSpacer {}

                    Compact.ButtonStateSelector {
                        isPressed: modelData.isPressed
                        onStateModified: (isPressed) => {
                            modelData.isPressed = isPressed
                        }
                    }
                }
            }
        }

        // Mouse motion.
        DelegateChoice {
            roleValue: "mouse-motion"

            DraggableAction {
                icon: bsi.icons.icon_mouse
                label: "Mouse Motion"

                actionItem: RowLayout {
                    Label {
                        Layout.leftMargin: Style.dp(5)

                        text: "X-Axis"
                    }
                    Compact.SpinBox {
                        objectName: "macroMouseDx_" + index
                        from: -10000
                        to: 10000
                        stepSize: 5
                        value: modelData.dx

                        onValueModified: () => { modelData.dx = value }
                    }

                    Label {
                        text: "Y-Axis"

                        leftPadding: Style.dp(25)
                    }
                    Compact.SpinBox {
                        objectName: "macroMouseDy_" + index
                        from: -10000
                        to: 10000
                        stepSize: 5
                        value: modelData.dy

                        onValueModified: () => { modelData.dy = value }
                    }

                    LayoutHorizontalSpacer {}
                }
            }
        }

        // Pause action.
        DelegateChoice {
            roleValue: "pause"

            DraggableAction {
                icon: bsi.icons.icon_pause
                label: "Pause"

                actionItem: RowLayout {
                    Compact.FloatSpinBox {
                        objectName: "macroPauseDuration_" + index
                        minValue: 0.0
                        maxValue: 10.0
                        value: modelData.duration

                        onValueModified: (newValue) => {
                            modelData.duration = newValue
                        }
                    }
                    Label {
                        text: "seconds"
                    }
                    LayoutHorizontalSpacer {}
                }
            }
        }

        // vJoy action.
        DelegateChoice {
            roleValue: "vjoy"

            DraggableAction {
                icon: bsi.icons.icon_joystick
                label: "vJoy"

                actionItem: RowLayout {
                    VJoySelector {
                        objectName: "macroVjoyInput_" + index
                        Layout.alignment: Qt.AlignTop

                        validTypes: ["axis", "button", "hat"]
                        useCompact: true

                        onSelectionChanged: (vjoyId, inputType, inputId) => {
                            modelData.vjoyId = vjoyId
                            modelData.inputType = inputType
                            modelData.inputId = inputId
                        }

                        Component.onCompleted: () => {
                            initialize(
                                modelData.vjoyId,
                                modelData.inputType,
                                modelData.inputId
                            )
                        }
                    }

                    LayoutHorizontalSpacer {}

                    // Show different components based on input.
                    Compact.ButtonStateSelector {
                        visible: modelData.inputType === "button"

                        isPressed: modelData.isPressed
                        onStateModified: (isPressed) => {
                            modelData.isPressed = isPressed
                        }
                    }
                    ColumnLayout {
                        visible: modelData.inputType === "axis"

                        Compact.FloatSpinBox {
                            objectName: "macroVjoyAxis_" + index
                            minValue: -1.0
                            maxValue: 1.0
                            decimals: Style.decimalsPrecise
                            value: modelData.axisValue

                            onValueModified: (newValue) => {
                                modelData.axisValue = newValue
                            }
                        }

                        Compact.ComboBox {
                            objectName: "macroVjoyAxisMode_" + index
                            model: ["Absolute", "Relative"]

                            Component.onCompleted: () => {
                                currentIndex = find(
                                    Helpers.capitalize(modelData.axisMode)
                                )
                            }

                            onActivated: () => {
                                modelData.axisMode = currentValue
                            }
                        }
                    }
                    Compact.ComboBox {
                        objectName: "macroVjoyHat_" + index
                        visible: modelData.inputType === "hat"

                        textRole: "text"
                        valueRole: "value"

                        model: [
                            {value: "center", text: "Center"},
                            {value: "north", text: "North"},
                            {value: "north-east", text: "North East"},
                            {value: "east", text: "East"},
                            {value: "south-east", text: "South East"},
                            {value: "south", text: "South"},
                            {value: "south-west", text: "South West"},
                            {value: "west", text: "West"},
                            {value: "north-west", text: "North West"}
                        ]

                        currentIndex: indexOfValue(modelData.hatDirection)
                        Component.onCompleted: () => {
                            currentIndex = Qt.binding(
                                () => {return indexOfValue(modelData.hatDirection)}
                            )
                        }

                        onActivated: () => {
                            modelData.hatDirection = currentValue
                        }
                    }
                }
            }
        }

        // A step kept as it was saved: it can't be read (05 S117).
        DelegateChoice {
            roleValue: "unreadable"

            DraggableAction {
                icon: bsi.icons.warning
                label: "Unreadable step"

                actionItem: RowLayout {
                    Label {
                        Layout.fillWidth: true

                        text: modelData.problem
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    // Predefined button that removes a given action.
    component DeleteButton : IconButton {
        text: bsi.icons.remove
        font.pixelSize: Style.dp(16)
        actionId: "editor.macro.remove.step"

        onClicked: () => ActionKinds.run(_root, actionId, {row: index + 1})
    }

    // Displays an icon and also acts as the drag handle for the drag&drop
    // implementation.
    component Icon : Item {
        property string iconName: ""
        property string iconSource: ""
        property string label: ""
        property var target

        property alias dragActive: _dragArea.drag.active

        implicitWidth: _iconRow.implicitWidth
        implicitHeight: _iconRow.implicitHeight

        Row {
            id: _iconRow

            Label {
                text: bsi.icons.drag_handle
                font.family: Style.iconFont
                font.pixelSize: Style.dp(16)
            }
            Label {
                visible: iconName !== ""
                text: iconName
                font.family: Style.iconFont
                font.pixelSize: Style.dp(16)
            }
            Image {
                visible: iconSource !== ""
                source: iconSource
                width: Style.dp(16)
                height: Style.dp(16)
                fillMode: Image.PreserveAspectFit
            }
        }

        MouseArea {
            id: _dragArea

            // The drag moves a step; its action takes the step and where it goes.
            property string actionId: "editor.macro.move.step"

            anchors.fill: parent

            drag.target: target
            drag.axis: Drag.YAxis

            // Create a visualization of the dragged item.
            onPressed: () => {
                parent.parent.grabToImage(function(result) {
                    target.Drag.imageSource = result.url
                })
            }
        }

        HoverHandler {
            id: _iconHover
        }

        ToolTip {
            visible: _iconHover.hovered && label !== ""
            text: label
        }
    }

    component ActionDrop : DropArea {
        property int targetIndex
        property string insertionMode: "append"

        height: Style.dp(8)

        Layout.fillWidth: true

        onDropped: (drop) => {
            drop.accept()
            _marker.opacity = 0.0
            _root.action.dropCallback(targetIndex, drop.text, insertionMode)
        }

        onEntered: () => { _marker.opacity = 1.0 }
        onExited: () => { _marker.opacity = 0.0 }

        Rectangle {
            anchors.fill: parent
            color: "transparent"

            Rectangle {
                id: _marker

                y: parent.y+Style.dp(5)
                height: Style.dp(10)
                anchors.left: parent.left
                anchors.right: parent.right

                opacity: 0.0
                color: Style.accent
            }
        }
    }

    component DraggableAction : ColumnLayout {
        id: _draggableAction

        // Widget properties.
        property string icon: ""
        property string icon_qrc: ""
        property string label: ""
        property alias actionItem: _actionLoader.sourceComponent

        // Ensure entire width is taken up.
        width: ListView.view ? ListView.view.width : 0
        spacing: Style.dp(1)

        // Define drag&drop behavior.
        Drag.dragType: Drag.Automatic
        Drag.active: _icon.dragActive
        Drag.supportedActions: Qt.MoveAction
        Drag.proposedAction: Qt.MoveAction
        Drag.mimeData: {
            "text/plain": index.toString()
        }
        Drag.onDragFinished: function (action) {
            // If the drop action ought to be ignored, reset the UI by calling
            // the InputConfiguration.qml reload function.
            if (action === Qt.IgnoreAction) {
                reload();
            }
        }

        // Widget content assembly.
        RowLayout {
            id: _actionContent
            spacing: Style.dp(4)

            Icon {
                id: _icon

                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Style.dp(10)

                iconName: icon
                iconSource: icon_qrc
                label: _draggableAction.label
                target: _draggableAction
            }

            // Holds action specific UI elements.
            Loader {
                id: _actionLoader

                Layout.alignment: Qt.AlignTop | Qt.AlignLeft
                Layout.fillWidth: true
            }

            LayoutHorizontalSpacer {}

            DeleteButton {
                Layout.rightMargin: Style.dp(10)
            }
        }

        ActionDrop {
            Layout.bottomMargin: -Style.dp(4)
            Layout.topMargin: -Style.dp(4)

            targetIndex: index
        }
    }

}
