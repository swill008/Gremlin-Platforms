// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Window

import Gremlin.Style

// One row of the Action Library (16 S154, S161), used by the Action Library window's list and by
// the Binding Flow Editor's docked panel: a drag handle, the name (cut with "…" when too long and
// shown in full on hover, as 09 S91), the Simple or Advanced tag (a Plain action has none) and,
// when `showInfo`, the (i) button. Hovering shows the first sentence of what it does under the
// name. A click selects (the owner's `selectActionId`), a right-click asks for the item menu
// (`menuRequested`), a double-click is the owner's. The drag starts at the handle only (16 S202)
// and is the panel's drag of today: an internal drag with `dragKey` whose dragged item carries
// `flowItem` (the row's key), drawn over `dragLayer` while it moves and dropped on release.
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
    // The drag (16 S202-S207): its key, the dragged row's key, whether it may start, and the item
    // the dragged copy is drawn on (the window's content by default).
    property string dragKey: "application/x-gremlin-flow-item"
    property string flowItem: ""
    property bool canDrag: usable
    property Item dragLayer: Window.window ? Window.window.contentItem : null
    readonly property bool dragging: _handleArea.drag.active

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

    // The drag handle: two columns of three dots.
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
    // first, 10 S43), a double-click is the owner's.
    MouseArea {
        id: _area
        property string actionId: _row.selectActionId
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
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

    // The dragged copy (Drag.Internal), as the panel's of stage 1.
    Item {
        id: _ghost
        property string flowItem: _row.flowItem
        z: 1000
        width: _row.width
        height: _row.height
        Drag.active: _handleArea.drag.active
        Drag.dragType: Drag.Internal
        Drag.keys: [_row.dragKey]
        Drag.hotSpot.x: Style.dp(12)
        Drag.hotSpot.y: height / 2
        Rectangle {
            anchors.fill: parent
            visible: _handleArea.drag.active
            radius: Style.dp(3)
            color: Style.bgRaised
            border.color: Style.accent
            opacity: 0.85
            Label {
                x: Style.dp(8)
                width: parent.width - Style.dp(16)
                anchors.verticalCenter: parent.verticalCenter
                text: _row.name
                elide: Text.ElideRight
                font.pixelSize: Style.dp(12)
                color: Style.fg
            }
        }
    }

    MouseArea {
        id: _handleArea
        property string noAction: "Only starts the drag; the drop runs its action."
        anchors.fill: _handle
        cursorShape: _row.canDrag ? Qt.OpenHandCursor : Qt.ArrowCursor
        drag.target: _row.canDrag ? _ghost : null
        drag.threshold: Style.dp(6)
        drag.onActiveChanged: {
            if (!drag.active || !_row.dragLayer)
                return
            var p = _ghost.mapToItem(_row.dragLayer, 0, 0)
            _ghost.parent = _row.dragLayer
            _ghost.x = p.x
            _ghost.y = p.y
        }
        onReleased: {
            if (_ghost.Drag.active)
                _ghost.Drag.drop()
            _putGhostBack()
        }
        onCanceled: _putGhostBack()
        function _putGhostBack() {
            _ghost.parent = _row
            _ghost.x = 0
            _ghost.y = 0
        }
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
