// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI
import Gremlin.Menus

// The Device Library's status bar (S4): busy spinner, status text, the last change with
// Undo / Redo, and the library folder.
Rectangle {
    required property var _lib
    Layout.fillWidth: true
    implicitHeight: Style.dp(28)
    color: Style.bgWell
    Rectangle { width: parent.width; height: 1; color: Style.line }
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Style.dp(12)
        anchors.rightMargin: Style.dp(12)
        spacing: Style.dp(12)
        BusyIndicator {
            visible: _lib.busy
            running: visible
            Layout.preferredWidth: Style.dp(18)
            Layout.preferredHeight: Style.dp(18)
        }
        Label {
            id: _libStatus
            objectName: "libraryStatus"
            text: (_lib.busy ? "Working…     " : "") + (_lib.lib ? _lib.lib.statusText : "")
            font.pixelSize: Style.dp(12)
            color: Style.fgSoft
            // Shows in full (devices, configurations, size): the Undo/Redo
            // bar and the folder path give way first. Only in a narrow window
            // does it shorten (to 55% of the row at least).
            elide: Text.ElideRight
            Layout.fillWidth: false
            Layout.maximumWidth: Math.max(0, _lib.width - Style.dp(48))
        }
        // S53a: the last change, or what was just undone, with the
        // shared Undo / Redo pair (01 S143).
        UndoBar {
            id: _lastChange
            objectName: "libraryLastChange"
            // Gives way first: only what the status leaves (the folder path
            // then takes nothing and shortens to nothing).
            Layout.maximumWidth: Math.max(0, Math.min(_lib.width / 3,
                _lib.width - Style.dp(24) - Style.dp(40) - _libStatus.implicitWidth))
            Layout.minimumWidth: 0
            // Wide only for its text: else the two buttons were spread apart.
            Layout.fillWidth: lastChange.length > 0 || undone.length > 0
            canUndo: _lib.free && _lib.undoText.length > 0
            canRedo: _lib.free && _lib.redoText.length > 0
            undoTip: _lib.undoTitle
            redoTip: _lib.redoTitle
            lastChange: _lib.undoTitle.length ? "Last change: " + _lib.undoTitle : ""
            undone: _lib.justUndid && _lib.redoTitle.length ? "Undone: " + _lib.redoTitle : ""
            undoActionId: "library.undo"
            redoActionId: "library.redo"
            onUndo: _lib.act("library.undo")
            onRedo: _lib.act("library.redo")
        }
        // Takes what the status and the last change leave, to the right edge,
        // and shortens its front when that is less than the folder's text.
        Label {
            objectName: "libraryFolderText"
            // No room for it beside Undo and Redo in a very small window.
            visible: _lib.width >= Style.dp(700)
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            horizontalAlignment: Text.AlignRight
            elide: Text.ElideLeft
            text: _lib.lib && _lib.lib.folderText.length ? "Library folder: " + _lib.lib.folderText : ""
            font.pixelSize: Style.dp(12)
            color: Style.fgMuted
        }
    }
}
