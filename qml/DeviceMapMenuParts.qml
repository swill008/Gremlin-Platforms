// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's menu pieces made from the command list: a row's star, a command row,
// the greyed-row reason, a submenu, a separator and a command key.
// Part of DialogDeviceMappingEditor.qml (_menuParts); names it uses are the editor's.

import QtQuick
import QtQuick.Controls

import Gremlin.Menus
import Gremlin.Style
import "rig_commands.js" as RigCommands

QtObject {
    readonly property Component starComp: Component {
        Text {
            id: _star
            property string cmdId: ""
            property var row: null
            readonly property bool on: _dmCommands.isFavourite(cmdId)
            objectName: "dmeStar_" + cmdId
            visible: _editorWin.favouritesReady && !!row
                && (_rowHover.hovered || row.highlighted || _starArea.containsMouse)
            anchors.right: parent ? parent.right : undefined
            anchors.rightMargin: Style.dp(8)
            anchors.verticalCenter: parent ? parent.verticalCenter : undefined
            text: on ? "★" : "☆"
            color: on ? Style.menuAccent : Style.menuHint
            font.pixelSize: Style.menuTextPx
            // Toggles the favourite; the row itself does not run.
            function toggle() { _dmCommands.toggleFavourite(cmdId) }
            // The row's hover (its own follows the platform's hover setting).
            HoverHandler {
                id: _rowHover
                parent: _star.row
            }
            MouseArea {
                property string actionId: "deviceMap.favourite.toggle"
                id: _starArea
                anchors.fill: parent
                anchors.margins: -Style.dp(4)
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: _editorWin.act("favourite.toggle", {command: _star.cmdId})
            }
        }
    }

    readonly property Component cmdItemComp: Component {
        ThemedMenuItem {
            property string cmdId: ""
            actionId: "deviceMap." + cmdId
            // Worked out again each time its menu opens (cmdRev goes up in
            // refreshCommandTexts): what the editor's state changes without
            // telling (a picture's shape, the stacking) is read fresh (07 S161).
            enabled: { _editorWin.cmdRev; return _dmCommands.cmdOk(cmdId) }
            // Greyed out: why, as its tooltip (07 S121); "" when there is no
            // reason to give.
            readonly property string whyText: {
                _editorWin.cmdRev
                if (enabled || !_editorWin.editing || typeof RigCommands.whyDisabled !== "function")
                    return ""
                var e = _editorWin._ed()
                return e ? String(RigCommands.whyDisabled(e, cmdId) || "") : ""
            }
            // On/off commands (Crop, ID Column) show a checkbox (07 S134).
            checkable: !!RigCommands.CHECKABLE[cmdId]
            checked: { _editorWin.cmdRev; var e = _editorWin._ed(); return checkable && RigCommands.checked(e, cmdId) }
            onTriggered: _dmCommands.runCmd(cmdId)
            Component.onCompleted: _dmCommands.addStar(this, cmdId)
        }
    }

    // A disabled row gets no hover of its own, so an item over the menu's list watches
    // the pointer and shows the reason of the greyed row under it.
    readonly property Component cmdWhyComp: Component {
        Item {
            objectName: "dmeCmdWhy"
            property var list: null
            anchors.fill: list
            z: 100
            HoverHandler { id: _whyHover }
            // The reason of the greyed row at (x, y) in this item, or "".
            function tipAt(x, y) {
                if (!list)
                    return ""
                var q = mapToItem(list.contentItem, x, y)
                var row = list.itemAt(q.x, q.y)
                return row && !row.enabled && row.whyText ? row.whyText : ""
            }
            readonly property string tipText: _whyHover.hovered
                ? tipAt(_whyHover.point.position.x, _whyHover.point.position.y) : ""
            ToolTip.visible: tipText.length > 0
            ToolTip.text: tipText
        }
    }

    readonly property Component cmdMenuComp: Component {
        ThemedMenu {
            compact: false
        }
    }

    readonly property Component cmdSepComp: Component {
        ThemedMenuSeparator {}
    }

    readonly property Component cmdKeyComp: Component {
        Shortcut {
            property string cmdId: ""
            property string actionId: "deviceMap." + cmdId
            property string cmdKey: ""
            enabled: _dmCommands.cmdKeyOk(cmdId, cmdKey)
            onActivated: _dmCommands.runCmd(cmdId)
            onActivatedAmbiguously: _dmCommands.runCmd(cmdId)
        }
    }
}
