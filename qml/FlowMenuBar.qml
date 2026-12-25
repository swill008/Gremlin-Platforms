// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's menu bar (16 S57-S60, S101; 01 S66): File, Edit, View, Insert,
// Arrange, Leader, Options and Help, each row with its key beside it (the keys themselves are
// FlowKeys.qml). Options holds the editor's own settings (the user: "these should be in a new
// menu for options, so we have a place to put them."): Switch the Map to the Control You Move
// (question 68 a) and Text Size with Reset Text Sizes (G10, questions 71, 72 a); no keys.
// What can't be used now is greyed, as in the Device Mapping Editor (07 S135): Insert ›
// Action…, Delete and Duplicate while the profile is running (Insert › Frame works then: a
// frame is layout, 16 S343), Undo and Redo while a box's settings
// are open or the newest step can't be undone now. Save as Flow… (16 S58, S177) is greyed
// until a box is selected and works while the profile runs; Import Flow… is not in this menu
// (it is the Action Library's). Insert › Flow… is the Insert group's row (01 S66). View ›
// Show Only a Mode is greyed, with its reason, while the profile has one mode. Every row
// runs a declared action of flow_actions.js or flow_make_actions.js through the window's
// act(id, args).
// Part of WindowBindingFlowEditor.qml (_menuBar); names it uses are the window's.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs

import Gremlin.Menus

import "flow_actions.js" as FlowActions
import "flow_snap.js" as FlowSnap
import "flow_leader_menu.js" as LeaderMenu
import "flow_layout_actions.js" as LayoutActions
import "flow_layout_menu.js" as LayoutMenu
import "flow_text.js" as Sizes

ThemedMenuBar {
    id: _menuBar
    Layout.fillWidth: true

    readonly property bool _stopped: !_win.editor.running

    // A greyed row takes no hover of its own, so an item over a menu's rows watches the pointer
    // and shows why the greyed submenu row under it can't be used (its menu's `whyText`), as the
    // Device Mapping Editor's menus do (DeviceMapMenuParts.qml cmdWhyComp; 07 S121).
    readonly property Component _whyComp: Component {
        Item {
            objectName: "flowMenuWhy"
            property var list: null
            anchors.fill: list
            z: 100
            HoverHandler { id: _whyHover }
            // The reason of the greyed submenu row at (x, y) in this item, or "".
            function tipAt(x, y) {
                if (!list)
                    return ""
                var q = mapToItem(list.contentItem, x, y)
                var row = list.itemAt(q.x, q.y)
                return row && !row.enabled && row.subMenu && row.subMenu.whyText ? String(row.subMenu.whyText) : ""
            }
            readonly property string tipText: _whyHover.hovered
                ? tipAt(_whyHover.point.position.x, _whyHover.point.position.y) : ""
            ToolTip.visible: tipText.length > 0
            ToolTip.text: tipText
        }
    }

    ThemedMenu {
        objectName: "flowMenuFile"
        title: "File"
        compact: false
        // The main window's own File › Save Profile (16 S366): renames are saved with it.
        ThemedMenuItem {
            actionId: "flowEditor.profile.save"
            text: "Save Profile"
            hint: "Ctrl+S"
            onTriggered: _win.act("profile.save", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.flow.save"
            text: "Save as Flow…"
            // Greyed until a box (not a control) is selected (S58, S177); never for the Run.
            enabled: _win.editor.saveFlowReason.length === 0
            onTriggered: _win.act("flow.save", {}, "menu-item")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "flowEditor.window.close"
            text: "Close"
            hint: "Ctrl+W"
            onTriggered: _win.act("window.close", {}, "menu-item")
        }
    }
    ThemedMenu {
        objectName: "flowMenuEdit"
        title: "Edit"
        compact: false
        ThemedMenuItem {
            actionId: "flowEditor.undo"
            // "Undo <name>" (16 S86); greyed while settings are open (S84) or running (S93).
            text: _win.editor.undoText.length ? _win.editor.undoText : "Undo"
            hint: "Ctrl+Z"
            enabled: _win.editor.canUndo
            onTriggered: _win.act("undo", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.redo"
            text: _win.editor.redoText.length ? _win.editor.redoText : "Redo"
            hint: "Ctrl+Y"
            enabled: _win.editor.canRedo
            onTriggered: _win.act("redo", {}, "menu-item")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "flowEditor.select.all"
            text: "Select All"
            hint: "Ctrl+A"
            onTriggered: _win.act("select.all", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.box.duplicate"
            text: "Duplicate"
            hint: "Ctrl+D"
            enabled: FlowActions.canDuplicate(_win)
            onTriggered: _win.act("box.duplicate", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.delete"
            text: "Delete"
            hint: "Delete"
            enabled: FlowActions.canDelete(_win)
            onTriggered: _win.act("delete", {}, "menu-item")
        }
    }
    ThemedMenu {
        objectName: "flowMenuView"
        title: "View"
        compact: false
        Component.onCompleted: _menuBar._whyComp.createObject(contentItem.parent, { list: contentItem })
        ThemedMenuItem {
            actionId: "flowEditor.zoom"
            text: "Zoom In"
            hint: "Ctrl+="
            onTriggered: _win.canvas.zoomStep(1)
        }
        ThemedMenuItem {
            actionId: "flowEditor.zoom"
            text: "Zoom Out"
            hint: "Ctrl+-"
            onTriggered: _win.canvas.zoomStep(-1)
        }
        ThemedMenuItem {
            actionId: "flowEditor.zoom"
            text: "Reset View"
            hint: "Ctrl+0"
            onTriggered: _win.act("zoom", { percent: 100 }, "menu-item")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "flowEditor.show.everything"
            text: "Show Everything"
            onTriggered: _win.act("show.everything", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.show.control"
            text: "Show Only the Picked Control"
            enabled: _win.pickedControl() !== null
            onTriggered: {
                var c = _win.pickedControl()
                if (c)
                    _win.act("show.control", c, "menu-item")
            }
        }
        // D-16-MODE-DIM: the chosen mode's items as they are, every other mode's faint (Rust
        // marks them); All Modes first, then the modes in Manage Modes' order, the chosen one
        // checked. No key (picks have none, 07 S133). Greyed while the profile has one mode.
        ThemedMenu {
            id: _modeMenu
            objectName: "flowMenuShowMode"
            title: "Show Only a Mode"
            compact: false
            enabled: FlowActions.canShowMode(_win)
            // Why it is greyed, shown over the View menu's row (_whyComp).
            readonly property string whyText: FlowActions.whyShowMode(_win)
            ThemedMenuItem {
                actionId: "flowEditor.show.allModes"
                text: "All Modes"
                checkable: true
                checked: String(_win.editor.modeFocus || "") === ""
                onTriggered: {
                    _win.act("show.allModes", {}, "menu-item")
                    checked = Qt.binding(() => String(_win.editor.modeFocus || "") === "")
                }
            }
            Repeater {
                model: FlowActions.modeNames(_win)
                ThemedMenuItem {
                    required property string modelData
                    actionId: "flowEditor.show.mode"
                    text: modelData
                    checkable: true
                    checked: String(_win.editor.modeFocus || "") === modelData
                    onTriggered: {
                        _win.act("show.mode", { mode: modelData }, "menu-item")
                        checked = Qt.binding(() => String(_win.editor.modeFocus || "") === modelData)
                    }
                }
            }
        }
        // On by default: each control's lights fade 2 s after its last event; off, they stay
        // until that control's next event (16 S107, D-16-LIGHTS-PER-CONTROL).
        ThemedMenuItem {
            actionId: "flowEditor.fadeHighlights"
            text: "Fade Highlights"
            checkable: true
            checked: _win.editor.fadeHighlights
            onTriggered: {
                _win.act("fadeHighlights", { on: checked }, "menu-item")
                checked = Qt.binding(() => _win.editor.fadeHighlights)
            }
        }
        ThemedMenuSeparator {}
        // The ruler guides' rows (16 S339; the user, grid question 22 a), the map editor's.
        ThemedMenuItem {
            actionId: "flowEditor.guides.show"
            text: "Show Guides"
            hint: "Ctrl+;"
            checkable: true
            checked: _win.guidesOn
            onTriggered: {
                _win.act("guides.show", { on: checked }, "menu-item")
                checked = Qt.binding(() => _win.guidesOn)
            }
        }
        ThemedMenuItem {
            actionId: "flowEditor.guides.clear"
            text: "Clear Guides"
            enabled: FlowActions.hasGuides(_win)
            onTriggered: _win.act("guides.clear", {}, "menu-item")
        }
        // The Device Mapping Editor's grid rows and keys (16 S59, D-16-NO-BANDS; 07 S133), the
        // Flow Editor's own copy; the Size picks have no key.
        ThemedMenu {
            objectName: "flowMenuGrid"
            title: "Grid"
            ThemedMenuItem {
                actionId: "flowEditor.grid.show"
                text: "Show Grid"
                hint: "Ctrl+'"
                checkable: true
                checked: _win.gridOn
                onTriggered: {
                    _win.act("grid.show", { on: checked }, "menu-item")
                    checked = Qt.binding(() => _win.gridOn)
                }
            }
            ThemedMenuSeparator {}
            ThemedMenu {
                objectName: "flowMenuGridSize"
                title: "Size"
                Repeater {
                    model: FlowSnap.SIZES
                    ThemedMenuItem {
                        actionId: "flowEditor.grid.size"
                        required property int modelData
                        text: String(modelData)
                        checkable: true
                        checked: _win.gridSize === modelData
                        onTriggered: {
                            _win.act("grid.size", { size: String(modelData) }, "menu-item")
                            checked = Qt.binding(() => _win.gridSize === modelData)
                        }
                    }
                }
            }
        }
        ThemedMenuItem {
            actionId: "flowEditor.snap.grid"
            text: "Snap to Grid"
            hint: "Ctrl+Shift+'"
            checkable: true
            checked: _win.snapOn
            onTriggered: {
                _win.act("snap.grid", { on: checked }, "menu-item")
                checked = Qt.binding(() => _win.snapOn)
            }
        }
        ThemedMenuItem {
            actionId: "flowEditor.snap.entities"
            text: "Snap to Entities"
            hint: "Ctrl+Shift+;"
            checkable: true
            checked: _win.snapEntOn
            onTriggered: {
                _win.act("snap.entities", { on: checked }, "menu-item")
                checked = Qt.binding(() => _win.snapEntOn)
            }
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "flowEditor.panel.fold"
            text: "Setup"
            hint: "F6"
            checkable: true
            checked: _win.setupSide.open
            onTriggered: {
                _win.act("panel.fold", { panel: "setup", folded: !checked }, "menu-item")
                checked = Qt.binding(() => _win.setupSide.open)
            }
        }
        ThemedMenuItem {
            actionId: "flowEditor.panel.fold"
            text: "Action Library"
            hint: "F7"
            checkable: true
            checked: _win.librarySide.open
            onTriggered: {
                _win.act("panel.fold", { panel: "library", folded: !checked }, "menu-item")
                checked = Qt.binding(() => _win.librarySide.open)
            }
        }
        ThemedMenuItem {
            actionId: "flowEditor.panel.reset"
            text: "Reset Panels"
            onTriggered: _win.act("panel.reset", {}, "menu-item")
        }
    }
    ThemedMenu {
        objectName: "flowMenuInsert"
        title: "Insert"
        compact: false
        // The menu stays open while the profile is running for its Frame row alone: a frame is
        // layout (16 S60, S92, S343, question 31 a); Action… is greyed then (16 S60, S92; 01 S66).
        // Action… (wave 2 question 12 a): the kinds that fit the shown control, the first
        // three and then the Add Action Menu's headings (05 S6; 16 S135).
        ThemedMenu {
            id: _actionMenu
            objectName: "flowMenuInsertAction"
            title: "Action…"
            enabled: _menuBar._stopped
            property var offered: ({ quick: [], groups: [] })
            beforeShow: function() { _actionMenu.offered = _win.offeredKinds() }
            Instantiator {
                model: _actionMenu.offered.quick || []
                delegate: ThemedMenuItem {
                    required property var modelData
                    actionId: "flowEditor.box.add"
                    text: String(modelData.name)
                    onTriggered: _win.insertKind(String(modelData.tag))
                }
                onObjectAdded: (index, object) => _actionMenu.insertItem(index, object)
                onObjectRemoved: (index, object) => _actionMenu.removeItem(object)
            }
            ThemedMenuSeparator {}
            Instantiator {
                model: _actionMenu.offered.groups || []
                delegate: ThemedMenu {
                    id: _group
                    required property var modelData
                    title: String(modelData.title)
                    Instantiator {
                        model: _group.modelData.kinds || []
                        delegate: ThemedMenuItem {
                            required property var modelData
                            actionId: "flowEditor.box.add"
                            text: String(modelData.name)
                            onTriggered: _win.insertKind(String(modelData.tag))
                        }
                        onObjectAdded: (index, object) => _group.insertItem(index, object)
                        onObjectRemoved: (index, object) => _group.removeItem(object)
                    }
                }
                onObjectAdded: (index, object) => _actionMenu.insertMenu(
                    (_actionMenu.offered.quick || []).length + 1 + index, object)
                onObjectRemoved: (index, object) => _actionMenu.removeMenu(object)
            }
        }
        // FRAMES hook (pf9/frames, 16 S341): Frame draws a labelled frame with the next drag on
        // the chart; it works while the profile is running (16 S60, S92).
        ThemedMenuItem {
            objectName: "flowMenuInsertFrame"
            property string noAction: "Starts drawing a frame on the chart; letting go of the drag runs flowEditor.frame.add."
            text: "Frame"
            onTriggered: _win.canvas.startFrame()
        }
    }
    ThemedMenu {
        objectName: "flowMenuArrange"
        title: "Arrange"
        compact: false
        // Tidy, Align and Distribute only move boxes: they work while the profile is running
        // (16 S93, S100, S101).
        ThemedMenuItem {
            actionId: "flowEditor.tidy.everything"
            text: "Tidy Everything"
            onTriggered: _win.act("tidy.everything", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.tidy.selection"
            text: "Tidy Selection"
            enabled: FlowActions.canTidySelection(_win)
            onTriggered: _win.act("tidy.selection", {}, "menu-item")
        }
        ThemedMenuSeparator {}
        // Reset Layout and Layout › (62 a, 63 a): on the selection when there is one, else everything.
        // Layout is layout: both work while the profile runs.
        ThemedMenuItem {
            actionId: "flowEditor.layout.reset"
            text: "Reset Layout"
            enabled: LayoutMenu.hasItems(_win)
            onTriggered: _win.act("layout.reset", {}, "menu-item")
        }
        ThemedMenu {
            objectName: "flowMenuLayout"
            title: "Layout"
            enabled: LayoutMenu.hasItems(_win)
            Repeater {
                model: LayoutActions.PRESETS
                ThemedMenuItem {
                    required property int index
                    required property string modelData
                    actionId: "flowEditor.layout.apply"
                    text: LayoutActions.PRESET_LABELS[index]
                    onTriggered: _win.act("layout.apply", { preset: modelData }, "menu-item")
                }
            }
        }
        ThemedMenuItem {
            actionId: "flowEditor.size.resetAll"
            text: "Reset All Sizes"
            enabled: FlowActions.hasSizes(_win)
            onTriggered: _win.act("size.resetAll", {}, "menu-item")
        }
        ThemedMenuSeparator {}
        Repeater {
            model: [["Align Left", "left"], ["Align Center", "center"], ["Align Right", "right"],
                    ["Align Top", "top"], ["Align Middle", "middle"], ["Align Bottom", "bottom"]]
            ThemedMenuItem {
                required property var modelData
                actionId: "flowEditor.align"
                text: modelData[0]
                enabled: FlowActions.canAlign(_win)
                onTriggered: _win.act("align", { how: modelData[1] }, "menu-item")
            }
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "flowEditor.distribute"
            text: "Distribute Across"
            enabled: FlowActions.canDistribute(_win)
            onTriggered: _win.act("distribute", { how: "horizontal" }, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.distribute"
            text: "Distribute Down"
            enabled: FlowActions.canDistribute(_win)
            onTriggered: _win.act("distribute", { how: "vertical" }, "menu-item")
        }
        ThemedMenuSeparator {}
        ThemedMenuItem {
            actionId: "flowEditor.zoomToSelection"
            text: "Zoom to Selection"
            hint: "Ctrl+2"
            enabled: FlowActions.canZoomToSelection(_win)
            onTriggered: _win.act("zoomToSelection", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.zoomFit"
            text: "Zoom to Fit"
            hint: "Ctrl+1"
            onTriggered: _win.act("zoomFit", {}, "menu-item")
        }
    }
    // The Leader menu (to-do 272, L5): the rows of the leader right-click menu, FlowLeaderMenu.qml.
    FlowLeaderMenu {}
    // The editor's own settings, the same for every profile (the editor's `optionsJson`): picks
    // and check boxes, so no keys (07 S133).
    ThemedMenu {
        objectName: "flowMenuOptions"
        title: "Options"
        compact: false
        // On by default (question 68 a): moving another control switches the map to it. The
        // editor's `followPresses`, the program's option (16 S106).
        ThemedMenuItem {
            actionId: "flowEditor.option.followSwitch"
            text: "Switch the Map to the Control You Move"
            checkable: true
            checked: _win.editor.followPresses
            onTriggered: {
                _win.act("option.followSwitch", { on: checked }, "menu-item")
                checked = Qt.binding(() => _win.editor.followPresses)
            }
        }
        // On by default (LG8, 56-59 a): growing an item moves only what it would overlap, in the
        // drag's direction, as a chain; holding Alt during a drag does the opposite for that drag.
        // The program's option, in the editor's `optionsJson`.
        ThemedMenuItem {
            actionId: "flowEditor.option.autoAdjust"
            text: "Auto-Adjust Items While Resizing"
            checkable: true
            checked: FlowActions.autoAdjustOn(_win)
            onTriggered: {
                _win.act("option.autoAdjust", { on: checked }, "menu-item")
                checked = Qt.binding(() => FlowActions.autoAdjustOn(_win))
            }
        }
        // On by default (69 a): the view of one control and the device view also draw every item no
        // binding reaches. The program's option, read from `optionsJson` (never a qproperty); its action is
        // flow_unbound_actions.js's.
        ThemedMenuItem {
            actionId: "flowEditor.option.showUnbound"
            text: "Show Unbound Items"
            checkable: true
            checked: LayoutMenu.optionOf(_win, "flow-editor-show-unbound", true)
            onTriggered: {
                _win.act("option.showUnbound", { on: checked }, "menu-item")
                checked = Qt.binding(() => LayoutMenu.optionOf(_win, "flow-editor-show-unbound", true))
            }
        }
        ThemedMenuSeparator {}
        // One submenu per kind of map text, each a list of sizes, today's marked "(default)"
        // (question 71); the chosen one checked.
        ThemedMenu {
            id: _textMenu
            objectName: "flowMenuTextSize"
            title: "Text Size"
            Instantiator {
                model: Sizes.KINDS
                delegate: ThemedMenu {
                    id: _kindMenu
                    required property var modelData
                    objectName: "flowMenuTextSize:" + modelData.name
                    title: modelData.title
                    Repeater {
                        model: _kindMenu.modelData.sizes
                        ThemedMenuItem {
                            required property int modelData
                            actionId: "flowEditor.option.textSize"
                            text: Sizes.sizeText(_kindMenu.modelData, modelData)
                            checkable: true
                            checked: Sizes.chosen(_win.editor, _kindMenu.modelData) === modelData
                            onTriggered: {
                                _win.act("option.textSize", { kind: _kindMenu.modelData.name, size: modelData }, "menu-item")
                                checked = Qt.binding(() => Sizes.chosen(_win.editor, _kindMenu.modelData) === modelData)
                            }
                        }
                    }
                }
                onObjectAdded: (index, object) => _textMenu.insertMenu(index, object)
                onObjectRemoved: (index, object) => _textMenu.removeMenu(object)
            }
        }
        ThemedMenuItem {
            actionId: "flowEditor.option.resetTextSizes"
            text: "Reset Text Sizes"
            onTriggered: _win.act("option.resetTextSizes", {}, "menu-item")
        }
        ThemedMenuSeparator {}
        // Leader Defaults (to-do 272, L4): what a new leader's look starts from, the same for
        // every profile (the editor's `optionsJson`); nothing goes in the profile.
        ThemedMenu {
            objectName: "flowMenuLeaderDefaults"
            title: "Leader Defaults"
            ColorDialog {
                id: _defaultColorDlg
                title: "Choose Color"
                onAccepted: _win.act("option.leaderDefault", { key: LeaderMenu.DEFAULT_KEYS.color, value: selectedColor.toString() }, "menu-item")
            }
            ThemedMenu {
                objectName: "flowMenuLeaderDefaultShape"
                title: "Shape"
                Repeater {
                    model: LeaderMenu.SHAPE_CHOICES
                    ThemedMenuItem {
                        required property var modelData
                        actionId: "flowEditor.option.leaderDefault"
                        text: modelData.text
                        checkable: true
                        checked: LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.shape) === modelData.value
                        onTriggered: {
                            _win.act("option.leaderDefault", { key: LeaderMenu.DEFAULT_KEYS.shape, value: modelData.value }, "menu-item")
                            checked = Qt.binding(() => LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.shape) === modelData.value)
                        }
                    }
                }
            }
            ThemedMenu {
                objectName: "flowMenuLeaderDefaultWeight"
                title: "Weight"
                Repeater {
                    model: LeaderMenu.WEIGHT_CHOICES
                    ThemedMenuItem {
                        required property var modelData
                        actionId: "flowEditor.option.leaderDefault"
                        text: modelData.text
                        checkable: true
                        checked: Number(LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.weight)) === modelData.value
                        onTriggered: {
                            _win.act("option.leaderDefault", { key: LeaderMenu.DEFAULT_KEYS.weight, value: modelData.value }, "menu-item")
                            checked = Qt.binding(() => Number(LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.weight)) === modelData.value)
                        }
                    }
                }
            }
            ThemedMenuItem {
                actionId: "flowEditor.option.leaderDefault"
                text: "Color…"
                onTriggered: {
                    var now = String(LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.color) || "")
                    if (now.length)
                        _defaultColorDlg.selectedColor = now
                    _defaultColorDlg.open()
                }
            }
            ThemedMenu {
                objectName: "flowMenuLeaderDefaultOutline"
                title: "Outline"
                Repeater {
                    model: LeaderMenu.OUTLINE_CHOICES
                    ThemedMenuItem {
                        required property var modelData
                        actionId: "flowEditor.option.leaderDefault"
                        text: modelData.text
                        checkable: true
                        checked: LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.outline) === modelData.value
                        onTriggered: {
                            _win.act("option.leaderDefault", { key: LeaderMenu.DEFAULT_KEYS.outline, value: modelData.value }, "menu-item")
                            checked = Qt.binding(() => LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.outline) === modelData.value)
                        }
                    }
                }
            }
            ThemedMenu {
                objectName: "flowMenuLeaderDefaultHeads"
                title: "Arrowheads"
                ThemedMenu {
                    title: "Start"
                    Repeater {
                        model: LeaderMenu.HEAD_CHOICES
                        ThemedMenuItem {
                            required property var modelData
                            actionId: "flowEditor.option.leaderDefault"
                            text: modelData.text
                            checkable: true
                            checked: LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.headStart) === modelData.value
                            onTriggered: {
                                _win.act("option.leaderDefault", { key: LeaderMenu.DEFAULT_KEYS.headStart, value: modelData.value }, "menu-item")
                                checked = Qt.binding(() => LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.headStart) === modelData.value)
                            }
                        }
                    }
                }
                ThemedMenu {
                    title: "End"
                    Repeater {
                        model: LeaderMenu.HEAD_CHOICES
                        ThemedMenuItem {
                            required property var modelData
                            actionId: "flowEditor.option.leaderDefault"
                            text: modelData.text
                            checkable: true
                            checked: LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.headEnd) === modelData.value
                            onTriggered: {
                                _win.act("option.leaderDefault", { key: LeaderMenu.DEFAULT_KEYS.headEnd, value: modelData.value }, "menu-item")
                                checked = Qt.binding(() => LeaderMenu.defaultOf(_win, LeaderMenu.DEFAULT_KEYS.headEnd) === modelData.value)
                            }
                        }
                    }
                }
            }
            ThemedMenuSeparator {}
            ThemedMenuItem {
                actionId: "flowEditor.option.resetLeaderDefaults"
                text: "Reset Leader Defaults"
                onTriggered: _win.act("option.resetLeaderDefaults", {}, "menu-item")
            }
        }
        ThemedMenuSeparator {}
        // Default Layout (65 a): the shape new items are laid out in, and what Reset Layout and Tidy
        // return to; the program's option, never the profile's.
        ThemedMenu {
            objectName: "flowMenuDefaultLayout"
            title: "Default Layout"
            Repeater {
                model: LayoutActions.PRESETS
                ThemedMenuItem {
                    required property int index
                    required property string modelData
                    actionId: "flowEditor.option.defaultLayout"
                    text: LayoutActions.PRESET_LABELS[index]
                    checkable: true
                    checked: LayoutActions.defaultKey(_win) === modelData
                    onTriggered: {
                        _win.act("option.defaultLayout", { preset: modelData }, "menu-item")
                        checked = Qt.binding(() => LayoutActions.defaultKey(_win) === modelData)
                    }
                }
            }
        }
    }
    ThemedMenu {
        objectName: "flowMenuHelp"
        title: "Help"
        compact: false
        ThemedMenuItem {
            actionId: "flowEditor.help"
            text: "Help"
            hint: "F1"
            onTriggered: _win.act("help", {}, "menu-item")
        }
        ThemedMenuItem {
            actionId: "flowEditor.shortcuts.open"
            text: "Keyboard Shortcuts…"
            hint: "Ctrl+K"
            onTriggered: _win.act("shortcuts.open", {}, "menu-item")
        }
    }
}
