// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's status line (07): the view's size, the plane being edited,
// the message, the module file, and the window's keys that live there. Part of
// DialogDeviceMappingEditor.qml (_statusLine); names it uses are the editor's.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

ToolBar {
    id: _statusLine
    Layout.fillWidth: true
    implicitHeight: Style.dp(20)
    topPadding: 0
    bottomPadding: 0
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Style.dp(6)
        anchors.rightMargin: Style.dp(6)
        spacing: Style.dp(10)
        Label {
            visible: true
            text: {
                var f = _cardLoader.item
                var raw = f ? Number(f.viewPct) : 1
                var pct = (raw === raw) ? Math.round(raw * 100) : 100
                return "View " + pct + "%"
            }
            color: Style.fg
            font.pixelSize: Style.dp(11)
        }
        Label {
            // 07 S117: the plane while editing; "Background hidden"
            // while the Background row's eye hides it.
            objectName: "dmePlaneStatus"
            visible: text.length > 0
            text: {
                var parts = []
                if (editing)
                    parts.push(_editorWin.bgMode ? "Background" : "Foreground")
                if (_editorWin.bgHidden && !_editorWin.bgMode)
                    parts.push("Background hidden")
                return parts.join(" · ")
            }
            color: _editorWin.bgMode ? Style.info : Style.fgMuted
            font.pixelSize: Style.dp(11)
        }
        Label {
            visible: {
                resTick
                var e = _ed()
                return editing && e && e.drawTool && e.drawTool.length
            }
            text: "Drag on empty space to draw. Hold Shift to lock the shape's proportions. Esc cancels."
            color: Style.warn
            font.pixelSize: Style.dp(11)
        }
        Label {
            id: _fileLabel
            visible: editing
            text: "Module file  " + _hw.path
            color: Style.fgMuted
            font.pixelSize: Style.dp(11)
            elide: Text.ElideMiddle
            Layout.fillWidth: true
            HoverHandler { id: _fileHover }
            ToolTip.visible: _fileHover.hovered && _fileLabel.truncated
            ToolTip.text: _hw.path
        }
        // What just happened (gripe 71): saved, exported, copied,
        // failed (red); an Undo link where the change can be taken back.
        Label {
            id: _statusMessage
            objectName: "dmeStatusMessage"
            visible: _editorWin.statusText.length > 0
            text: _editorWin.statusText
            color: _editorWin.statusFailed ? Style.dangerText : Style.fg
            font.pixelSize: Style.dp(11)
            elide: Text.ElideRight
            Layout.maximumWidth: _statusLine.width * 0.6
            HoverHandler { id: _statusHover }
            ToolTip.visible: _statusHover.hovered && _statusMessage.truncated
            ToolTip.text: _editorWin.statusText
        }
        Label {
            objectName: "dmeStatusUndo"
            visible: _editorWin.statusText.length > 0 && _editorWin.statusUndoText.length > 0
                     && _editorWin._statusUndo !== null
            text: _editorWin.statusUndoText
            font.underline: true
            font.pixelSize: Style.dp(11)
            color: Style.accent
            MouseArea {
                property string actionId: "deviceMap.status.undo"
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: _editorWin.act("status.undo")
            }
        }
        Shortcut {
            property string actionId: "deviceMap.edit.delete"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Delete"
            onActivated: _editorWin.act("edit.delete")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.delete"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Backspace"
            onActivated: _editorWin.act("edit.delete")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.undo"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+Z"
            onActivated: _editorWin.act("edit.undo")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.redo"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+Shift+Z"
            onActivated: _editorWin.act("edit.redo")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.redo"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+Y"
            onActivated: _editorWin.act("edit.redo")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.pasteImage"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+Shift+V"
            onActivated: _editorWin.act("edit.pasteImage")
        }
        Shortcut {
            property string actionId: "deviceMap.lock"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+L"
            onActivated: _editorWin.act("lock")
        }
        Shortcut {
            property string actionId: "deviceMap.unlockAll"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+Shift+L"
            onActivated: _editorWin.act("unlockAll")
        }
        Shortcut {
            property string actionId: "deviceMap.group"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+G"
            // As Group Selected: only when it would do something.
            onActivated: _editorWin.act("group")
        }
        Shortcut {
            property string actionId: "deviceMap.breakGroup"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+Shift+G"
            onActivated: _editorWin.act("breakGroup")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.duplicate"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+D"
            onActivated: _editorWin.act("edit.duplicate")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.cut"
            // Edit > Cut (07 S135).
            sequence: "Ctrl+X"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("edit.cut")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.copy"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+C"
            onActivated: _editorWin.act("edit.copy")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.paste"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+V"
            onActivated: _editorWin.act("edit.paste")
        }
        Shortcut {
            property string actionId: "deviceMap.shortcuts.open"
            enabled: _editorWin.keysHere
            sequence: "Ctrl+K"
            onActivated: _editorWin.act("shortcuts.open")
        }
        Shortcut {
            property string actionId: "deviceMap.layers.search"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+F"
            onActivated: _editorWin.act("layers.search")
        }
        Shortcut {
            property string actionId: "deviceMap.help.open"
            enabled: _editorWin.keysHere
            sequence: "F1"
            onActivated: _editorWin.act("help.open")
        }
        Shortcut {
            property string actionId: "deviceMap.mapping.save"
            enabled: _editorWin.keysHere && (editing)
            sequence: "Ctrl+S"
            onActivated: _editorWin.act("mapping.save")
        }
        Shortcut {
            property string actionId: "deviceMap.printExport.open"
            sequence: "Ctrl+P"
            enabled: _editorWin.keysHere && (_editorWin.targetName.length > 0)
            onActivated: _editorWin.act("printExport.open")
        }
        Shortcut {
            property string actionId: "deviceMap.plane.move"
            // Move to Background / Move to Foreground (07 S121).
            sequence: "Ctrl+Shift+B"
            enabled: _editorWin.keysHere && (editing)
            onActivated: _editorWin.act("plane.move")
        }
        Shortcut {
            property string actionId: "deviceMap.background.toggle"
            // Background mode in and out (07 S113).
            sequence: "Ctrl+B"
            enabled: _editorWin.keysHere && (editing)
            onActivated: _editorWin.act("background.toggle")
        }
        Shortcut {
            property string actionId: "deviceMap.background.done"
            // Esc leaves Background mode once nothing else is
            // going on (a selection, a drawing tool, a rename or
            // Set Print Area take Esc first, in the editor).
            sequence: "Esc"
            enabled: _editorWin.keysHere && (_editorWin.bgMode && _dmPlanes.escLeavesBackground())
            onActivated: _editorWin.act("background.done")
        }
        Shortcut {
            property string actionId: "deviceMap.view.zoomPage"
            enabled: _editorWin.keysHere
            sequence: "Ctrl+1"
            onActivated: _editorWin.act("view.zoomPage")
        }
        Shortcut {
            property string actionId: "deviceMap.view.zoomSelection"
            enabled: _editorWin.keysHere
            sequence: "Ctrl+2"
            onActivated: _editorWin.act("view.zoomSelection")
        }
        Shortcut {
            property string actionId: "deviceMap.view.reset"
            enabled: _editorWin.keysHere
            // As View > Reset View: in and out of Edit, and kept.
            sequence: "Ctrl+0"
            onActivated: _editorWin.act("view.reset")
        }
        // The menus' other keys (07 S133): each only while its menu
        // command can be used and nothing is being typed (keyOk).
        // Keys that need Shift for their sign also come as the
        // shifted sign, and a press both match runs it once.
        Shortcut {
            property string actionId: "deviceMap.mapping.edit"
            sequence: "Ctrl+E"
            enabled: _dmCommands.keyOk(canEnterEdit)
            onActivated: _editorWin.act("mapping.edit")
        }
        Shortcut {
            property string actionId: "deviceMap.history.open"
            sequence: "Ctrl+H"
            enabled: _dmCommands.keyOk(targetName.length > 0)
            onActivated: _editorWin.act("history.open")
        }
        Shortcut {
            property string actionId: "deviceMap.window.close"
            sequence: "Ctrl+W"
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("window.close")
        }
        Shortcut {
            property string actionId: "deviceMap.mapping.cancel"
            sequence: "Ctrl+Shift+W"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("mapping.cancel")
        }
        Shortcut {
            property string actionId: "deviceMap.template.save"
            sequence: "Ctrl+Shift+S"
            enabled: _dmCommands.keyOk(targetName.length > 0)
            onActivated: _editorWin.act("template.save")
        }
        Shortcut {
            property string actionId: "deviceMap.template.manage"
            sequence: "Ctrl+Shift+T"
            enabled: _dmCommands.keyOk(targetName.length > 0)
            onActivated: _editorWin.act("template.manage")
        }
        Shortcut {
            property string actionId: "deviceMap.view.fitImage"
            sequence: "Ctrl+3"
            enabled: _dmCommands.keyOk(editing && !fittedThisEdit)
            onActivated: _editorWin.act("view.fitImage")
        }
        Shortcut {
            property string actionId: "deviceMap.edit.selectAll"
            sequence: "Ctrl+A"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("edit.selectAll")
        }
        Shortcut {
            property string actionId: "deviceMap.layout.mirror"
            sequence: "Ctrl+M"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("layout.mirror")
        }
        Shortcut {
            property string actionId: "deviceMap.options.open"
            sequence: "Ctrl+,"
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("options.open")
        }
        Shortcut {
            property string actionId: "deviceMap.panel.chips"
            sequence: "F6"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("panel.chips")
        }
        Shortcut {
            property string actionId: "deviceMap.panel.layers"
            sequence: "F7"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("panel.layers")
        }
        Shortcut {
            property string actionId: "deviceMap.panel.properties"
            sequence: "F4"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("panel.properties")
        }
        Shortcut {
            property string actionId: "deviceMap.view.zoomIn"
            sequences: ["Ctrl+=", "Ctrl++"]
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("view.zoomIn")
            onActivatedAmbiguously: _editorWin.act("view.zoomIn")
        }
        Shortcut {
            property string actionId: "deviceMap.view.zoomOut"
            sequence: "Ctrl+-"
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("view.zoomOut")
        }
        Shortcut {
            property string actionId: "deviceMap.view.rulers"
            sequence: "Ctrl+R"
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("view.rulers")
        }
        Shortcut {
            property string actionId: "deviceMap.view.guides"
            sequence: "Ctrl+;"
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("view.guides")
        }
        Shortcut {
            property string actionId: "deviceMap.grid.show"
            sequence: "Ctrl+'"
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("grid.show")
        }
        Shortcut {
            property string actionId: "deviceMap.snap.grid"
            sequences: ["Ctrl+Shift+'", "Ctrl+\""]
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("snap.grid")
            onActivatedAmbiguously: _editorWin.act("snap.grid")
        }
        Shortcut {
            property string actionId: "deviceMap.snap.entities"
            sequences: ["Ctrl+Shift+;", "Ctrl+:"]
            enabled: _dmCommands.keyOk(true)
            onActivated: _editorWin.act("snap.entities")
            onActivatedAmbiguously: _editorWin.act("snap.entities")
        }
        Shortcut {
            property string actionId: "deviceMap.background.addImage"
            sequence: "Ctrl+I"
            enabled: _dmCommands.keyOk(editing)
            onActivated: _editorWin.act("background.addImage")
        }
        Item { Layout.fillWidth: true; visible: !editing }
    }
}
