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
// main window's Load, New and Quit call guardSettings; Run's question calls
// settingsHaveEdits, pressOk and pressCancel (06 Q6, wave 2 question 7 b).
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
    readonly property alias libraryPanel: _libraryPanel
    readonly property alias setupSide: _setupSide
    readonly property alias librarySide: _librarySide
    readonly property alias menuBarItem: _menuBar
    readonly property alias shortcutsWindow: _shortcutsWin

    FlowEditor { id: _editor }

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

    // Shows one control (16 S142): "" or the JSON text of {error, code}; raises the window.
    function showControl(device, control, mode) {
        _raise()
        var r = String(_editor.showControl(String(device), String(control), String(mode || "")) || "")
        if (!r.length)
            rememberShown({ device: String(device), control: String(control), mode: String(mode || "") })
        return r
    }

    // Raises the window as it was left (16 S141): nothing in it changes.
    function showEverything() {
        _raise()
        return ""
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
        if (!settingsHaveEdits()) {
            proceed()
            return
        }
        _raise()
        _saveGate.pending = proceed
        _saveGate.ask("You haven't applied the changes in “" + _boxDialog.title
                      + "”. If you leave now, they'll be lost.")
    }

    // The open settings dialog holds changes not applied yet (a box's draft, or the control
    // box's held edits, 13 S68).
    function settingsHaveEdits() {
        return _boxDialog.isOpen && !!_editor.settingsHaveEdits()
    }

    // The open dialog's OK (one Undo step) and Cancel, for the main window's Run question
    // (wave 2 question 7 b): "" when done, else the refusal (Commands.refused).
    function pressOk() {
        return _boxDialog.ok()
    }
    function pressCancel() {
        _boxDialog.cancel()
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

    // A Claim gate's double-click (16 S72): that device's Module Setup, as the pages open it.
    function openModuleSetup(guid) {
        var main = Helpers.mainWindow()
        var card = main && typeof main._cardForGuid === "function" ? main._cardForGuid(guid) : null
        if (!card)
            throw Commands.fail("not_found", "That device has no Module Setup to open.")
        main.openConfigureModule("source", card)
        return undefined
    }

    function undoWhy() {
        if (_editor.running)
            return FlowActions.RUNNING
        return _editor.settingsOpen ? "Close the box's settings first." : "There is nothing to undo."
    }
    function redoWhy() {
        if (_editor.running)
            return FlowActions.RUNNING
        return _editor.settingsOpen ? "Close the box's settings first." : "There is nothing to redo."
    }

    // box.edit (16 S83, S85): the answer opens the dialog, or raises the one that is open (one
    // at a time, wave 2 question 4 a).
    function editBoxNow(box) {
        var r = String(_editor.editBox(box) || "")
        var j = _parse(r)
        if (j && typeof j === "object" && j.draft !== undefined) {
            _boxDialog.openWith(j)
            return j
        }
        return FlowActions.answer(r)
    }

    // box.move: a box dragged with others selected takes them along (16 S96, one step).
    function moveJson(box, x, y) {
        var chart = _parse(_editor.chartJson) || {}
        var selected = (_parse(_editor.selectionJson) || {}).boxes || []
        var moved = [{ id: box, x: x, y: y }]
        var from = _placeOf(chart, box)
        if (from && selected.indexOf(box) >= 0) {
            for (var i = 0; i < selected.length; i++) {
                var p = selected[i] === box ? null : _placeOf(chart, selected[i])
                if (p)
                    moved.push({ id: selected[i], x: p.x + x - from.x, y: p.y + y - from.y })
            }
        }
        return JSON.stringify(moved)
    }

    function _placeOf(chart, id) {
        var boxes = chart.boxes || []
        for (var i = 0; i < boxes.length; i++) {
            if (boxes[i].id === id)
                return boxes[i].place
        }
        var lanes = chart.lanes || []
        for (var l = 0; l < lanes.length; l++) {
            var bindings = lanes[l].bindings || []
            for (var b = 0; b < bindings.length; b++) {
                if (bindings[b].start === id)
                    return bindings[b].place
            }
        }
        return null
    }

    // The control picked in Setup ({device, control}, or null), for Show Only the Picked Control.
    function pickedControl() {
        return _setupPanel.pickedControl()
    }

    function oneSelectedBox() {
        var boxes = (_parse(_editor.selectionJson) || {}).boxes || []
        return boxes.length === 1 ? String(boxes[0]) : ""
    }

    // box.add's `after`: "" (none), a box or start id (its one out point), or the JSON as given.
    function afterJson(after) {
        if (after === undefined || after === null || !String(after).length)
            return ""
        var j = _parse(after)
        return (j && typeof j === "object") ? JSON.stringify(j) : JSON.stringify({ box: String(after), point: "" })
    }

    // Insert › Action… (wave 2 question 12 a): what fits the shown control, in the Add Action
    // Menu's order ({quick, groups}, 3.10a).
    function offeredKinds() {
        return _parse(_editor.insertMenu("", "")) || { quick: [], groups: [] }
    }

    // A row of Insert › Action…: connected after the shown control's first binding when one
    // control is shown (a control with no binding gets one in the same step, 16 S63), else
    // laid out in the current mode's lane.
    function insertKind(tag) {
        var one = _oneShownControl()
        if (one && !one.start.length)
            return act("binding.add", { device: one.device, control: one.control, mode: one.mode, kind: tag }, "menu-item")
        if (one)
            return act("box.add", { kind: tag, after: one.start }, "menu-item")
        return act("box.add", { kind: tag }, "menu-item")
    }

    function _oneShownControl() {
        var lanes = (_parse(_editor.chartJson) || {}).lanes || []
        var key = ""
        var found = null
        for (var l = 0; l < lanes.length; l++) {
            var bindings = lanes[l].bindings || []
            for (var b = 0; b < bindings.length; b++) {
                var c = bindings[b].control || {}
                var k = String(c.device) + "/" + String(c.control)
                if (key.length && k !== key)
                    return null
                key = k
                if (!found || (lanes[l].active && !found.active))
                    found = { device: String(c.device), control: String(c.control), mode: String(lanes[l].mode),
                              start: String(bindings[b].start || ""), active: !!lanes[l].active }
            }
        }
        return found
    }

    // ---- the window memory: filter, Follow Presses, the control shown (16 S55, S141) --------

    property var _shown: null

    function rememberShown(shown) {
        _shown = shown
        keepView()
    }

    // A Setup pick: a control row "<device>/<control>" is shown alone, a device row shows
    // that device; a mode or output row only selects (16 S62, S63).
    function rememberPick(row) {
        if (row.indexOf("mode/") === 0 || row.indexOf("output/") === 0)
            return
        var at = row.indexOf("/")
        if (at <= 0 || at === row.length - 1)
            rememberShown(null)
        else
            rememberShown({ device: row.substring(0, at), control: row.substring(at + 1), mode: "" })
    }

    function keepView() {
        var setup = _parse(_editor.setupJson) || {}
        _place.saveToolRowState("binding-flow-editor", JSON.stringify({
            filter: String(setup.filter || "all"),
            followPresses: !!_editor.followPresses,
            shown: _shown
        }))
    }

    function _restoreView() {
        var kept = _parse(_place.toolRowState("binding-flow-editor")) || {}
        if (kept.filter && kept.filter !== "all")
            _editor.setupFilter(String(kept.filter), "")
        if (kept.followPresses)
            _editor.setFollowPresses(true)
        if (kept.shown && kept.shown.device) {
            if (String(_editor.showControl(kept.shown.device, kept.shown.control, kept.shown.mode || "") || "").length)
                kept.shown = null
            _shown = kept.shown
        }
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
            if (j)
                _boxDialog.openWith(j)
        }
        function onCloseSettings() { _boxDialog.closeNow() }
        // With Follow Presses on, a press shows its control (16 S106): kept as shown.
        function onFound() {
            var f = _win._parse(_editor.foundJson)
            if (f && _editor.followPresses)
                _win.rememberShown({ device: String(f.device), control: String(f.control), mode: "" })
        }
    }

    // ---- the action list (13 S118-S127, S161) ------------------------------------------------

    property string _actions: ""
    property bool _allowClose: false

    Component.onCompleted: {
        _actions = Commands.openWindow(_win, "flowEditor")
        Commands.defineActions(_actions, FlowActions.list(_win))
        _panels.restore()
        _restoreView()
    }

    onClosing: (e) => {
        if (!_allowClose && settingsHaveEdits()) {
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

            // The chart (EDCANVAS): a press on it folds an unpinned panel (07 S129).
            Item {
                id: _chartArea
                Layout.fillWidth: true
                Layout.fillHeight: true
                FlowCanvas {
                    id: _canvas
                    anchors.fill: parent
                    editor: _editor
                    act: function(id, args) { return _win.act(id, args) }
                }
                PointHandler {
                    onActiveChanged: {
                        if (active) {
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
}
