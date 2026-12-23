// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm

// Live Log Reader › Trace (D-01-TRACE): tick the controls to follow, turn
// Tracing on, and each ticked control's RAW, WIRING and OUTPUT lines show
// here (and in trace.log). Tracing keeps running when the window closes;
// the red debug mode shows it is on.
ColumnLayout {
    id: _root

    // The tab's TraceView (DialogLiveLog.qml keeps it for the tab's dot).
    required property TraceView view
    // Runs one of the Live Log window's declared actions: (id, args) => ... (set by
    // DialogLiveLog, which owns the declarations, 13 S119).
    property var runAction: function(id, args) {}

    // The tree's rows by name (a control is "<device> / <control>"), for the actions.
    function treeNames() {
        var out = []
        for (var i = 0; i < _tree.count; i++) {
            var it = _tree.itemAtIndex(i)
            if (it && it.rowKind !== "sep" && it.rowKind !== "header")
                out.push(it.rowName)
        }
        return out
    }
    function _treeRow(name) {
        var key = String(name).toLowerCase()
        for (var i = 0; i < _tree.count; i++) {
            var it = _tree.itemAtIndex(i)
            if (it && it.rowKind !== "sep" && it.rowKind !== "header"
                    && it.rowName.toLowerCase() === key)
                return it
        }
        return null
    }
    function hasTreeRow(name) { return _treeRow(name) !== null }
    function tickNamed(name, on) { var it = _treeRow(name); if (it) it.applyTick(on) }
    function toggleNamed(name) { var it = _treeRow(name); if (it) view.toggleOpen(it.device) }
    function pointChosen(name, on) { view.setPoint(name, on) }
    // Keeps to the newest line while scrolled to the end.
    property bool follow: true
    // The notice's "Go to line" (liveLog.trace.goToNotice).
    function goToNotice() {
        var at = _root.view.noticeLine()
        if (at < 0)
            return
        _root.follow = false
        _lines.currentIndex = at
        _lines.positionViewAtIndex(at, ListView.Center)
    }

    // Asks once (01 S140); the file is emptied only on the red button.
    function _askClearFile() {
        Confirm.ask(_root, {
            title: "Clear Trace File",
            text: "This deletes trace.log and its older copy, "
                + "trace.log.1.",
            undoable: false,
            action: "Clear Trace File",
            onAccept: function() {
                _root.follow = true
                _root.view.clearFile()
            }
        })
    }

    spacing: Style.dp(8)

    // OSC test mode (Gremlin.Backend, 09 S178-S180): read again while the tab shows.
    readonly property OscTestMode oscTest: _oscTest
    OscTestMode { id: _oscTest }
    Timer {
        interval: 250
        running: _root.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: _oscTest.refresh()
    }

    // Polled only while the tab shows.
    Timer {
        interval: 250
        running: _root.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: _root.view.refresh()
    }
    onVisibleChanged: if (visible) view.reloadTree()

    Connections {
        target: _root.view
        function onLinesAdded() {
            if (_root.follow)
                Qt.callLater(_lines.positionViewAtEnd)
        }
    }

    // A tick box: 0 off, 1 partly (some of a device's controls), 2 on.
    component Tick: Rectangle {
        id: _tick

        property int tickState: 0
        signal clicked()

        implicitWidth: Style.dp(15)
        implicitHeight: Style.dp(15)
        radius: Style.dp(3)
        color: tickState > 0 ? Style.accent : Style.bgWell
        border.color: tickState > 0 ? Style.accent : Style.lineStrong
        Label {
            anchors.centerIn: parent
            text: _tick.tickState === 2 ? "✓" : _tick.tickState === 1 ? "–" : ""
            color: Style.onColor
            font.pixelSize: Style.dp(11)
            font.bold: true
        }
        MouseArea {
            property string noAction: "Only raises the tick box's clicked signal; the row's handler runs liveLog.trace.tick."
            anchors.fill: parent
            anchors.margins: -Style.dp(3)
            cursorShape: Qt.PointingHandCursor
            onClicked: _tick.clicked()
        }
    }

    // A choice from the list or a typed number: Enter, a pick or leaving the
    // field applies it; a refused one goes back to the current value and
    // the reason shows beside it.
    component TypedChoice: ColumnLayout {
        id: _choice

        property var choices: []
        property string current: ""
        property string error: ""
        property string unit: ""
        signal apply(string text)

        spacing: Style.dp(4)

        function _put(text) {
            if (text.trim().length === 0 || text === current) {
                _box.editText = current
                return
            }
            _choice.apply(text)
            _box.editText = _choice.current
        }
        onCurrentChanged: _box.editText = current

        RowLayout {
            spacing: Style.dp(6)
            ComboBox {
                id: _box
                objectName: _choice.objectName + "Box"
                editable: true
                Layout.preferredWidth: Style.dp(90)
                model: _choice.choices
                currentIndex: _choice.choices.indexOf(_choice.current)
                Component.onCompleted: editText = _choice.current
                onActivated: function(index) { _choice._put(_choice.choices[index]) }
                onAccepted: _choice._put(editText)
                onActiveFocusChanged: if (!activeFocus) _choice._put(editText)
            }
            Label {
                text: _choice.unit
                color: Style.fg
            }
        }
        Label {
            objectName: _choice.objectName + "Error"
            visible: _choice.error.length > 0
            text: _choice.error
            color: Style.dangerTextSoft
        }
    }

    // A point's tag, coloured per point.
    component PointTag: Rectangle {
        id: _tag

        property string point: ""

        implicitWidth: Math.max(Style.dp(64), _tagText.implicitWidth + Style.dp(12))
        implicitHeight: _tagText.implicitHeight + Style.dp(2)
        radius: Style.dp(3)
        color: point === "RAW" ? Style.infoFill
            : point === "WIRING" ? Style.bgSelected
            : point === "OUTPUT" ? Style.okFill
            : point === "BLOCKED" ? Style.dangerFill
            : point === "EVENT" ? Style.bgRaised
            : Style.noteFill
        Label {
            id: _tagText
            anchors.centerIn: parent
            text: _tag.point
            font.pixelSize: Style.dp(11)
            font.bold: true
            color: _tag.point === "RAW" ? Style.infoText
                : _tag.point === "WIRING" ? Style.fgStrong
                : _tag.point === "OUTPUT" ? Style.okText
                : _tag.point === "BLOCKED" ? Style.dangerTextSoft
                : _tag.point === "EVENT" ? Style.fg
                : Style.noteText
        }
    }

    // The narrowest this tab can be: the bar's other controls at their own
    // widths, and the Find box at the room it needs to type in (GC-TOOLS-3).
    // The window's smallest width follows it (DialogLiveLog.qml).
    readonly property real findRoom: Style.dp(160) + _find.tickRoom
    readonly property real neededWidth: _bar.implicitWidth - _find.implicitWidth + findRoom

    // The switch, the filters and the buttons.
    RowLayout {
        id: _bar
        Layout.fillWidth: true
        spacing: Style.dp(8)

        Switch {
            id: _switch
            objectName: "traceSwitch"
            text: _root.view.tracing ? "Tracing on" : "Tracing off"
            font.bold: true
            checked: _root.view.tracing
            actionId: "liveLog.trace.switch"
            onToggled: _root.runAction("liveLog.trace.switch", {checked: checked})
            ToolTip.visible: hovered
            ToolTip.text: _root.view.tracing
                ? "Stop tracing (it also stops from Debug › Tracing)"
                : "Follows the ticked controls from the device to vJoy. "
                    + "It keeps running when you close this window."
        }
        CheckBox {
            objectName: "traceKeepOn"
            actionId: "liveLog.trace.keepOn"
            text: "Keep tracing on after a restart"
            checked: _root.view.keepOn
            onToggled: _root.runAction("liveLog.trace.keepOn", {checked: checked})
            ToolTip.visible: hovered
            ToolTip.text: "Tracing and the ticked rows start again when the "
                + "program starts"
        }
        Label {
            objectName: "traceSince"
            text: _root.view.sinceText
            color: Style.okText
            visible: text.length > 0
        }

        SearchBox {
            id: _find
            objectName: "traceFind"
            fieldName: "traceFindField"
            Layout.fillWidth: true
            Layout.minimumWidth: _root.findRoom
            Layout.leftMargin: Style.dp(8)
            Layout.alignment: Qt.AlignTop
            tagWindow: "liveLog"
            placeholder: "Find"
            count: _root.view.shownCount
            onQueryChanged: _root.view.find = query
        }

        Label { text: "Show" }
        ComboBox {
            objectName: "traceShow"
            implicitContentWidthPolicy: ComboBox.WidestText
            model: ["All", "Warnings"]
            currentIndex: _root.view.warningsOnly ? 1 : 0
            property string actionId: "liveLog.trace.show"
            onActivated: _root.runAction(actionId, {value: currentText})
        }

        Button {
            id: _pointsButton
            // Opens the Points menu: no action of its own, its rows are liveLog.trace.point.
            noAction: "Opens the Points menu, whose rows are the liveLog.trace.point action."
            text: "Points: " + _root.view.pointsText + " ▾"
            onClicked: _pointsMenu.open()
            ThemedMenu {
                id: _pointsMenu
                y: _pointsButton.height
                Repeater {
                    model: _root.view.pointNames
                    delegate: ThemedMenuItem {
                        required property string modelData
                        actionId: "liveLog.trace.point"
                        text: modelData
                        checkable: true
                        checked: _root.view.points.indexOf(modelData) >= 0
                        onTriggered: _root.runAction("liveLog.trace.point", {row: modelData, checked: checked})
                    }
                }
            }
        }

        Button {
            actionId: "liveLog.trace.clearView"
            text: qsTr("Clear View")
            ToolTip.visible: hovered
            ToolTip.text: "Empty this view (trace.log keeps every line)"
            onClicked: _root.runAction("liveLog.trace.clearView", {})
        }
        Button {
            actionId: "liveLog.trace.showFile"
            text: qsTr("Show Trace File")
            onClicked: _root.runAction("liveLog.trace.showFile", {})
        }
        Button {
            id: _optionsButton
            objectName: "traceOptions"
            // Opens the options panel: no action of its own; the panel's button is
            // liveLog.trace.clearFile.
            noAction: "Opens the options panel, whose acting button is liveLog.trace.clearFile."
            text: qsTr("Options ▾")
            onClicked: _options.opened ? _options.close() : _options.open()

            // Trace options: the Axis lines rate, the Max size and Clear
            // Trace File…. Escape or a click outside closes it.
            Popup {
                id: _options
                objectName: "traceOptionsPanel"
                y: _optionsButton.height + Style.dp(4)
                x: _optionsButton.width - width
                padding: Style.dp(14)
                closePolicy: Popup.CloseOnPressOutside | Popup.CloseOnEscape
                background: Rectangle {
                    color: Style.bgRaised
                    border.color: Style.lineStrong
                    radius: Style.dp(6)
                }

                contentItem: ColumnLayout {
                    spacing: Style.dp(8)

                    Label {
                        text: "Trace options"
                        color: Style.fgStrong
                        font.bold: true
                    }

                    Label { text: "Axis lines"; font.bold: true; color: Style.fg }
                    TypedChoice {
                        objectName: "traceAxisRate"
                        unit: "per second"
                        choices: _root.view.axisRateChoices
                        current: _root.view.axisRateText
                        error: _root.view.axisRateError
                        onApply: function(text) { _root.view.setAxisRate(text) }
                    }
                    Label {
                        Layout.preferredWidth: Style.dp(320)
                        text: "Pick 10, 8, 6, 4, 3, 2, 1 or type 0.1–50 (0.5 = a line "
                            + "every 2 s). Lower it if the file fills too fast."
                        color: Style.fgMuted
                        wrapMode: Text.WordWrap
                    }

                    Label { text: "Max size"; font.bold: true; color: Style.fg }
                    TypedChoice {
                        objectName: "traceMaxSize"
                        unit: "MB"
                        choices: _root.view.maxMbChoices
                        current: _root.view.maxMbText
                        error: _root.view.maxMbError
                        onApply: function(text) { _root.view.setMaxMb(text) }
                    }
                    Label {
                        objectName: "traceMaxSizeKept"
                        text: "Up to " + (_root.view.maxMb * 2)
                            + " MB kept: trace.log plus one older copy"
                        color: Style.fgMuted
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 1
                        color: Style.line
                    }

                    RowLayout {
                        spacing: Style.dp(10)
                        Label { text: "Trace file"; font.bold: true; color: Style.fg }
                        Label {
                            objectName: "traceFileDetail"
                            text: _root.view.fileDetail
                            color: Style.fgMuted
                        }
                    }
                    DangerButton {
                        objectName: "traceClearFile"
                        actionId: "liveLog.trace.clearFile"
                        text: qsTr("Clear Trace File…")
                        enabled: _root.view.hasFile
                        ToolTip.visible: hovered
                        ToolTip.text: "Delete trace.log and its older copy (asks first)"
                        onClicked: _root.runAction("liveLog.trace.clearFile", {})
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.fillHeight: true
        spacing: Style.dp(8)

        // Left: the controls to trace.
        Rectangle {
            Layout.preferredWidth: Style.dp(320)
            Layout.fillHeight: true
            color: Style.bgCard
            border.color: Style.line
            radius: Style.dp(3)

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: Style.dp(1)
                spacing: 0

                Label {
                    Layout.margins: Style.dp(8)
                    text: "CONTROLS TO TRACE"
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(11)
                }

                ListView {
                    id: _tree
                    objectName: "traceTree"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    model: _root.view.tree
                    ScrollBar.vertical: ScrollBar {}

                    delegate: Item {
                        id: _row

                        required property int index
                        required property string rowKind
                        required property string rowText
                        required property string target
                        required property int check
                        required property string countText
                        required property bool expanded
                        required property string device
                        required property string controlKind
                        required property int controlIndex

                        // What the Timing, Response Times, Memory and Qt categories rows
                        // are for; the Qt categories tip says when QT_LOGGING_RULES overrides
                        // the ticks (01 S219).
                        readonly property string tip: rowKind === "timing"
                            ? "How fast your sticks' inputs are handled"
                            : rowKind === "response"
                                ? "How long windows, maps and files take to open"
                            : rowKind === "memory"
                                ? "What the program's memory does at each window, page and tray change"
                            : rowKind === "qt-categories"
                                ? (_root.view.qtRulesOutside
                                    ? "QT_LOGGING_RULES is set outside the program and overrides these ticks"
                                    : "Qt's own memory and speed lines, written to qt.log")
                                : ""

                        width: ListView.view.width
                        implicitHeight: rowKind === "sep" ? Style.dp(9)
                            : rowKind === "header" ? Style.dp(24)
                            : Style.dp(26)
                        objectName: "traceRow_" + rowKind + "_" + rowText

                        // The row's name for the actions: a control is "<device> / <control>"
                        // and a Qt category "Qt categories / <name>" (the Memory part and
                        // the Memory row would share a name).
                        readonly property string rowName: rowKind === "control" && device !== ""
                            ? device + " / " + rowText
                            : rowKind === "qt-category" ? "Qt categories / " + rowText : rowText

                        // Ticks or unticks the row (what the tick box and liveLog.trace.tick do).
                        function applyTick(on) {
                            if (rowKind === "device")
                                _root.view.setDevice(device, on)
                            else if (rowKind === "oos")
                                _root.view.setOutOfStep(device, on)
                            else if (rowKind === "hidhide")
                                _root.view.setHidhide(on)
                            else if (rowKind === "screen-saver")
                                _root.view.setScreenSaver(on)
                            else if (rowKind === "window")
                                _root.view.setWindow(on)
                            else if (rowKind === "timing")
                                _root.view.setTiming(on)
                            else if (rowKind === "osc")
                                _root.view.setOscAll(on)
                            else if (rowKind === "osc-area")
                                _root.view.setOsc(controlKind, on)
                            else if (rowKind === "response")
                                _root.view.setResponseAll(on)
                            else if (rowKind === "response-part")
                                _root.view.setResponse(controlKind, on)
                            else if (rowKind === "memory")
                                _root.view.setMemoryAll(on)
                            else if (rowKind === "memory-part")
                                _root.view.setMemory(controlKind, on)
                            else if (rowKind === "qt-categories")
                                _root.view.setQtCategoriesAll(on)
                            else if (rowKind === "qt-category")
                                _root.view.setQtCategory(controlKind, on)
                            else if (rowKind === "trace-row")
                                _root.view.setRow(controlKind, on)
                            else
                                _root.view.setTick(device, controlKind, controlIndex, on)
                        }

                        Rectangle {
                            visible: _row.rowKind === "sep"
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            height: 1
                            color: Style.line
                        }

                        Label {
                            visible: _row.rowKind === "header"
                            anchors.left: parent.left
                            anchors.leftMargin: Style.dp(46)
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: Style.dp(3)
                            text: _row.rowText.toUpperCase()
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(11)
                        }

                        RowLayout {
                            visible: _row.rowKind !== "sep" && _row.rowKind !== "header"
                            anchors.fill: parent
                            anchors.leftMargin: _row.rowKind === "control" ? Style.dp(46)
                                : (_row.rowKind === "oos" || _row.rowKind === "osc-area"
                                   || _row.rowKind === "response-part"
                                   || _row.rowKind === "memory-part"
                                   || _row.rowKind === "qt-category")
                                    ? Style.dp(30) : Style.dp(8)
                            anchors.rightMargin: Style.dp(10)
                            spacing: Style.dp(7)

                            // A device opens to its controls.
                            Label {
                                visible: _row.rowKind === "device"
                                Layout.preferredWidth: Style.dp(12)
                                text: _row.countText === "" ? "" : (_row.expanded ? "▾" : "▸")
                                color: Style.fgMuted
                                MouseArea {
                                    property string actionId: "liveLog.trace.toggleOpen"
                                    anchors.fill: parent
                                    anchors.margins: -Style.dp(4)
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: _root.runAction("liveLog.trace.toggleOpen", {row: _row.rowName})
                                }
                            }
                            Tick {
                                objectName: "traceTick_" + _row.rowKind + "_" + _row.rowText
                                property string actionId: "liveLog.trace.tick"
                                tickState: _row.check
                                onClicked: _root.runAction("liveLog.trace.tick",
                                    {row: _row.rowName, checked: _row.check !== 2})
                            }
                            Label {
                                Layout.fillWidth: true
                                text: _row.rowText
                                elide: Text.ElideRight
                                font.bold: _row.rowKind === "device" || _row.rowKind === "osc"
                                    || _row.rowKind === "response" || _row.rowKind === "memory"
                                    || _row.rowKind === "qt-categories"
                                font.pixelSize: _row.rowKind === "oos" ? Style.dp(12) : Style.fontSize
                                color: (_row.rowKind === "device" || _row.rowKind === "osc"
                                        || _row.rowKind === "response" || _row.rowKind === "memory"
                                        || _row.rowKind === "qt-categories")
                                    ? Style.fgStrong : Style.fg
                                HoverHandler { id: _rowHover }
                                ToolTip.visible: _rowHover.hovered && _row.tip.length > 0
                                ToolTip.text: _row.tip
                                MouseArea {
                                    property string actionId: "liveLog.trace.toggleOpen"
                                    anchors.fill: parent
                                    enabled: _row.rowKind === "device" && _row.countText !== ""
                                    onClicked: _root.runAction("liveLog.trace.toggleOpen", {row: _row.rowName})
                                }
                            }
                            Label {
                                visible: text.length > 0
                                text: _row.rowKind === "control" ? _row.target : _row.countText
                                color: _row.rowKind === "control" ? Style.fgDisabled : Style.fgMuted
                                font.family: _row.rowKind === "control" ? Style.monoFont : Style.uiFont
                                font.pixelSize: Style.dp(11)
                            }
                        }
                    }
                }

                // The OSC area (09 S178-S180): OSC test mode checks OSC inside this
                // PC. Off at every start; never saved.
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 1
                    color: Style.line
                }
                ColumnLayout {
                    objectName: "traceOscArea"
                    Layout.fillWidth: true
                    Layout.margins: Style.dp(8)
                    spacing: Style.dp(6)

                    Label {
                        text: "OSC"
                        color: Style.fgMuted
                        font.pixelSize: Style.dp(11)
                    }
                    Switch {
                        objectName: "traceOscTestMode"
                        actionId: "liveLog.trace.oscTestMode"
                        text: "OSC test mode"
                        checked: _oscTest.on
                        onToggled: _root.runAction("liveLog.trace.oscTestMode", {checked: checked})
                        ToolTip.visible: hovered
                        ToolTip.text: "Listens only on 127.0.0.1 so you can check OSC inside "
                            + "this PC. It's off each time the program starts."
                    }
                    Label {
                        objectName: "traceOscTestStatus"
                        visible: _oscTest.on && _oscTest.statusText.length > 0
                        Layout.fillWidth: true
                        text: _oscTest.statusText
                        color: Style.warn
                        wrapMode: Text.WordWrap
                        font.pixelSize: Style.dp(11)
                    }
                    Button {
                        objectName: "traceOscSendTest"
                        actionId: "liveLog.trace.oscSendTest"
                        visible: _oscTest.on
                        text: qsTr("Send test message")
                        enabled: !_oscTest.busy
                        onClicked: _root.runAction("liveLog.trace.oscSendTest", {})
                    }
                    Label {
                        objectName: "traceOscTestResult"
                        visible: _oscTest.on && _oscTest.resultText.length > 0
                        Layout.fillWidth: true
                        text: _oscTest.resultText
                        color: Style.fg
                        wrapMode: Text.WordWrap
                        font.pixelSize: Style.dp(11)
                    }
                }

                Label {
                    Layout.fillWidth: true
                    Layout.margins: Style.dp(8)
                    wrapMode: Text.WordWrap
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(11)
                    text: "The program remembers your ticks. Tracing starts off each time the program "
                        + "starts unless Keep tracing on after a restart is ticked. Every trace also records devices being plugged in or unplugged, "
                        + "Run and Stop, and HidHide changes. OSC is followed only for the OSC areas that are ticked."
                }
            }
        }

        // Right: the notice, the lines and the status bar.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Style.dp(8)

            Rectangle {
                objectName: "traceClearError"
                visible: _root.view.clearError.length > 0
                Layout.fillWidth: true
                implicitHeight: _clearErrorRow.implicitHeight + Style.dp(14)
                radius: Style.dp(3)
                color: Style.dangerFill
                border.color: Style.danger

                RowLayout {
                    id: _clearErrorRow
                    anchors.fill: parent
                    anchors.margins: Style.dp(7)
                    spacing: Style.dp(10)
                    Label {
                        Layout.fillWidth: true
                        text: "The program couldn't clear the trace file: " + _root.view.clearError + ". Close any program that has it open, then try again."
                        color: Style.dangerTextSoft
                        wrapMode: Text.WordWrap
                    }
                    Button {
                        actionId: "liveLog.trace.dismissClearError"
                        text: "✕"
                        flat: true
                        onClicked: _root.runAction("liveLog.trace.dismissClearError", {})
                    }
                }
            }

            Rectangle {
                objectName: "traceNotice"
                visible: _root.view.notice.length > 0
                Layout.fillWidth: true
                implicitHeight: _noticeRow.implicitHeight + Style.dp(14)
                radius: Style.dp(3)
                color: Style.noteFill
                border.color: Style.warn

                RowLayout {
                    id: _noticeRow
                    anchors.fill: parent
                    anchors.margins: Style.dp(7)
                    spacing: Style.dp(10)
                    Label {
                        Layout.fillWidth: true
                        text: "⚠ " + _root.view.notice
                        color: Style.noteText
                        wrapMode: Text.WordWrap
                    }
                    Button {
                        actionId: "liveLog.trace.goToNotice"
                        text: qsTr("Go to line")
                        onClicked: _root.runAction("liveLog.trace.goToNotice", {})
                    }
                    Button {
                        actionId: "liveLog.trace.dismissNotice"
                        text: "✕"
                        flat: true
                        ToolTip.visible: hovered
                        ToolTip.text: "Hide this notice (the line stays)"
                        onClicked: _root.runAction("liveLog.trace.dismissNotice", {})
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: Style.bgWell
                border.color: Style.line
                radius: Style.dp(3)
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Style.dp(1)
                    spacing: 0

                    // Column heads.
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: Style.dp(26)
                        color: Style.bgCard
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Style.dp(10)
                            spacing: Style.dp(10)
                            Repeater {
                                model: [["TIME", 96], ["CONTROL", 150], ["POINT", 84], ["DETAIL", -1]]
                                delegate: Label {
                                    required property var modelData
                                    text: modelData[0]
                                    Layout.preferredWidth: modelData[1] > 0 ? Style.dp(modelData[1]) : -1
                                    Layout.fillWidth: modelData[1] < 0
                                    color: Style.fgMuted
                                    font.pixelSize: Style.dp(11)
                                    font.bold: true
                                }
                            }
                        }
                    }

                    ListView {
                        id: _lines
                        objectName: "traceLines"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: _root.view.lines
                        currentIndex: -1
                        ScrollBar.vertical: ScrollBar {}
                        onMovementEnded: _root.follow = atYEnd

                        delegate: Rectangle {
                            id: _line

                            required property int index
                            required property string time
                            required property string control
                            required property string point
                            required property string detail
                            required property bool warning

                            width: ListView.view.width
                            implicitHeight: Math.max(_detail.implicitHeight, Style.dp(20)) + Style.dp(6)
                            color: ListView.isCurrentItem ? Style.bgSelected
                                : warning ? Style.noteFill : "transparent"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Style.dp(10)
                                anchors.rightMargin: Style.dp(10)
                                spacing: Style.dp(10)
                                Label {
                                    Layout.preferredWidth: Style.dp(96)
                                    Layout.alignment: Qt.AlignTop
                                    Layout.topMargin: Style.dp(3)
                                    text: _line.time
                                    color: Style.fgMuted
                                    font.family: Style.monoFont
                                    font.pixelSize: Style.dp(12)
                                }
                                Label {
                                    Layout.preferredWidth: Style.dp(150)
                                    Layout.alignment: Qt.AlignTop
                                    Layout.topMargin: Style.dp(3)
                                    text: _line.control || "—"
                                    elide: Text.ElideRight
                                    color: Style.fg
                                    font.family: Style.monoFont
                                    font.pixelSize: Style.dp(12)
                                }
                                Item {
                                    Layout.preferredWidth: Style.dp(84)
                                    Layout.preferredHeight: _pt.implicitHeight
                                    Layout.alignment: Qt.AlignTop
                                    Layout.topMargin: Style.dp(3)
                                    PointTag {
                                        id: _pt
                                        point: _line.point
                                    }
                                }
                                Label {
                                    id: _detail
                                    Layout.fillWidth: true
                                    Layout.alignment: Qt.AlignTop
                                    Layout.topMargin: Style.dp(3)
                                    text: _line.detail
                                    wrapMode: Text.Wrap
                                    color: Style.fg
                                    font.family: Style.monoFont
                                    font.pixelSize: Style.dp(12)
                                }
                            }
                        }

                        Label {
                            anchors.centerIn: parent
                            visible: _lines.count === 0
                            width: parent.width - Style.dp(40)
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            color: Style.fgMuted
                            text: _root.view.tracing
                                ? "Tracing is on. Use a ticked control and its lines show here."
                                : "Tick the controls to follow, then turn Tracing on."
                        }
                    }
                }
            }

            // Status bar.
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: _status.implicitHeight + Style.dp(12)
                color: Style.bgCard
                border.color: Style.line
                radius: Style.dp(3)
                RowLayout {
                    id: _status
                    anchors.fill: parent
                    anchors.leftMargin: Style.dp(10)
                    anchors.rightMargin: Style.dp(10)
                    spacing: Style.dp(18)
                    Label {
                        objectName: "traceStatusTicked"
                        textFormat: Text.StyledText
                        color: Style.fgMuted
                        text: "<b>" + _root.view.deviceCount + "</b> "
                            + (_root.view.deviceCount === 1 ? "device" : "devices")
                            + " · <b>" + _root.view.controlCount + "</b> controls ticked"
                    }
                    Label {
                        objectName: "traceStatusLines"
                        textFormat: Text.StyledText
                        color: Style.fgMuted
                        text: _root.view.shownCount === _root.view.lineCount
                            ? "<b>" + _root.view.lineCount + "</b> lines"
                            : "<b>" + _root.view.shownCount + "</b> of "
                                + _root.view.lineCount + " lines"
                    }
                    Label {
                        objectName: "traceStatusFile"
                        color: Style.fgMuted
                        text: _root.view.fileText
                    }
                    Label {
                        color: Style.fgMuted
                        text: "In Save Diagnostics"
                    }
                    Item { Layout.fillWidth: true }
                }
            }
        }
    }
}
