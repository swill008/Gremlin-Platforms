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

import "row_lookup.js" as RowLookup

// Live Log Reader › Trace (D-01-TRACE): select the controls to follow, turn
// Tracing on, and each selected control's RAW, WIRING and OUTPUT lines show
// here (and in trace.log). Tracing keeps running when the window closes;
// the red debug mode shows it is on.
ColumnLayout {
    id: _root

    // The tab's TraceView (DialogLiveLog.qml keeps it for the tab's dot).
    required property TraceView view
    // Runs one of the Live Log window's declared actions: (id, args) => ... (set by
    // DialogLiveLog, which owns the declarations, 13 S119).
    property var runAction: function(id, args) {}
    // Keeps the list's width (logical px at 100 % scale) and whether it is folded: (width,
    // folded) => ... (set by DialogLiveLog, which keeps the window's choices).
    property var saveList: function(width, folded) {}
    // Asks the one Clear Log question of the window: (title, text, doClear) => ... (set by
    // DialogLiveLog, whose other Clear Log buttons ask it too, 01 S108, S140).
    property var askClear: function(title, text, doClear) {}

    // The list's rows, as the view declares them ({key, name}): a click passes the key and an
    // action may name a row by its key or its name, through the one shared lookup (13 S124).
    function _rows() { return _root.view.treeRows() }
    function _key(r) { return r.key }
    function _name(r) { return r.name }
    function treeNames() { return _rows().map(_name) }
    // The one row called `row` (its key or its name); throws "not_found: ..." or
    // "bad_args: ..." (several rows, listed).
    function _rowCalled(row) { return RowLookup.find(_rows(), row, _key, _name) }
    function tickNamed(row, on) { _root.view.tickRow(_rowCalled(row).key, on) }
    function toggleNamed(row) { _root.view.toggleRow(_rowCalled(row).key) }
    // The Points menu's rows ({key, name}): a point is keyed by its name (the one id the trace
    // owner knows it by); a click passes the row's key and an action names it by key or name,
    // through the same shared lookup (13 S124).
    function pointRows() { return _root.view.pointNames.map(function(n) { return {key: n, name: n} }) }
    function pointNamesShown() { return pointRows().map(_name) }
    function pointChosen(row, on) {
        _root.view.setPoint(RowLookup.find(pointRows(), row, _key, _name).key, on)
    }

    // The list: wider by default so every name shows, its width dragged and kept, and
    // folded away to a tab on the trace view's edge (01 S146 (4)).
    readonly property real defaultListWidth: Style.dp(375)
    readonly property real minListWidth: Style.dp(220)
    property real listWidth: defaultListWidth
    property bool listFolded: false
    function restoreList(width, folded) {
        if (Number(width) > 0)
            listWidth = Math.max(minListWidth, Number(width) * Style.uiScale / 100)
        listFolded = !!folded
    }
    function _keepList() { _root.saveList(Math.round(listWidth * 100 / Style.uiScale), listFolded) }
    function setListFolded(folded) {
        listFolded = !!folded
        _keepList()
    }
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

    // Asks the window's one Clear Log question (01 S140, S108); the red button empties
    // trace.log in place, and trace.log.1 stays (S149 (5)).
    function _askClearLog() {
        _root.askClear("Clear trace.log?", "This removes every line in the file.", function() {
            _root.follow = true
            _root.view.clearFile()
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
                : "Follows the selected controls from the device to vJoy. "
                    + "It keeps running when you close this window."
        }
        CheckBox {
            objectName: "traceKeepOn"
            actionId: "liveLog.trace.keepOn"
            text: "Keep tracing on after a restart"
            checked: _root.view.keepOn
            onToggled: _root.runAction("liveLog.trace.keepOn", {checked: checked})
            ToolTip.visible: hovered
            ToolTip.text: "Tracing and the selected rows start again when the "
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
            objectName: "tracePoints"
            // Opens the Points menu: no action of its own, its rows are liveLog.trace.point.
            noAction: "Opens the Points menu, whose rows are the liveLog.trace.point action."
            // A count, never the list: one size, the widest count's, so the window never
            // grows (S149 (1), 09 S196).
            text: "Points: " + _root.view.pointsText + " ▾"
            Layout.preferredWidth: Math.ceil(_pointsWidest.advanceWidth) + leftPadding + rightPadding
            TextMetrics {
                id: _pointsWidest
                font: _pointsButton.font
                text: "Points: " + _root.view.pointNames.length + " of "
                    + _root.view.pointNames.length + " ▾"
            }
            ToolTip.visible: hovered && _root.view.hiddenPointsText.length > 0
            ToolTip.text: _root.view.hiddenPointsText
            onClicked: _pointsMenu.open()
            ThemedMenu {
                id: _pointsMenu
                y: _pointsButton.height
                Repeater {
                    model: _root.pointRows()
                    delegate: ThemedMenuItem {
                        required property var modelData
                        actionId: "liveLog.trace.point"
                        text: modelData.name
                        checkable: true
                        checked: _root.view.points.indexOf(modelData.name) >= 0
                        onTriggered: _root.runAction("liveLog.trace.point", {row: modelData.key, checked: checked})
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
        // The Log Files window (01 S250).
        Button {
            objectName: "traceLogFiles"
            actionId: "liveLog.trace.logFiles"
            text: qsTr("Log Files…")
            onClicked: _root.runAction("liveLog.trace.logFiles", {})
        }
        Button {
            id: _optionsButton
            objectName: "traceOptions"
            // Opens the options panel: no action of its own; the panel's button is
            // liveLog.trace.clearLog.
            noAction: "Opens the options panel, whose acting button is liveLog.trace.clearLog."
            text: qsTr("Options ▾")
            onClicked: _options.opened ? _options.close() : _options.open()

            // Trace options: the Axis lines rate, the pointer to the log file settings
            // (Options › Logs, S248), the file sizes and Clear Log. Escape or a click outside
            // closes it.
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

                    // Every log file setting is on Options › Logs (S248, S149 (3)).
                    Label {
                        objectName: "traceLogSettings"
                        property string actionId: "liveLog.trace.logSettings"
                        textFormat: Text.StyledText
                        text: "<a href=\"logs\">Log file settings: see Options › Logs</a>"
                        linkColor: Style.accent
                        onLinkActivated: _root.runAction("liveLog.trace.logSettings", {})
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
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
                        objectName: "traceClearLog"
                        actionId: "liveLog.trace.clearLog"
                        text: qsTr("Clear Log")
                        // trace.log has content: only trace.log is emptied (S149 (5)).
                        enabled: _root.view.canClear
                        ToolTip.visible: hovered
                        ToolTip.text: "Empties trace.log (asks first); its older copy stays"
                        onClicked: _root.runAction("liveLog.trace.clearLog", {})
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.fillHeight: true
        spacing: 0

        // Left: the controls to trace, or, folded, a tab on the trace view's edge.
        LiveLogTraceList {
            id: _list
            visible: !_root.listFolded
            Layout.preferredWidth: _root.listWidth
            Layout.fillHeight: true
            view: _root.view
            oscTest: _oscTest
            runAction: _root.runAction
        }

        // The drag edge: the list's width, kept with the window's choices.
        Item {
            objectName: "traceListEdge"
            visible: !_root.listFolded
            Layout.preferredWidth: Style.dp(10)
            Layout.fillHeight: true
            Rectangle {
                anchors.centerIn: parent
                width: Style.dp(2)
                height: Style.dp(28)
                radius: Style.dp(1)
                color: _edgeDrag.containsMouse || _edgeDrag.pressed ? Style.fgMuted : Style.line
            }
            MouseArea {
                id: _edgeDrag
                property string noAction: "Drags the list's width; it is kept with the window's choices."
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.SplitHCursor
                onPositionChanged: (mouse) => {
                    if (!pressed)
                        return
                    var x = mapToItem(_root, mouse.x, 0).x
                    _root.listWidth = Math.max(_root.minListWidth,
                        Math.min(x, _root.width - _root.findRoom - Style.dp(160)))
                }
                onReleased: _root._keepList()
                onDoubleClicked: {
                    _root.listWidth = _root.defaultListWidth
                    _root._keepList()
                }
            }
        }

        // The folded list: a small tab with a list icon and ▸; a click or a drag opens it.
        Rectangle {
            objectName: "traceListTab"
            visible: _root.listFolded
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: Style.dp(16)
            Layout.rightMargin: Style.dp(4)
            implicitWidth: Style.dp(26)
            implicitHeight: _tabColumn.implicitHeight + Style.dp(16)
            radius: Style.dp(4)
            color: _tabArea.containsMouse ? Style.bgRaised : Style.bgCard
            border.color: Style.line
            Column {
                id: _tabColumn
                anchors.centerIn: parent
                spacing: Style.dp(8)
                Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "☰"
                    color: Style.fg
                }
                Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "▸"
                    color: Style.fgMuted
                }
            }
            MouseArea {
                id: _tabArea
                property string actionId: "liveLog.trace.foldList"
                property real _from: 0
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                ToolTip.visible: containsMouse
                ToolTip.text: "Controls to trace (select to open, or drag)"
                onPressed: (mouse) => { _from = mouse.x }
                onPositionChanged: (mouse) => {
                    if (!pressed || mouse.x - _from < Style.dp(12))
                        return
                    _root.listWidth = Math.max(_root.minListWidth, mapToItem(_root, mouse.x, 0).x)
                    _root.listFolded = false
                }
                // A drag that opened the list hides the tab, which ends its press.
                onCanceled: _root._keepList()
                onReleased: _root._keepList()
                onClicked: _root.runAction("liveLog.trace.foldList", {checked: false})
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
                            // 0 a line; 1 a folded State block; 2 an opened one's first line.
                            required property int fold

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
                                    color: _line.fold > 0 ? Style.fgStrong : Style.fg
                                    font.family: Style.monoFont
                                    font.pixelSize: Style.dp(12)
                                    // The State block opens and closes on a click (01 S185 (1)).
                                    MouseArea {
                                        property string actionId: "liveLog.trace.foldState"
                                        anchors.fill: parent
                                        enabled: _line.fold > 0
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: _root.runAction("liveLog.trace.foldState", {line: _line.index})
                                    }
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
                                ? "Tracing is on. Use a selected control and its lines show here."
                                : "Select the controls to follow, then turn Tracing on."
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
                    // The one device count the state snapshot writes too (S149 (2), S185 (3)).
                    Label {
                        objectName: "traceStatusTicked"
                        textFormat: Text.StyledText
                        color: Style.fgMuted
                        text: _root.view.selectedText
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
