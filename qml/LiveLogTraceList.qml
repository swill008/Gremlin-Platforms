// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI

// The Trace tab's list, CONTROLS TO TRACE (01 S146): the devices (those not plugged in
// greyed with a chip), the rows with their short names and notes as tool tips, the
// scroll bar in its own lane (09 S195), the OSC area and the note. Each row declares its
// key and name (TraceView's rowKey and rowName roles); a click passes the key (13 S124).
// Part of LiveLogTrace.qml, which owns the width, the drag edge and the fold.
Rectangle {
    id: _panel

    required property TraceView view
    required property OscTestMode oscTest
    // Runs one of the Live Log window's declared actions (LiveLogTrace's runAction).
    property var runAction: function(id, args) {}

    color: Style.bgCard
    border.color: Style.line
    radius: Style.dp(3)

    // A checkbox: 0 off, 1 partly (some of a device's controls), 2 on.
    component Tick: Rectangle {
        id: _tick

        property int tickState: 0
        property bool dim: false
        signal clicked()

        implicitWidth: Style.dp(15)
        implicitHeight: Style.dp(15)
        radius: Style.dp(3)
        opacity: dim ? 0.7 : 1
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
            property string noAction: "Only raises the checkbox's clicked signal; the row's handler runs liveLog.trace.select."
            anchors.fill: parent
            anchors.margins: -Style.dp(3)
            cursorShape: Qt.PointingHandCursor
            onClicked: _tick.clicked()
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(1)
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: Style.dp(8)
            Label {
                Layout.fillWidth: true
                text: "CONTROLS TO TRACE"
                color: Style.fgMuted
                font.pixelSize: Style.dp(11)
            }
            // Folds the list away to its tab on the trace view's edge.
            Button {
                objectName: "traceListFold"
                actionId: "liveLog.trace.foldList"
                text: "◂"
                flat: true
                padding: Style.dp(2)
                implicitWidth: Style.dp(22)
                implicitHeight: Style.dp(20)
                ToolTip.visible: hovered
                ToolTip.text: "Fold the list away"
                onClicked: _panel.runAction("liveLog.trace.foldList", {checked: true})
            }
        }

        // The rows and, in its own lane beside them, the scroll bar.
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            ListView {
                id: _tree
                objectName: "traceTree"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: _panel.view.tree
                ScrollBar.vertical: _treeBar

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
                    required property string rowKey
                    required property string rowName
                    required property string tip
                    required property bool unplugged
                    required property bool expandable

                    readonly property bool heading: rowKind === "device" || rowKind === "osc"
                        || rowKind === "response" || rowKind === "memory"
                        || rowKind === "qt-categories"
                    // What a click on the checkbox asks: a cleared row is selected and a
                    // selected one cleared; a partly selected row is selected all, except one
                    // that isn't plugged in, which can't be traced and whose note asks you to
                    // clear it, so it is cleared.
                    readonly property bool clickSelects: check === 0
                        || (check === 1 && !unplugged)

                    width: ListView.view.width
                    implicitHeight: rowKind === "sep" ? Style.dp(9)
                        : rowKind === "header" ? Style.dp(24)
                        : Style.dp(26)
                    objectName: "traceRow_" + rowKind + "_" + rowText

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
                        anchors.rightMargin: Style.dp(6)
                        spacing: Style.dp(7)

                        // A device opens to its controls.
                        Label {
                            visible: _row.rowKind === "device"
                            Layout.preferredWidth: Style.dp(12)
                            text: !_row.expandable ? "" : (_row.expanded ? "▾" : "▸")
                            color: Style.fgMuted
                            MouseArea {
                                property string actionId: "liveLog.trace.toggleOpen"
                                anchors.fill: parent
                                anchors.margins: -Style.dp(4)
                                enabled: _row.expandable
                                cursorShape: Qt.PointingHandCursor
                                onClicked: _panel.runAction("liveLog.trace.toggleOpen", {row: _row.rowKey})
                            }
                        }
                        Tick {
                            objectName: "traceTick_" + _row.rowKind + "_" + _row.rowText
                            property string actionId: "liveLog.trace.select"
                            tickState: _row.check
                            dim: _row.unplugged
                            onClicked: _panel.runAction("liveLog.trace.select",
                                {row: _row.rowKey, checked: _row.clickSelects})
                        }
                        Label {
                            id: _name
                            Layout.fillWidth: true
                            Layout.minimumWidth: Style.dp(40)
                            text: _row.rowText
                            elide: Text.ElideRight
                            font.bold: _row.heading
                            font.pixelSize: _row.rowKind === "oos" ? Style.dp(12) : Style.fontSize
                            color: _row.unplugged ? Style.fgDisabled
                                : _row.heading ? Style.fgStrong : Style.fg
                            HoverHandler { id: _rowHover }
                            // The row's notes, or the whole name when it is cut.
                            ToolTip.visible: _rowHover.hovered && ToolTip.text.length > 0
                            ToolTip.text: _row.tip.length > 0 ? _row.tip
                                : _name.truncated ? _row.rowText : ""
                            MouseArea {
                                property string actionId: "liveLog.trace.toggleOpen"
                                anchors.fill: parent
                                enabled: _row.rowKind === "device" && _row.expandable
                                onClicked: _panel.runAction("liveLog.trace.toggleOpen", {row: _row.rowKey})
                            }
                        }
                        // "Not connected" beside a device that isn't (its tip says when it
                        // was last seen).
                        Rectangle {
                            objectName: "traceUnpluggedChip"
                            visible: _row.unplugged && _row.rowKind === "device"
                            implicitWidth: _chipText.implicitWidth + Style.dp(12)
                            implicitHeight: _chipText.implicitHeight + Style.dp(2)
                            radius: Style.dp(8)
                            color: Style.noteFill
                            border.color: Style.noteLine
                            Label {
                                id: _chipText
                                anchors.centerIn: parent
                                text: "Not connected"
                                color: Style.noteText
                                font.pixelSize: Style.dp(11)
                            }
                            HoverHandler { id: _chipHover }
                            ToolTip.visible: _chipHover.hovered
                            ToolTip.text: _row.tip
                        }
                        Label {
                            visible: text.length > 0
                            text: _row.rowKind === "control" ? _row.target : _row.countText
                            color: _row.rowKind === "control" || _row.unplugged
                                ? Style.fgDisabled : Style.fgMuted
                            font.family: _row.rowKind === "control" ? Style.monoFont : Style.uiFont
                            font.pixelSize: Style.dp(11)
                        }
                    }
                }
            }

            // The scroll bar's own lane: the rows never sit under it (01 S146 (4)).
            ScrollBar {
                id: _treeBar
                objectName: "traceTreeBar"
                Layout.fillHeight: true
                orientation: Qt.Vertical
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
                checked: _panel.oscTest.on
                onToggled: _panel.runAction("liveLog.trace.oscTestMode", {checked: checked})
                ToolTip.visible: hovered
                ToolTip.text: "Listens only on 127.0.0.1 so you can check OSC inside "
                    + "this PC. It's off each time the program starts."
            }
            Label {
                objectName: "traceOscTestStatus"
                visible: _panel.oscTest.on && _panel.oscTest.statusText.length > 0
                Layout.fillWidth: true
                text: _panel.oscTest.statusText
                color: Style.warn
                wrapMode: Text.WordWrap
                font.pixelSize: Style.dp(11)
            }
            Button {
                objectName: "traceOscSendTest"
                actionId: "liveLog.trace.oscSendTest"
                visible: _panel.oscTest.on
                text: qsTr("Send test message")
                enabled: !_panel.oscTest.busy
                onClicked: _panel.runAction("liveLog.trace.oscSendTest", {})
            }
            Label {
                objectName: "traceOscTestResult"
                visible: _panel.oscTest.on && _panel.oscTest.resultText.length > 0
                Layout.fillWidth: true
                text: _panel.oscTest.resultText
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
            text: "The program remembers your selections. Tracing starts off each time the program "
                + "starts unless Keep tracing on after a restart is selected. Every trace also records devices being plugged in or unplugged, "
                + "the profile starting and stopping, and HidHide changes. OSC is followed only for the OSC areas that are selected."
        }
    }
}
