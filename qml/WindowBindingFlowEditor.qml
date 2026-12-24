// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Menus
import Gremlin.Style
import "helpers.js" as Helpers
import "flow_actions.js" as FlowActions
import "flow_library_actions.js" as FlowLibraryActions
import "flow_make_actions.js" as FlowMakeActions
import "flow_value_actions.js" as FlowValueActions

// The Binding Flow Editor (16 S54-S66, S83-S86, S92, S94; 01 S57, S261): one window for the
// whole program, with the Device Mapping Editor's frame: the menu bar (FlowMenuBar) with
// Running / Stopped at its right end, the Setup panel on the left, the chart (EDCANVAS's
// FlowCanvas) in the middle, the Action Library panel on the right and the status bar. It
// owns one FlowEditor {} (all its texts are made in Rust; this file lays them out). Its key
// is `flowEditor` (13 S161): every menu row, key, panel row and chart gesture runs a declared
// action of flow_actions.js through act(id, args) (R2). A box's settings open in a floating,
// non-modal dialog inside the window (FlowBoxSettings, 05 S194). The window keeps its size
// and place (ToolWindowMemory), and the Setup filter, Follow Presses and the control it showed
// (WindowPlacement's tool row `binding-flow-editor`), so it opens again as it was left.
//
// SHELL's MainWindows.openBindingFlowEditor and HEALTH call showControl / showEverything; the
// main window's Load, New, Recent and Quit call guardSettings (05 S26). Run just runs: it
// asks nothing about an open dialog (wave 2 question 7 a).
ApplicationWindow {
    id: _win
    font.pixelSize: Style.fontSize

    // ToolWindowMemory sets the saved or default size when the window opens.
    width: 1280
    height: 860
    minimumWidth: Style.fitWidth(Style.dp(760), Screen)
    minimumHeight: Style.fitHeight(Style.dp(480), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: _editor.title

    // ---- what other files reach ------------------------------------------------------------
    property alias editor: _editor
    readonly property alias canvas: _canvas
    readonly property alias panels: _panels
    readonly property alias boxDialog: _boxDialog
    readonly property alias valueEditor: _valueEditor
    readonly property alias valueList: _valueList
    readonly property alias boxesDialog: _boxesDialog
    readonly property alias insertBefore: _insertBefore
    readonly property alias libraryPanel: _libraryPanel
    readonly property alias makeFlows: _makeFlows
    readonly property alias setupSide: _setupSide
    readonly property alias librarySide: _librarySide
    readonly property alias menuBarItem: _menuBar
    readonly property alias shortcutsWindow: _shortcutsWin

    FlowEditor { id: _editor }
    // New items with no drop point land on the grid while Snap to Grid is on (16 S340): Rust is
    // told the grid (0: off) whenever it changes, and once the kept view is read.
    function _tellGrid() { act("grid.snap", { on: snapOn, size: gridSize }) }
    onSnapOnChanged: _tellGrid()
    onGridSizeChanged: _tellGrid()

    // Save as Flow, Import Flow… and Export Flow… (16 S177-S187): the box, its name question and the
    // file boxes; its ids are flow_make_actions.js's.
    FlowMakeFlows { id: _makeFlows; editor: _editor }

    // The forms' icons (bsi.icons in Condition, Macro, Send OSC, Change Mode, Chain): this
    // window's own copy, as the Script Manager's.
    BootstrapIcons {
        id: bsi
        resource: "qrc:///BootstrapIcons"
    }

    ToolWindowMemory {
        host: _win
        name: "binding-flow-editor"
        defaultWidth: Style.dp(1280)
        defaultHeight: Style.dp(860)
    }
    readonly property WindowPlacement _place: WindowPlacement {}

    // The status bar's data (16 S66), read once for the bar and the run word.
    readonly property var statusData: _parse(_editor.statusJson) || ({})

    function _parse(text) {
        try {
            return JSON.parse(String(text || ""))
        } catch (e) {
            return null
        }
    }

    // ---- the window's members (addendum 2.2) -----------------------------------------------

    // Shows one control (16 S142): "" or the object {error, code} (not_found, bad_args);
    // raises the window and, once the chart is made again, scrolls its boxes into view.
    function showControl(device, control, mode) {
        _raise()
        var r = _parse(_editor.showControl(String(device), String(control), String(mode || "")))
        if (r !== null && typeof r === "object")
            return r
        rememberShown({ device: String(device), control: String(control), mode: String(mode || "") })
        Qt.callLater(_bringShownIntoView)
        return ""
    }

    // The shown control's boxes (its starts, or its pending box) in view (16 S105, S142).
    function _bringShownIntoView() {
        var nodes = _canvas.nodes || {}
        var ids = []
        for (var id in nodes) {
            if (nodes[id].kind !== "box")
                ids.push(id)
        }
        _canvas.bringIntoView(ids)
    }

    // Raises the window as it was left (16 S141): nothing in it changes.
    function showEverything() {
        _raise()
        return ""
    }

    // Inserts an Action Library item as Use in Flow Editor does (16 S189; contract D 3.7): the
    // declared flowEditor.flow.insert, so the gesture and the API take one path (13 S119, S180).
    function insertLibraryItem(item) {
        _raise()
        return act("flow.insert", { item: String(item) })
    }

    // Runs one of the window's declared actions (R2); kind is what the user used (01 S227).
    function act(id, args, kind) {
        if (!_actions.length)
            return undefined
        return Commands.runOwn(_actions, "flowEditor." + id, args || {}, kind)
    }

    // 05 S26: Load, New, Quit and closing this window with changes in the open settings
    // dialog ask Save / Discard / Cancel; proceed() runs after Save or Discard, at once when
    // there is nothing to ask. A Save that is refused (the box changed meanwhile, 16 S87)
    // keeps the dialog open and proceed() is not called.
    function guardSettings(proceed) {
        if (!_hasEdits()) {
            proceed()
            return
        }
        _raise()
        _saveGate.pending = proceed
        _saveGate.ask("You haven't applied the changes in “" + _boxDialog.title
                      + "”. If you leave now, they'll be lost.")
    }

    // The open settings dialog holds changes not applied yet: a box's draft differs from its
    // box, or the control box holds edits (EDBACK's settings_have_edits; USER 1 a, 13 S68).
    function _hasEdits() {
        return _boxDialog.isOpen && !!_editor.settingsHaveEdits()
    }

    // For program.exit, which asks every window before Quit: edits in the open settings
    // dialog would be lost (05 S26).
    function hasUnsavedWork() {
        return !_allowClose && _hasEdits()
    }

    // ---- what the declared actions call (flow_actions.js) ------------------------------------

    function closeWindow() {
        close()
    }

    function openHelp() {
        Helpers.createComponent("DialogHelp.qml", { chapter: "binding-flow-editor" })
    }

    function openShortcuts() {
        _shortcutsWin.openFor(_win)
    }

    // A Claim gate's double-click (16 S72): that device's Module Setup, as the pages open it,
    // owned by this window so it comes forward on its own, not with the main window.
    // A device with none now (unplugged, no card) answers not_ready with its name (2.2).
    function openModuleSetup(guid, start) {
        var main = Helpers.mainWindow()
        var card = main && typeof main._cardForGuid === "function" ? main._cardForGuid(guid) : null
        if (!card)
            return { error: _deviceNameOf(start, guid) + " has no Module Setup now.", code: "not_ready" }
        main.openConfigureModule("source", card, _win)
        return undefined
    }

    // The shown name of a binding's device, as the chart draws it; else the GUID.
    function _deviceNameOf(start, guid) {
        var lanes = (_parse(_editor.chartJson) || {}).lanes || []
        for (var l = 0; l < lanes.length; l++) {
            var bindings = lanes[l].bindings || []
            for (var b = 0; b < bindings.length; b++) {
                var c = bindings[b].control || {}
                if (bindings[b].start === start && c.device_name)
                    return String(c.device_name)
            }
        }
        return String(guid)
    }

    function undoWhy() {
        if (_editor.running)
            return FlowActions.RUNNING
        return _editor.settingsOpen || _editor.valueEditing ? Style.closeSettingsToUndo : "There is nothing to undo."
    }
    function redoWhy() {
        if (_editor.running)
            return FlowActions.RUNNING
        return _editor.settingsOpen || _editor.valueEditing ? Style.closeSettingsToRedo : "There is nothing to redo."
    }

    // box.edit (16 S83, S85): the editor's openSettings opens the dialog, or raises the one
    // that is open (one at a time, wave 2 question 4 a); the run answers edit_box's JSON.
    function editBoxNow(box) {
        var r = String(_editor.editBox(box) || "")
        var j = _parse(r)
        if (j && typeof j === "object" && j.draft !== undefined)
            return j
        return FlowActions.answer(r)
    }

    // The control picked in Setup ({device, control}, or null), for Show Only the Picked Control.
    function pickedControl() {
        return _setupPanel.pickedControl()
    }

    function oneSelectedBox() {
        var boxes = (_parse(_editor.selectionJson) || {}).boxes || []
        return boxes.length === 1 ? String(boxes[0]) : ""
    }

    // Insert › Action… (wave 2 question 12 a): what fits the shown control, in the Add Action
    // Menu's order ({quick, groups}, 3.10a).
    function offeredKinds() {
        return _parse(_editor.insertMenu("", "")) || { quick: [], groups: [] }
    }

    // A row of Insert › Action…: add_box with no place lays it out (after the shown control's
    // first binding when one control is shown, else in the current mode's lane; the rule is
    // Rust's, 2.1).
    function insertKind(tag) {
        return act("box.add", { kind: tag }, "menu-item")
    }

    // ---- the window memory: filter, Follow Presses, Fade Highlights, the control shown -------
    // (16 S55, S141)

    property var _shown: null

    // View › Grid, Snap to Grid and Snap to Entities (16 S59, D-16-NO-BANDS): the Flow Editor's
    // own, program-wide (answer 16 a), kept with the view as Follow Presses is; the defaults are
    // the Device Mapping Editor's (all on, Size 8; one place: here).
    property bool gridOn: true
    property int gridSize: 8
    property bool snapOn: true
    property bool snapEntOn: true
    // View › Show Guides (the user, grid question 22 a): the ruler guides drawn and snapped to.
    property bool guidesOn: true

    // A grid row's run (flow_actions.js): key one of gridOn, gridSize, snapOn, snapEntOn, guidesOn.
    function setGridPref(key, value) {
        if (key === "gridSize") {
            var size = Math.round(Number(value))
            // The declared id takes only the Size picks (flow_actions.js), so this is always one.
            if (size >= 1)
                gridSize = size
        } else if (key === "gridOn" || key === "snapOn" || key === "snapEntOn" || key === "guidesOn") {
            _win[key] = !!value
        }
        keepView()
        return ""
    }

    function rememberShown(shown) {
        _shown = shown
        keepView()
    }

    // A Setup pick: a control row "<device>/<control>" is shown alone, a device row
    // "<device>/" shows that device's controls (kept with control ""); a mode or output row
    // only selects (16 S62, S63).
    function rememberPick(row) {
        if (row.indexOf("mode/") === 0 || row.indexOf("output/") === 0)
            return
        var at = row.indexOf("/")
        if (at > 0)
            rememberShown({ device: row.substring(0, at), control: row.substring(at + 1), mode: "" })
    }

    function keepView() {
        var setup = _parse(_editor.setupJson) || {}
        _place.saveToolRowState("binding-flow-editor", JSON.stringify({
            filter: String(setup.filter || "all"),
            followPresses: !!_editor.followPresses,
            fadeHighlights: !!_editor.fadeHighlights,
            gridOn: gridOn,
            gridSize: gridSize,
            snapOn: snapOn,
            snapEntOn: snapEntOn,
            guidesOn: guidesOn,
            shown: _shown
        }))
    }

    function _restoreView() {
        var kept = _parse(_place.toolRowState("binding-flow-editor")) || {}
        if (kept.filter && kept.filter !== "all")
            _editor.setupFilter(String(kept.filter), "")
        if (kept.followPresses)
            _editor.setFollowPresses(true)
        // On by default (D-16-LIGHTS-PER-CONTROL): only a kept "off" changes it.
        if (kept.fadeHighlights === false)
            _editor.setFadeHighlights(false)
        // The grid rows: only a kept value changes the defaults (a size of 1 and up).
        if (kept.gridOn === true || kept.gridOn === false)
            gridOn = kept.gridOn
        if (kept.gridSize >= 1)
            gridSize = Math.round(kept.gridSize)
        if (kept.snapOn === true || kept.snapOn === false)
            snapOn = kept.snapOn
        if (kept.snapEntOn === true || kept.snapEntOn === false)
            snapEntOn = kept.snapEntOn
        if (kept.guidesOn === true || kept.guidesOn === false)
            guidesOn = kept.guidesOn
        if (kept.shown && kept.shown.device) {
            var s = kept.shown
            var r = String((s.control ? _editor.showControl(s.device, s.control, s.mode || "")
                                      : _editor.setupSelect(s.device + "/")) || "")
            _shown = r.length ? null : s
        }
    }

    // A press at this window point is on the chart: not on a side panel or the box dialog.
    function _onChart(scenePoint) {
        var over = [_setupSide, _librarySide, _boxDialog]
        for (var i = 0; i < over.length; i++) {
            var item = over[i]
            if (item.visible && item.contains(item.mapFromItem(null, scenePoint.x, scenePoint.y)))
                return false
        }
        return true
    }

    function _raise() {
        if (visibility === Window.Minimized)
            showNormal()
        show()
        raise()
        requestActivate()
    }

    Connections {
        target: _editor
        function onOpenSettings(json) {
            var j = _win._parse(json)
            if (!j)
                return
            // The settings window of several boxes (3.9) has its own form.
            if (String(j.form || "") === "qml/FlowBoxesSettings.qml")
                _boxesDialog.openWith(j)
            else
                _boxDialog.openWith(j)
        }
        function onCloseSettings() {
            _boxDialog.closeNow()
            _boxesDialog.closeNow()
        }
        // The box Before you insert "<name>" (16 S194): opened, shown again or closed by Rust.
        function onOpenInsertBefore(json) { _insertBefore.show(json) }
        function onCloseInsertBefore() { _insertBefore.hide() }
        // With Follow Presses on, a press shows its control (16 S106): kept as shown.
        function onFound() {
            var f = _win._parse(_editor.foundJson)
            var s = _win._shown
            if (!f || !_editor.followPresses
                    || (s && s.device === String(f.device) && s.control === String(f.control)))
                return
            _win.rememberShown({ device: String(f.device), control: String(f.control), mode: "" })
        }
    }

    // ---- the action list (13 S118-S127, S161) ------------------------------------------------

    // The key its actions are declared under (window_tools.cpp reads it for the window calls).
    property string windowKey: "flowEditor"
    property string _actions: ""
    property bool _allowClose: false

    Component.onCompleted: {
        _actions = Commands.openWindow(_win, _win.windowKey)
        Commands.defineActions(_actions, FlowActions.list(_win).concat(FlowLibraryActions.list(_win), FlowMakeActions.list(_win), FlowValueActions.list(_win)))
        _panels.restore()
        _restoreView()
        _tellGrid()
    }

    onClosing: (e) => {
        if (!_allowClose && _hasEdits()) {
            e.accepted = false
            guardSettings(function() {
                _win._allowClose = true
                _win.close()
            })
            return
        }
        if (_boxDialog.isOpen)
            _boxDialog.cancel()
        keepView()
        _closeActions()
    }
    Component.onDestruction: _closeActions()

    function _closeActions() {
        if (!_actions.length)
            return
        var t = _actions
        _actions = ""
        Commands.closeWindow(t)
    }

    // Save / Discard / Cancel before a leave with changes in the settings dialog (05 S26).
    DismissibleDialog {
        id: _saveGate
        property var pending: null
        onSaveChosen: {
            var then = pending
            pending = null
            if (_boxDialog.ok() === "" && typeof then === "function")
                then()
        }
        onDiscardChosen: {
            var then = pending
            pending = null
            _boxDialog.cancel()
            if (typeof then === "function")
                then()
        }
        onCancelled: pending = null
    }

    // ---- the frame (16 S57) ------------------------------------------------------------------

    FlowPanelState { id: _panels }
    FlowKeys { id: _keys }
    FlowShortcuts { id: _shortcutsWin; menuBar: _menuBar }

    // Running / Stopped at the right end of the menu bar (16 S57; glossary: Run / Stop).
    Label {
        objectName: "flowRunWord"
        z: 2
        anchors.right: parent.right
        anchors.rightMargin: Style.dp(10)
        anchors.top: parent.top
        height: _menuBar.height
        verticalAlignment: Text.AlignVCenter
        text: String(_win.statusData.run_word || "")
        color: _editor.running ? Style.okText : Style.fgMuted
        font.pixelSize: Style.dp(12)
        elide: Text.ElideRight
        width: Math.min(implicitWidth, Style.dp(120))
        // A cut word shows in full on hover (09 S196).
        HoverHandler { id: _runWordHover }
        ToolTip.visible: _runWordHover.hovered && truncated
        ToolTip.text: text
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        FlowMenuBar { id: _menuBar }

        RowLayout {
            id: _row
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0
            onWidthChanged: Qt.callLater(_panels.fit)

            // Setup (16 S62, S65): a side panel on the left edge, as the Device Mapping
            // Editor's (07 S128-S131); pinned it takes its width from the chart.
            Item {
                Layout.fillHeight: true
                Layout.preferredWidth: _setupSide.takenWidth
                z: 60
                SidePanel {
                    id: _setupSide
                    objectName: "flowSetupSide"
                    side: "left"
                    title: "Setup"
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    minWidth: Style.dp(200)
                    maxWidth: Style.dp(520)
                    onChanged: _panels.changedByUser(_setupSide, "setup")
                    onStripClicked: _librarySide.foldIfUnpinned()
                    onTakenWidthChanged: Qt.callLater(_panels.fit)
                    FlowSetupPanel {
                        id: _setupPanel
                        anchors.fill: parent
                    }
                }
            }

            // The chart (EDCANVAS): a press on it folds an unpinned panel (07 S129). Qt gives
            // the press to this handler also when it lands on an unpinned panel or the box
            // dialog drawn over the chart, so those presses are left out.
            Item {
                id: _chartArea
                Layout.fillWidth: true
                Layout.fillHeight: true
                FlowCanvas {
                    id: _canvas
                    anchors.fill: parent
                    editor: _editor
                    // What an unpinned open panel covers of the chart (16 S105).
                    coveredLeft: _setupSide.overlay ? Math.max(0, _setupSide.shownWidth - _setupSide.takenWidth) : 0
                    coveredRight: _librarySide.overlay ? Math.max(0, _librarySide.shownWidth - _librarySide.takenWidth) : 0
                    act: function(id, args) { return _win.act(id, args) }
                    gridOn: _win.gridOn
                    gridSize: _win.gridSize
                    snapOn: _win.snapOn
                    snapEntOn: _win.snapEntOn
                    guidesOn: _win.guidesOn
                    valueOpen: _valueEditor.isOpen ? _valueEditor.boxId + ":" + _valueEditor.key
                             : _valueList.isOpen ? _valueList.boxId + ":" + _valueList.key : ""
                }
                // Edit on the chart (16 S83-S92): one value open in place, over the canvas in its
                // pixels (valueRect follows scroll and zoom).
                FlowValueEditor {
                    id: _valueEditor
                    parent: _canvas
                    z: 150
                    editor: _editor
                }
                FlowValueList {
                    id: _valueList
                    parent: _canvas
                    z: 150
                    editor: _editor
                }
                PointHandler {
                    onActiveChanged: {
                        if (active && _win._onChart(point.scenePosition)) {
                            _setupSide.foldIfUnpinned()
                            _librarySide.foldIfUnpinned()
                        }
                    }
                }
            }

            // Action Library (16 S64, S157): the right side panel.
            Item {
                Layout.fillHeight: true
                Layout.preferredWidth: _librarySide.takenWidth
                z: 60
                SidePanel {
                    id: _librarySide
                    objectName: "flowLibrarySide"
                    side: "right"
                    title: "Action Library"
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    minWidth: Style.dp(220)
                    maxWidth: Style.dp(560)
                    onChanged: _panels.changedByUser(_librarySide, "library")
                    onStripClicked: _setupSide.foldIfUnpinned()
                    onTakenWidthChanged: Qt.callLater(_panels.fit)
                    FlowLibraryPanel {
                        id: _libraryPanel
                        anchors.fill: parent
                    }
                }
            }
        }

        FlowStatusBar { id: _statusBar }
    }

    // A box's settings (16 S83-S85, S128): floating over the chart, never modal (05 S194).
    FlowBoxSettings {
        id: _boxDialog
        parent: _win.contentItem
        z: 200
    }

    // The settings window of several boxes of one kind (16 S83; 3.9), floating as the box's.
    FlowBoxesSettings {
        id: _boxesDialog
        parent: _win.contentItem
        z: 200
        editor: _editor
    }

    // Before you insert "<name>" (16 S194-S197): modal on the chart.
    FlowInsertBefore {
        id: _insertBefore
        parent: _win.contentItem
    }
}
