// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.Menus

// The Device Library window's menu bar (File, Edit, Device, View, Settings, Help).
// Every item runs one of the window's own actions (owner _lib._actions).
ThemedMenuBar {
    required property var _lib
    id: _menuBar
    Layout.fillWidth: true
    ThemedMenu {
        id: _fileMenu
        title: "File"
        ThemedMenuItem { actionId: "library.import"; owner: _lib._actions }
        ThemedMenuItem { actionId: "library.export"; owner: _lib._actions }
        ThemedMenuItem { actionId: "library.openFolder"; owner: _lib._actions }
        ThemedMenuSeparator {}
        ThemedMenuItem { actionId: "library.close"; owner: _lib._actions }
    }
    ThemedMenu {
        id: _editMenu
        title: "Edit"
        // D-10-STATUS-LAST: plain Undo / Redo, the change in the tooltip.
        ThemedMenuItem {
            id: _undoItem
            objectName: "libraryUndoItem"
            actionId: "library.undo"; owner: _lib._actions
            hint: "Ctrl+Z"
            shown: _lib.undoText.length > 0
            ToolTip.visible: hovered && _lib.undoTitle.length > 0
            ToolTip.text: _lib.undoTitle
        }
        ThemedMenuItem {
            id: _redoItem
            objectName: "libraryRedoItem"
            actionId: "library.redo"; owner: _lib._actions
            hint: "Ctrl+Y"
            shown: _lib.redoText.length > 0
            ToolTip.visible: hovered && _lib.redoTitle.length > 0
            ToolTip.text: _lib.redoTitle
        }
        ThemedMenuSeparator {}
        ThemedMenuItem { actionId: "library.rename"; owner: _lib._actions; hint: "F2" }
        ThemedMenuItem { actionId: "library.delete"; owner: _lib._actions; danger: true }
        ThemedMenuSeparator {}
        ThemedMenuItem { actionId: "library.tidy"; owner: _lib._actions }
    }
    ThemedMenu {
        id: _deviceMenu
        title: "Device"
        ThemedMenuItem { actionId: "library.save"; owner: _lib._actions }
        ThemedMenuItem { actionId: "library.makeActive"; owner: _lib._actions }
        ThemedMenuItem { actionId: "library.editBindings"; owner: _lib._actions }
        ThemedMenuSeparator {}
        ThemedMenuItem { actionId: "library.copy"; owner: _lib._actions }
        ThemedMenuItem { actionId: "library.swap"; owner: _lib._actions }
        ThemedMenuItem { actionId: "library.output"; owner: _lib._actions }
    }
    ThemedMenu {
        id: _viewMenu
        title: "View"
        Repeater {
            model: ["connected", "notConnected", "deleted"]
            delegate: ThemedMenuItem {
                required property string modelData
                actionId: "library.filter." + modelData; owner: _lib._actions
            }
        }
        ThemedMenuSeparator {}
        ThemedMenuItem { actionId: "library.expandAll"; owner: _lib._actions }
        ThemedMenuItem { actionId: "library.collapseAll"; owner: _lib._actions }
        ThemedMenuSeparator {}
        ThemedMenuItem { actionId: "library.search"; owner: _lib._actions; hint: "Ctrl+F" }
    }
    ThemedMenu {
        id: _settingsMenu
        title: "Settings"
        ThemedMenuItem { actionId: "library.settings"; owner: _lib._actions }
    }
    ThemedMenu {
        id: _helpMenu
        title: "Help"
        ThemedMenuItem { actionId: "library.help"; owner: _lib._actions; hint: "F1" }
    }
}
