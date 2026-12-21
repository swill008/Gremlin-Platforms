// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The commands list of the Elite window (15 S15, S29, S31, S44-S46, S53): the Find row (Not bound, Open
// All, Close All), the column headings with their drag lines, the list with its group
// headings and command rows, and the bar that sets the list's height.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.
// cmdMenu and groupMenu are the window's CommandMenus; rows is the list's model (the window
// fills it), list the ListView and find the Find box (the window reads them).
// A group heading is a section.delegate: its handlers defer with Qt.callLater (Qt deletes it
// at once when the sections change; test/unit/test_section_delegate_guard.py).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    property var win: null
    property var cmdMenu: null
    property var groupMenu: null
    property alias rows: _rows
    property alias list: _list
    property alias find: _find
    visible: win._commandsTab
    Layout.fillWidth: true
    spacing: Style.dp(12)

    ListModel { id: _rows }

    RowLayout {
        visible: win._commandsTab
        Layout.fillWidth: true
        spacing: Style.dp(10)
        TextField {
            id: _find
            objectName: "eliteFind"
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(36)
            placeholderText: qsTr("Find a command, key or button…")
            onTextChanged: _rowsCode.rebuild()
        }
        CheckBox {
            objectName: "eliteNotBound"
            text: qsTr("Not bound") + (win._unboundCounts[win.area] !== undefined
                ? "  " + win._unboundCounts[win.area] : "")
            actionId: "plugin.eliteDangerous.filter.notBound"
            checked: win._notBound
            onToggled: win.act("filter.notBound", { value: checked })
        }
        Button {
            objectName: "eliteOpenAll"
            actionId: "plugin.eliteDangerous.groups.openAll"
            text: qsTr("Open All")
            onClicked: win.act("groups.openAll")
        }
        Button {
            objectName: "eliteCloseAll"
            actionId: "plugin.eliteDangerous.groups.closeAll"
            text: qsTr("Close All")
            onClicked: win.act("groups.closeAll")
        }
    }
    Rectangle {
        id: _listFrame
        visible: win._commandsTab
        Layout.fillWidth: true
        Layout.preferredHeight: win._listHeight
        color: Style.bgWell
        border.color: Style.line
        radius: Style.dp(4)
        clip: true

        // The column headings: the line between two of them is dragged to
        // change a column, double-clicked to set it back (S45).
        Rectangle {
            id: _colHead
            objectName: "eliteColumnHeader"
            x: 1
            y: 1
            width: parent.width - 2
            height: Style.dp(30)
            color: Style.bgCard
            z: 2
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: Style.line
            }
            Label {
                x: win._colX0; width: win._colName
                anchors.verticalCenter: parent.verticalCenter
                elide: Text.ElideRight; color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                text: qsTr("Command")
            }
            Label {
                x: win._xKb; width: win._colKb
                anchors.verticalCenter: parent.verticalCenter
                elide: Text.ElideRight; color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                text: qsTr("Keyboard")
            }
            Label {
                x: win._xCtl; width: win._colCtl
                anchors.verticalCenter: parent.verticalCenter
                elide: Text.ElideRight; color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                text: qsTr("Controller")
            }
            Repeater {
                model: 3
                delegate: MouseArea {
                    id: _edge
                    required property int index
                    objectName: "eliteColumnEdge"
                    property string noAction: "Dragged with the mouse; the width is kept"
                    property real _startX: 0
                    property real _startW: 0
                    readonly property real _w: index === 0 ? win._colName
                        : index === 1 ? win._colKb : win._colCtl
                    x: (index === 0 ? win._xKb : index === 1 ? win._xCtl : win._xTail)
                        - win._colGap / 2 - width / 2
                    width: Style.dp(10)
                    height: parent.height
                    cursorShape: Qt.SplitHCursor
                    preventStealing: true
                    onPressed: function (m) {
                        _startX = mapToGlobal(m.x, m.y).x
                        _startW = _w
                    }
                    onPositionChanged: function (m) {
                        if (pressed)
                            _rowsCode.setColumn(index, _startW + mapToGlobal(m.x, m.y).x - _startX, false)
                    }
                    onReleased: _rowsCode.setColumn(index, win._colOver[index], true)
                    onDoubleClicked: _rowsCode.setColumn(index, 0, true)
                    Rectangle {
                        anchors.centerIn: parent
                        width: 1
                        height: parent.height - Style.dp(10)
                        color: _edge.containsMouse || _edge.pressed ? Style.accent : Style.line
                    }
                    hoverEnabled: true
                }
            }
        }

        ListView {
            id: _list
            objectName: "eliteCommandList"
            anchors.fill: parent
            anchors.margins: 1
            anchors.topMargin: _colHead.height + 1
            model: _rows
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ListWheel { target: _list }  // S44
            ScrollBar.vertical: ScrollBar {}
            section.property: "group"
            section.criteria: ViewSection.FullString
            section.labelPositioning: ViewSection.InlineLabels
                | ViewSection.CurrentLabelAtStart

            section.delegate: Rectangle {
                id: _head
                required property string section
                readonly property var info: win._groupInfo[section] || ({})
                width: _list.width
                height: Style.dp(44)
                color: Style.bgCard
                activeFocusOnTab: true
                Keys.onSpacePressed: Qt.callLater(_rowsCode.toggleGroup, section)
                Keys.onReturnPressed: Qt.callLater(_rowsCode.toggleGroup, section)
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: Style.line
                }
                Item {
                    anchors.fill: parent
                    Label {
                        x: Style.dp(12)
                        anchors.verticalCenter: parent.verticalCenter
                        text: _head.info.open ? "▾" : "▸"
                        color: Style.fgMuted
                    }
                    Label {
                        x: win._colX0
                        width: win._colName + win._colKb + win._colCtl + 2 * win._colGap
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        font.bold: true
                        color: Style.fgStrong
                        text: _head.section
                    }
                    Label {
                        x: win._xTail
                        width: win._colTail
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        color: _head.info.toDo ? Style.warn : Style.fgMuted
                        font.pixelSize: Style.dp(12)
                        text: _head.info.summary || ""
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    objectName: "eliteGroupHeader"
                    property string actionId: "plugin.eliteDangerous.group.toggle"
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: function (mouse) {
                        if (mouse.button === Qt.RightButton) {
                            win._menuGroup = _head.section
                            groupMenu.command = null
                            groupMenu.heading = true
                            groupMenu.canAcceptGroup = !!(win._groupInfo[_head.section]
                                                           && win._groupInfo[_head.section].unbound > 0)
                            groupMenu.openAt(_head, mouse.x, mouse.y)
                        } else {
                            Qt.callLater(function (g) { win.act("group.toggle", { row: g }) }, _head.section)
                        }
                    }
                }
                Rectangle {
                    visible: _head.activeFocus
                    anchors.fill: parent
                    color: Style.clear
                    border.color: Style.accent
                }
            }

            delegate: Item {
                id: _rowItem
                required property string kind
                required property string cmdId
                required property string json
                required property string group
                readonly property var cmd: kind === "cmd" ? win._parseOr(json, null) : null
                readonly property bool picked: !!cmd && !!win._sel
                    && win._sel.id === cmd.id
                readonly property bool mapped: !!cmd && cmd.offer !== "none"
                    && !!_rowsCode._linkedIds()[cmd.id]
                visible: kind === "cmd"
                width: _list.width
                height: kind === "cmd" ? Style.dp(48) : 0

                Rectangle {
                    anchors.fill: parent
                    color: _rowItem.picked ? Style.bgSelected : Style.clear
                }
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: Style.line
                }
                Item {
                    anchors.fill: parent
                    Label {
                        x: win._colX0
                        width: win._colName
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        font.bold: true
                        color: Style.fgStrong
                        text: _rowItem.cmd ? _rowItem.cmd.name : ""
                    }
                    Label {
                        x: win._xKb
                        width: win._colKb
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        color: Style.fgMuted
                        text: _rowItem.cmd ? _rowsCode.cell(_rowItem.cmd, "keyboard") : ""
                        ToolTip.visible: _kbHover.hovered && truncated
                        ToolTip.text: text
                        HoverHandler { id: _kbHover }
                    }
                    Label {
                        x: win._xCtl
                        width: win._colCtl
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        color: Style.fgMuted
                        text: _rowItem.cmd ? _rowsCode.cell(_rowItem.cmd, "controller") : ""
                        ToolTip.visible: _ctlHover.hovered && truncated
                        ToolTip.text: text
                        HoverHandler { id: _ctlHover }
                    }
                    RowLayout {
                        // Placed by column, so it can never squeeze the name.
                        x: win._xTail
                        width: win._colTail
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Style.dp(6)
                        StatePill {
                            visible: _rowItem.mapped
                            text: qsTr("Mapped")
                            tone: "ok"
                        }
                        StatePill {
                            visible: !!_rowItem.cmd && _rowItem.cmd.offer === "none"
                            text: qsTr("Not offered")
                            tone: "muted"
                        }
                        HelpMark {
                            noAction: "Only shows its help text; nothing to run"
                            visible: !!_rowItem.cmd && _rowItem.cmd.offer === "none"
                                && !!_rowItem.cmd.reason
                            text: _rowItem.cmd ? (_rowItem.cmd.reason || "") : ""
                        }
                        Item { Layout.fillWidth: true }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    objectName: "eliteCommandRow"
                    property string actionId: "plugin.eliteDangerous.command.select"
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: function (mouse) {
                        win.act("command.select", { row: _rowItem.cmd ? _rowItem.cmd.name : "" })
                        if (mouse.button === Qt.RightButton) {
                            win._menuCmd = _rowItem.cmd
                            win._menuGroup = _rowItem.group
                            cmdMenu.command = _rowItem.cmd
                            cmdMenu.mapped = _rowItem.mapped
                            cmdMenu.heading = false
                            cmdMenu.canUndo = win._lastUndo !== "" || plugin.canUndo
                            cmdMenu.canAcceptUnbound = _rowsCode._isUnbound(_rowItem.cmd)
                            cmdMenu.openAt(_rowItem, mouse.x, mouse.y)
                        }
                    }
                }
            }
        }

        // A sibling of the list, not its child: inside the ListView it would sit
        // in the content item and be clipped at the list's top edge.
        EmptyState {
            anchors.centerIn: parent
            width: parent.width - Style.dp(40)
            visible: _rows.count === 0 && !win._working
            text: _find.text.length
                ? qsTr("No command matches.")
                : win._notBound && !win._bindingsMissing
                ? qsTr("Every command here has something bound.")
                : win._bindingsMissing ? qsTr("Bindings Not Found")
                : qsTr("No commands found for this area. Check Elite's Bindings folder below.")
        }
    }
    // S46: drag this bar to make the list taller or shorter; double-click sets it back.
    MouseArea {
        id: _sizeBar
        visible: win._commandsTab
        objectName: "eliteListResize"
        property string noAction: "Dragged with the mouse; the height is kept"
        property real _startY: 0
        property real _startH: 0
        Layout.fillWidth: true
        Layout.preferredHeight: Style.dp(14)
        hoverEnabled: true
        cursorShape: Qt.SplitVCursor
        preventStealing: true  // else the page's own flick takes the drag
        onPressed: function (m) {
            _startY = mapToGlobal(m.x, m.y).y
            _startH = _listFrame.height
        }
        onPositionChanged: function (m) {
            if (pressed) _rowsCode.setListHeight(_startH + mapToGlobal(m.x, m.y).y - _startY, false)
        }
        onReleased: _rowsCode.setListHeight(win._listOver, true)
        onDoubleClicked: _rowsCode.setListHeight(0, true)
        Rectangle {
            anchors.centerIn: parent
            width: Style.dp(60)
            height: Style.dp(4)
            radius: height / 2
            color: _sizeBar.containsMouse || _sizeBar.pressed ? Style.accent : Style.line
        }
    }
}
