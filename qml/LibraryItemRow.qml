// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style

// One row of the Action Library (16 S154, S161), used by the Action Library window's list and by
// the Binding Flow Editor's docked panel: a drag handle, the name (cut with "…" when too long and
// shown in full on hover, as 09 S91), the Simple or Advanced tag (a Plain action has none) and,
// when `showInfo`, the (i) button. Hovering shows the first sentence of what it does under the
// name. A click selects (the owner's `selectActionId`), a right-click asks for the item menu
// (`menuRequested`), a double-click is the owner's. The drag starts anywhere on the row
// (16 S202; the dots only show it can be dragged) and is the one system drag of every library row (LibraryRowDrag.qml, D-Q3 a), carrying
// `dragRow` (the row's key, name, kind and fits) under the program's own data type. A press that
// moves less than the drag threshold is a click.
Item {
    id: _row
    objectName: "libraryItemRow"

    // What the row shows.
    property string name: ""
    property string tag: ""
    property string tip: ""
    property bool selected: false
    // False draws it greyed (it can't be put in the profile now, 16 S94) and stops its drag.
    property bool usable: true
    property bool showInfo: false
    // The declared actions a click and the (i) button run (13 S127), given by the owner.
    property string selectActionId: ""
    property string infoActionId: ""
    // The drag (16 S202-S207): the row it carries (the owner's row JSON: key, name, kind, fits)
    // and whether it may start.
    property var dragRow: null
    property bool canDrag: usable
    readonly property bool dragging: _area.drag.active
    // The one mouse area over the whole row (the tests press it).
    readonly property alias area: _area

    signal clicked()
    signal doubleClicked()
    signal menuRequested(real x, real y)
    signal infoClicked()

    implicitHeight: Style.dp(26)

    Rectangle {
        anchors.fill: parent
        radius: Style.dp(3)
        color: _row.selected ? Style.bgSelected : (_area.containsMouse ? Style.bgHover : Style.clear)
    }

    // The drag mark: two columns of three dots (the whole row drags, not only these).
    Item {
        id: _handle
        objectName: "libraryItemHandle"
        x: Style.dp(4)
        width: Style.dp(12)
        height: parent.height
        opacity: _row.canDrag ? 1 : 0.4
        Grid {
            anchors.centerIn: parent
            columns: 2
            spacing: Style.dp(2)
            Repeater {
                model: 6
                Rectangle {
                    width: Style.dp(2)
                    height: Style.dp(2)
                    radius: width / 2
                    color: Style.fgMuted
                }
            }
        }
    }

    Label {
        id: _name
        objectName: "libraryItemName"
        // Read by the window.read of the control API (S116): the picked row.
        readonly property bool selected: _row.selected
        anchors.left: _handle.right
        anchors.leftMargin: Style.dp(6)
        anchors.verticalCenter: parent.verticalCenter
        // Up to the tag, the (i) button or the row's end.
        width: Math.min(implicitWidth, Math.max(0, (_tag.visible ? _tag.x : (_info.visible ? _info.x : _row.width))
                                               - x - Style.dp(6)))
        text: _row.name
        elide: Text.ElideRight
        font.pixelSize: Style.dp(12)
        color: _row.usable ? Style.fg : Style.fgDisabled
    }

    Label {
        id: _tag
        objectName: "libraryItemTag"
        visible: _row.tag.length > 0
        anchors.right: _info.visible ? _info.left : parent.right
        anchors.rightMargin: Style.dp(6)
        anchors.verticalCenter: parent.verticalCenter
        text: _row.tag
        font.pixelSize: Style.dp(10)
        color: Style.fgMuted
        leftPadding: Style.dp(5)
        rightPadding: Style.dp(5)
        background: Rectangle {
            radius: height / 2
            color: Style.clear
            border.color: Style.line
            border.width: 1
        }
    }

    // The whole row: a click selects, a right-click asks for the menu (the row is selected
    // first, 10 S43), a double-click is the owner's, and a press that moves past the threshold
    // starts the drag (16 S202), with the left button only.
    MouseArea {
        id: _area
        property string actionId: _row.selectActionId
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: _row.canDrag ? Qt.OpenHandCursor : Qt.ArrowCursor
        drag.target: _rowDrag.enabled && (pressedButtons & Qt.LeftButton) ? _rowDrag : null
        drag.threshold: Style.dp(6)
        onPressed: (mouse) => {
            if (_rowDrag.enabled && mouse.button === Qt.LeftButton)
                _rowDrag.grab()
        }
        onClicked: (mouse) => {
            _row.clicked()
            if (mouse.button === Qt.RightButton)
                _row.menuRequested(mouse.x, mouse.y)
        }
        onDoubleClicked: (mouse) => {
            if (mouse.button === Qt.LeftButton)
                _row.doubleClicked()
        }
        ToolTip.visible: containsMouse && !_row.dragging && _row.hoverText.length > 0
        ToolTip.text: _row.hoverText
    }

    // A cut name in full, then the first sentence of what it does.
    readonly property string hoverText: {
        var lines = []
        if (_name.truncated)
            lines.push(_row.name)
        if (_row.tip.length)
            lines.push(_row.tip)
        return lines.join("\n")
    }

    // The row's drag (16 S202, D-Q3 a): one system drag carrying the row; the drop reads it.
    LibraryRowDrag {
        id: _rowDrag
        row: _row.dragRow
        picture: _row
        active: _area.drag.active
        enabled: _row.canDrag
    }

    // (i): more about the item in the Action Library window (16 S161).
    ToolButton {
        id: _info
        objectName: "libraryItemInfo"
        actionId: _row.infoActionId
        visible: _row.showInfo
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: Style.dp(22)
        height: Style.dp(22)
        padding: 0
        text: "\u24D8"
        font.pixelSize: Style.dp(13)
        onClicked: _row.infoClicked()
    }
}
