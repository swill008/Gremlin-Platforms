// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's menu bar (07 S133-S135): File, Edit, View, Insert, Arrange,
// Leader, Format and Help. Part of DialogDeviceMappingEditor.qml (_menuBar); the window
// fills the Device list and the command menus. Names it uses are the editor's.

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

ThemedMenuBar {
    id: _menuBar
    // For the editor: its own code reaches these by these names.
    property alias menuFile: _fileMenu
    property alias menuDevice: _deviceMenu
    property alias menuEdit: _editMenu
    property alias menuView: _viewMenu
    property alias menuInsert: _insertMenu
    property alias menuArrange: _arrangeMenu
    property alias menuLeader: _leaderMenu
    property alias menuFormat: _formatMenu
    property alias menuHelp: _helpMenu
    Layout.fillWidth: true
    ThemedMenu {
        id: _fileMenu
        objectName: "dmeMenuFile"
        title: "File"
        // The lists in it are filled before ThemedMenu hides what
        // cannot be used and sizes itself.
        beforeShow: function() {
            _editorWin.savedLayouts = _hw.savedLayouts(_editorWin.targetName)
            _editorWin.refreshTemplates()
        }
        ThemedMenuItem {
            actionId: "deviceMap.mapping.edit"
            text: "Edit Mapping"
            hint: "Ctrl+E"
            enabled: _editorWin.canEnterEdit
            onTriggered: _editorWin.act("mapping.edit")
        }
        ThemedMenuItem {
            actionId: "deviceMap.mapping.save"; text: "Save"; hint: "Ctrl+S"; enabled: _editorWin.editing; onTriggered: _editorWin.act("mapping.save")}
        ThemedMenuItem {
            actionId: "deviceMap.mapping.cancel"; text: "Cancel"; hint: "Ctrl+Shift+W"; enabled: _editorWin.editing; onTriggered: _editorWin.act("mapping.cancel")}
        // This map's saved versions.
        ThemedMenuItem {
            actionId: "deviceMap.history.open"
            text: "History"
            hint: "Ctrl+H"
            enabled: _editorWin.targetName.length > 0
            onTriggered: _editorWin.act("history.open")
        }
        ThemedMenuSeparator {}
        ThemedMenu {
            id: _deviceMenu
            title: "Device"
        }
        ThemedMenuSeparator {}
        ThemedMenu {
            title: "Templates"
            enabled: _editorWin.targetName.length > 0
            beforeShow: _editorWin.refreshTemplates
            ThemedMenuItem {
                actionId: "deviceMap.template.save"
                text: "Save Layout as Template…"
                hint: "Ctrl+Shift+S"
                enabled: (_editorWin.layoutNow() || []).length > 0
                onTriggered: _editorWin.act("template.save")
            }
            ThemedMenu {
                id: _applyTemplateMenu
                title: "Apply Template"
                enabled: _editorWin.templateList.length > 0
                Instantiator {
                    model: _editorWin.templateList
                    delegate: ThemedMenuItem {
                        required property var modelData
                        text: modelData.name + "…"
                        actionId: "deviceMap.template.apply"
                        onTriggered: _editorWin.act("template.apply", { row: modelData.name })
                    }
                    onObjectAdded: (index, object) => _applyTemplateMenu.insertItem(index, object)
                    onObjectRemoved: (index, object) => _applyTemplateMenu.removeItem(object)
                }
            }
            ThemedMenuItem {
                actionId: "deviceMap.template.manage"
                text: "Manage Templates…"
                hint: "Ctrl+Shift+T"
                onTriggered: _editorWin.act("template.manage")
            }
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.printExport.open"
            text: "Print & Export…"
            hint: "Ctrl+P"
            enabled: _editorWin.targetName.length > 0
            onTriggered: _editorWin.act("printExport.open")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.window.close"
            text: "Close"
            hint: "Ctrl+W"
            onTriggered: _editorWin.act("window.close")
        }
    }
    ThemedMenu {
        id: _editMenu
        objectName: "dmeMenuEdit"
        title: "Edit"
        // What cannot be used now is greyed, not left out (07 S135).
        compact: false
        // The devices with a device map, for Copy Device Map from Device.
        beforeShow: function() {
            _editorWin.savedLayouts = _hw.savedLayouts(_editorWin.targetName)
        }
        ThemedMenuItem {
            actionId: "deviceMap.edit.undo"
            text: "Undo"
            hint: "Ctrl+Z"
            // Only while editing: the history is of edits.
            enabled: { var e = _ed(); return editing && e ? e.canUndo : false }
            onTriggered: _editorWin.act("edit.undo")
        }
        ThemedMenuItem {
            actionId: "deviceMap.edit.redo"
            text: "Redo"
            hint: "Ctrl+Y"
            enabled: { var e = _ed(); return editing && e ? e.canRedo : false }
            onTriggered: _editorWin.act("edit.redo")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.edit.cut"
            objectName: "dmeCut"
            text: "Cut"
            hint: "Ctrl+X"
            enabled: { var e = _ed(); return editing && !!e && e.selectedId !== "" }
            onTriggered: _editorWin.act("edit.cut")
            Component.onCompleted: _dmCommands.addStar(this, "edit.cut")
        }
        ThemedMenuItem {
            actionId: "deviceMap.edit.copy"
            text: "Copy"
            hint: "Ctrl+C"
            enabled: { var e = _ed(); return !!e && e.selectedId !== "" }
            onTriggered: _editorWin.act("edit.copy")
            Component.onCompleted: _dmCommands.addStar(this, "edit.copy")
        }
        ThemedMenuItem {
            actionId: "deviceMap.edit.paste"
            text: "Paste"
            hint: "Ctrl+V"
            enabled: { var e = _ed(); return !!e && !!e.copiedNodes && e.copiedNodes.length > 0 }
            onTriggered: _editorWin.act("edit.paste")
            Component.onCompleted: _dmCommands.addStar(this, "edit.paste")
        }
        ThemedMenuItem {
            actionId: "deviceMap.edit.pasteImage"
            text: "Paste Image"
            hint: "Ctrl+Shift+V"
            enabled: editing && _hw.clipboardHasImage
            onTriggered: _editorWin.act("edit.pasteImage")
        }
        ThemedMenuItem {
            actionId: "deviceMap.edit.duplicate"
            text: "Duplicate"
            hint: "Ctrl+D"
            enabled: { var e = _ed(); return !!e && e.selectedId !== "" }
            onTriggered: _editorWin.act("edit.duplicate")
            Component.onCompleted: _dmCommands.addStar(this, "edit.duplicate")
        }
        ThemedMenuItem {
            actionId: "deviceMap.edit.delete"
            text: "Delete"
            hint: "Delete"
            enabled: { var e = _ed(); return editing && !!e && e.selectedId !== "" }
            onTriggered: _editorWin.act("edit.delete")
            Component.onCompleted: _dmCommands.addStar(this, "edit.delete")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.edit.selectAll"
            text: "Select All"
            hint: "Ctrl+A"
            enabled: editing
            onTriggered: _editorWin.act("edit.selectAll")
            Component.onCompleted: _dmCommands.addStar(this, "edit.selectAll")
        }
        ThemedMenuSeparator {}
        ThemedMenu {
            id: _bgMenu
            objectName: "dmeMenuBackground"
            title: "Background"
            // Edit › Background › (user 2026-10-11: moved into Edit); everything
            // in it needs editing (07 S39).
            enabled: editing
            ThemedMenuItem {
                actionId: "deviceMap.background.edit"
                objectName: "dmeEditBackground"
                text: "Edit Background"
                hint: "Ctrl+B"
                enabled: editing && !_editorWin.bgMode
                onTriggered: _editorWin.act("background.edit")
            }
            ThemedMenuSeparator {}
            ThemedMenuItem {
                actionId: "deviceMap.background.addImage"
                objectName: "dmeAddBgPicture"
                text: "Add Background Image…"
                hint: "Ctrl+I"
                enabled: editing
                onTriggered: _editorWin.act("background.addImage")
            }
            ThemedMenuItem {
                actionId: "deviceMap.background.clear"
                objectName: "dmeClearBackground"
                text: "Clear Background"
                enabled: editing
                onTriggered: _editorWin.act("background.clear")
            }
        }
        ThemedMenuSeparator {}
        // Another device's device map onto this one (its background
        // stays unless copied too, 07 S76).
        ThemedMenu {
            id: _copyMenu
            title: "Copy Device Map from Device"
            enabled: _editorWin.targetName.length > 0 && _editorWin.savedLayouts.length > 0
            Instantiator {
                model: _editorWin.savedLayouts
                delegate: ThemedMenuItem {
                    required property var modelData
                    text: modelData.name + "…"
                    actionId: "deviceMap.layout.copyFrom"
                    onTriggered: _editorWin.act("layout.copyFrom", { row: modelData.name })
                }
                onObjectAdded: (index, object) => _copyMenu.insertItem(index, object)
                onObjectRemoved: (index, object) => _copyMenu.removeItem(object)
            }
        }
        ThemedMenuItem {
            actionId: "deviceMap.layout.mirror"
            text: "Mirror Layout"
            hint: "Ctrl+M"
            enabled: editing
            onTriggered: _editorWin.act("layout.mirror")
        }
        ThemedMenuItem {
            actionId: "deviceMap.layout.reset"; text: "Reset Layout"; enabled: editing; onTriggered: _editorWin.act("layout.reset")}
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.options.open"
            objectName: "dmeOptionsItem"
            text: "Device Map Options…"
            hint: "Ctrl+,"
            onTriggered: _editorWin.act("options.open")
        }
    }
    ThemedMenu {
        id: _viewMenu
        objectName: "dmeMenuView"
        title: "View"
        ThemedMenuItem {
            actionId: "deviceMap.view.zoomIn"
            text: "Zoom In"
            hint: "Ctrl+="
            onTriggered: _editorWin.act("view.zoomIn")
        }
        ThemedMenuItem {
            actionId: "deviceMap.view.zoomOut"
            text: "Zoom Out"
            hint: "Ctrl+-"
            onTriggered: _editorWin.act("view.zoomOut")
        }
        ThemedMenuItem {
            actionId: "deviceMap.view.zoomPage"
            text: "Zoom to Fit Page"
            hint: "Ctrl+1"
            onTriggered: _editorWin.act("view.zoomPage")
        }
        ThemedMenuItem {
            actionId: "deviceMap.view.zoomSelection"
            text: "Zoom to Selection"
            hint: "Ctrl+2"
            enabled: { var e = _ed(); return !!(e && e.selectedIds && e.selectedIds.length) }
            onTriggered: _editorWin.act("view.zoomSelection")
        }
        ThemedMenuItem {
            actionId: "deviceMap.view.fitImage"
            text: "Fit to Image Frame"
            hint: "Ctrl+3"
            enabled: editing && !fittedThisEdit
            onTriggered: _editorWin.act("view.fitImage")
        }
        ThemedMenuItem {
            actionId: "deviceMap.view.reset"
            text: "Reset View"
            hint: "Ctrl+0"
            onTriggered: _editorWin.act("view.reset")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.panel.chips"
            text: "Chips"
            hint: "F6"
            enabled: editing
            checkable: true
            checked: _chipsSide.open
            onTriggered: _editorWin.act("panel.chips", {on: checked})
        }
        ThemedMenuItem {
            actionId: "deviceMap.panel.layers"
            text: "Layers"
            hint: "F7"
            enabled: editing
            checkable: true
            checked: _layersSide.open
            onTriggered: _editorWin.act("panel.layers", {on: checked})
        }
        ThemedMenuItem {
            actionId: "deviceMap.panel.properties"
            objectName: "dmePropertiesItem"
            text: "Properties"
            hint: "F4"
            enabled: editing
            checkable: true
            checked: _editorWin.propsOn && _layersSide.open
            onTriggered: { _editorWin.act("panel.properties", {on: checked}); checked = Qt.binding(() => _editorWin.propsOn && _layersSide.open) }
        }
        ThemedMenuItem {
            actionId: "deviceMap.layers.search"
            text: "Search layers…"
            hint: "Ctrl+F"
            enabled: editing
            onTriggered: _editorWin.act("layers.search")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.view.rulers"
            text: "Rulers"
            hint: "Ctrl+R"
            checkable: true
            checked: _opts.values["rulers"] === true
            onTriggered: _editorWin.act("view.rulers", {on: checked})
        }
        ThemedMenuItem {
            actionId: "deviceMap.view.guides"
            text: "Show Guides"
            hint: "Ctrl+;"
            checkable: true
            checked: _editorWin.guidesOn
            onTriggered: _editorWin.act("view.guides", {on: checked})
        }
        ThemedMenuItem {
            actionId: "deviceMap.guides.clear"
            text: "Clear Guides"
            enabled: _editorWin.guidesX.length + _editorWin.guidesY.length > 0
            onTriggered: _editorWin.act("guides.clear")
        }
        ThemedMenu {
            title: "Grid"
            ThemedMenuItem {
                actionId: "deviceMap.grid.show"
                text: "Show Grid"
                hint: "Ctrl+'"
                checkable: true
                checked: _editorWin.gridOn
                onTriggered: _editorWin.act("grid.show", {on: checked})
            }
            ThemedMenuSeparator {}
            ThemedMenu {
                title: "Size"
                Repeater {
                    model: [1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 200, 400]
                    ThemedMenuItem {
                        actionId: "deviceMap.grid.size"
                        required property int modelData
                        text: String(modelData)
                        checkable: true
                        checked: { var e = _ed(); return !!e && e.gridSize === modelData }
                        onTriggered: _editorWin.act("grid.size", {size: String(modelData)})
                    }
                }
            }
        }
        ThemedMenuItem {
            actionId: "deviceMap.snap.grid"
            text: "Snap to Grid"
            hint: "Ctrl+Shift+'"
            checkable: true
            checked: _editorWin.snapOn
            onTriggered: _editorWin.act("snap.grid", {on: checked})
        }
        ThemedMenuItem {
            actionId: "deviceMap.snap.entities"
            text: "Snap to Entities"
            hint: "Ctrl+Shift+;"
            checkable: true
            checked: _editorWin.snapEntOn
            onTriggered: _editorWin.act("snap.entities", {on: checked})
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.printArea.show"
            objectName: "dmeShowPrintArea"
            text: "Show Print Area"
            enabled: editing
            checkable: true
            checked: _editorWin.printAreaOn
            onTriggered: { _editorWin.act("printArea.show", {on: checked}); checked = Qt.binding(() => _editorWin.printAreaOn) }
        }
        ThemedMenuItem {
            actionId: "deviceMap.printArea.set"
            text: "Set Print Area"
            hint: "Alt+drag"
            enabled: editing
            onTriggered: _editorWin.act("printArea.set")
        }
        ThemedMenuItem {
            actionId: "deviceMap.printArea.clear"
            text: "Clear Print Area"
            enabled: editing && !!_editorWin.printArea
            onTriggered: _editorWin.act("printArea.clear")
        }
        ThemedMenuItem {
            actionId: "deviceMap.printArea.color"
            text: "Print Area Color…"
            onTriggered: _editorWin.act("printArea.color")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "deviceMap.panels.reset"
            objectName: "dmeResetPanels"
            text: "Reset Panels"
            onTriggered: _editorWin.act("panels.reset")
        }
    }
    // Insert, Arrange and Format (07 S134): filled from
    // rig_commands.js (buildCommandMenus); rows that don't apply to
    // the selection are greyed out, not hidden.
    ThemedMenu {
        id: _insertMenu
        objectName: "dmeMenuInsert"
        title: "Insert"
        compact: false
        enabled: editing
        beforeShow: _editorWin.refreshCommandTexts
    }
    ThemedMenu {
        id: _arrangeMenu
        objectName: "dmeMenuArrange"
        title: "Arrange"
        compact: false
        enabled: editing
        // Its texts follow the editor (the rotate step).
        beforeShow: _editorWin.refreshCommandTexts
    }
    // Leaders and callouts in a menu of their own (user 2026-10-11).
    ThemedMenu {
        id: _leaderMenu
        objectName: "dmeMenuLeader"
        title: "Leader"
        compact: false
        enabled: editing
        beforeShow: _editorWin.refreshCommandTexts
    }
    ThemedMenu {
        id: _formatMenu
        objectName: "dmeMenuFormat"
        title: "Format"
        compact: false
        beforeShow: _editorWin.refreshCommandTexts
        // Chip Text and Labels Mode moved here from View (S135).
        ThemedMenuSeparator {}
        ThemedMenu {
            title: "Chip Text"
            Repeater {
                model: ["Name", "Action", "Name and action"]
                ThemedMenuItem {
                    actionId: "deviceMap.chipText.set"
                    required property string modelData
                    text: modelData
                    checkable: true
                    checked: String(_opts.values["chip-text"] || "Name") === modelData
                    onTriggered: _editorWin.act("chipText.set", {mode: modelData})
                }
            }
        }
        ThemedMenu {
            id: _labelModeMenu
            title: "Labels Mode"
            ThemedMenuItem {
                actionId: "deviceMap.labelsMode.set"
                text: "Follow the Program"
                checkable: true
                checked: _editorWin.labelMode === ""
                onTriggered: _editorWin.act("labelsMode.set", {mode: "Follow the Program"})
            }
            ThemedMenuSeparator {}
            Instantiator {
                model: _editorWin.profileModes
                delegate: ThemedMenuItem {
                    required property string modelData
                    text: modelData
                    checkable: true
                    checked: _editorWin.labelMode === modelData
                    actionId: "deviceMap.labelsMode.set"
                    onTriggered: _editorWin.act("labelsMode.set", { mode: modelData })
                }
                onObjectAdded: (index, object) => _labelModeMenu.insertItem(index + 2, object)
                onObjectRemoved: (index, object) => _labelModeMenu.removeItem(object)
            }
        }
    }
    ThemedMenu {
        id: _helpMenu
        objectName: "dmeMenuHelp"
        title: "Help"
        ThemedMenuItem {
            actionId: "deviceMap.help.open"
            text: "Help"
            hint: "F1"
            onTriggered: _editorWin.act("help.open")
        }
        ThemedMenuItem {
            actionId: "deviceMap.shortcuts.open"
            objectName: "dmeKeyboardShortcuts"
            text: "Keyboard Shortcuts…"
            hint: "Ctrl+K"
            onTriggered: _editorWin.act("shortcuts.open")
        }
    }
}
