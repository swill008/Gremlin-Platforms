// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus as Menus
import Gremlin.Style
import Gremlin.UI
import "helpers.js" as Helpers
import "confirm.js" as Confirm

// The Sensitivity window (05 S155-S160; layout D-SENS-CLEANUP, the mock-ups in
// claude/audits/2026-12-13-sensitivity-window-audit/). Opened for a whole
// device (the axis list on the left) or from one axis row (no list). A header
// with the axis name, a one-line summary and "Copy to other axes…"; then
// three numbered steps: 1 Control style; 2 Curve ([Basic][Advanced] and,
// with Precision on, Editing [Normal][Precision] on its line; under it the
// picks and Gentle at (Basic) or the curve-type row (Advanced) in rows of
// one height, then the chart, one size in every state, with the Stick and
// Output bars and the Stick Position table beside it, then Curvature and
// Output range (Basic) or Chosen Point and Deadzone (Advanced)); 3 Precision
// mode (one switch; the button, Bind Button and Hold / Toggle under it while on).
// The window never resizes itself after its first fit; the steps scroll.
// The bottom bar: why Save is grey (or what it does), Remove from <axis>,
// Cancel, Save. Cancel and the window's X ask before dropping edits.
// The chart previews the stick live, Run on or off (S160). One window,
// re-used, as History. Save and Remove write through the page's model, one
// Undo step per axis (S127). No Escape-closes: Bind Button listens for a held
// Esc, and some sticks send Esc. Undo / Redo (Ctrl+Z, Ctrl+Y) step back
// through the window's unsaved edits; a right-click opens the window's menu.
// While the profile runs the controls are grey and Save's tooltip says why.
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _root
    objectName: "sensitivityWindow"

    // The first open fits the window to its content; afterwards it opens at
    // the size and place it was left at (D-SENS-SPACE).
    ToolWindowMemory {
        id: _memory
        host: _root
        name: "sensitivity"
        defaultWidth: Style.fitWidth(_root._fitWidth, Screen)
        defaultHeight: Style.fitHeight(_root._fitHeight, Screen)
    }

    // The table stays beside the chart at the smallest width.
    minimumWidth: Style.fitWidth(_fitWidth, Screen)
    minimumHeight: Style.fitHeight(Style.dp(400), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    // One space between words (names can carry padding).
    title: (deviceWide
        ? "Sensitivity — " + deviceName
        : (_model.title.length
            ? _model.title
            : "Sensitivity — " + deviceName + " · " + inputTitle)).replace(/\s+/g, " ").trim()

    // Set by sensitivity_open.js (an axis row's Sensitivity… or the input
    // module card's), then load().
    property string deviceGuid: ""
    property string deviceName: ""
    property string inputKey: ""
    property string inputTitle: ""
    property string mode: "Default"
    property var layoutModel: null
    // Opened for the whole device: the axis list on the left (05 S155).
    property bool deviceWide: false

    // The page model the window writes through when no Device Bindings page
    // shows the device (D-NF2-UNDO): Saves are written and History has them,
    // the page's Undo can't undo them. Made when first needed.
    property var _ownLayout: null
    Component {
        id: _ownLayoutMaker
        HardwareLayoutModel {}
    }

    // The model Save and Remove write through.
    function _layoutFor() {
        if (layoutModel) {
            if (_ownLayout) {
                _ownLayout.destroy()
                _ownLayout = null
            }
            return layoutModel
        }
        if (!_ownLayout)
            _ownLayout = _ownLayoutMaker.createObject(_root)
        if (!mode.length)
            mode = (typeof uiState !== "undefined" && uiState && uiState.currentMode)
                ? uiState.currentMode : "Default"
        _ownLayout.setMode(mode)
        _ownLayout.setDevice(deviceGuid, deviceName)
        return _ownLayout
    }

    // The device is a card of Home that isn't plugged in.
    readonly property bool _notPluggedIn: {
        var main = Helpers.mainWindow()
        if (!main || typeof main._cardForGuid !== "function" || !deviceGuid.length)
            return false
        var card = main._cardForGuid(deviceGuid)
        return !!card && card.connected === false
    }

    // The shown axis's name: the list's, or the row's title.
    readonly property string _axisName: {
        var rows = _model.axes
        for (var i = 0; i < rows.length; ++i) {
            if (rows[i].key === _model.inputKey)
                return String(rows[i].name)
        }
        return inputTitle
    }

    // The device's other axes, for Copy to other axes… ({key, name, has,
    // edited}).
    readonly property var _otherAxes: {
        var out = []
        var rows = _model.axes
        for (var i = 0; i < rows.length; ++i) {
            if (rows[i].key !== _model.inputKey)
                out.push(rows[i])
        }
        return out
    }

    // An axis clicked in the list: shown with its own kept edits (answer 3a).
    function _pickAxis(key) {
        if (key === _model.inputKey)
            return
        editing = "normal"
        _model.selectAxis(key)
    }

    // The Rust SensitivityWindowModel (Gremlin.Backend); it lives as long as this window.
    readonly property SensitivityWindowModel _model: SensitivityWindowModel {}

    // The curve the Curve step changes ("normal" or "precision"): the
    // Normal/Precision choice, or a click on a curve.
    property string editing: "normal"
    // Trace the curve being edited (S173).
    onEditingChanged: _model.traceTab(editing)
    readonly property string _which: _model.precisionOn && editing === "precision"
        ? "precision" : "normal"
    readonly property string _kindNow: _which === "precision" ? _model.precisionKind : _model.normalKind
    // The curve being edited is Basic (not an Advanced Response Curve).
    readonly property bool _basicNow: _kindNow !== "advanced"
    // The Response Curve model of the edited Advanced curve; null in Basic.
    readonly property var _advancedEditor: _basicNow ? null
        : (_which === "precision" ? _model.precisionCurveEditor : _model.normalCurveEditor)

    // Cancel and the window's X (D-SENS-CLEANUP 3a): with unsaved edits the
    // window asks first and stays open; a Save or Remove that closes it, or
    // a Discard, sets this and closes without asking.
    property bool _closeAsked: false
    onClosing: function(close) {
        if (!_closeAsked && _model.unsaved) {
            close.accepted = false
            _askDiscard()
            return
        }
        _closeAsked = false
        // A Bind Button still listening stops with the window.
        if (_model.capturing)
            _model.cancelCapture()
    }

    // What program.exit asks every window (window_tools.cpp unsaved_windows_json): the same
    // question this window's own close asks.
    function hasUnsavedWork() {
        return _model.unsaved
    }

    // Closes at once (nothing more to ask).
    function _closeNow() {
        _closeAsked = true
        close()
    }

    // "Discard the changes to N axes?" (Discard / Keep editing); one axis
    // is named.
    function _askDiscard() {
        var edited = []
        var rows = _model.axes
        for (var i = 0; i < rows.length; ++i) {
            if (rows[i].edited)
                edited.push(String(rows[i].name))
        }
        var what = edited.length > 1 ? edited.length + " axes"
            : edited.length === 1 ? edited[0]
            : (_axisName.length ? _axisName : "this axis")
        Confirm.ask(_root, {
            title: "Discard the changes to " + what + "?",
            action: "Discard Changes",
            cancelText: "Keep editing",
            onAccept: function() {
                _model.traceCancel()
                _root._closeNow()
            }
        })
    }

    readonly property color _precisionColor: Style.series[3]

    // Reads the axis (S157); asked again, it reads it again. With no saved
    // size yet (the first open) the window fits its content: now, and again
    // while the new axis's rows settle (layouts measure at the next frame).
    // Afterwards it keeps the size the user left it at (D-SENS-SPACE).
    function load() {
        editing = "normal"
        _model.layout = _layoutFor()
        if (deviceWide)
            _model.openDevice(inputKey)
        else
            _model.open(inputKey)
        if (_memory.hasSaved())
            return
        _fitting = true
        fitToContent()
        _fitSettle.restart()
    }

    property bool _fitting: false
    on_FitWidthChanged: if (_fitting) fitToContent()
    on_FitHeightChanged: if (_fitting) fitToContent()
    Timer {
        id: _fitSettle
        interval: 300
        onTriggered: {
            _root.fitToContent()
            _root._fitting = false
        }
    }

    // The content's own size, within the screen; still resizable.
    function fitToContent() {
        if (visibility === Window.Maximized || visibility === Window.FullScreen)
            showNormal()
        width = Math.max(minimumWidth, Style.fitWidth(_fitWidth, Screen))
        height = Math.max(minimumHeight, Style.fitHeight(_fitHeight, Screen))
    }

    // Sensitivity… chosen again (props: deviceGuid, deviceName, inputTitle,
    // mode, layoutModel, inputKey). Unsaved changes are named first and kept
    // on Cancel (answer 9a).
    function reopen(props) {
        var go = function() {
            for (var k in props)
                _root[k] = props[k]
            load()
        }
        if (!_model.unsaved) {
            go()
            return
        }
        var what = deviceWide
            ? (deviceName.length ? deviceName : "this device")
            : (_axisName.length ? _axisName : "this axis")
        Confirm.ask(_root, {
            title: "Discard your changes to " + what + "?",
            text: "You have unsaved changes in this window.",
            action: "Discard Changes",
            onAccept: go
        })
    }

    // One place for the model's setters.
    function _set(name, value) {
        _model[name] = value
    }

    // +---------------------------------------------------------------------
    // | Undo steps: a change ends one step (a slider or box released, a
    // | choice clicked, a point dropped); everything set since the last step
    // | is undone together.

    function _commit() {
        if (!_model.running)
            _model.commitStep()
    }

    // A choice: set, then end the step.
    function _choose(name, value) {
        _set(name, value)
        _commit()
    }

    readonly property bool _canEdit: !_model.running && !_pressPopup.opened
    readonly property string _other: _which === "precision" ? "normal" : "precision"
    readonly property string _copyText: _which === "precision"
        ? "Copy Precision to Normal" : "Copy Normal to Precision"
    readonly property bool _canRevert: _model.hasSensitivity && _model.dirty

    function _undo() {
        if (_canEdit && _model.canUndo)
            _model.undo()
    }
    function _redo() {
        if (_canEdit && _model.canRedo)
            _model.redo()
    }
    function _copyCurve() {
        if (_canEdit && _model.precisionOn)
            _model.copyCurve(_which, _other)
    }
    function _resetToLinear() {
        if (_canEdit)
            _model.resetToLinear(_which)
    }
    function _resetBasicToDefault() {
        if (_canEdit && _basicNow)
            _model.resetBasicToDefault(_which)
    }
    function _revertToSaved() {
        if (_canEdit && _canRevert)
            _model.revertToSaved()
    }

    // The window's own rows after the Response Curve editor's Add Point
    // Here / Delete Point on the Advanced chart (its extraActions).
    readonly property var _windowActions: {
        var list = [
            "-",
            { text: "Undo", hint: "Ctrl+Z", enabled: _canEdit && _model.canUndo, run: _undo },
            { text: "Redo", hint: "Ctrl+Y", enabled: _canEdit && _model.canRedo, run: _redo },
            "-"
        ]
        if (_model.precisionOn)
            list.push({ text: _copyText, hint: "", enabled: _canEdit, run: _copyCurve })
        list.push({ text: "Reset to Linear", hint: "", enabled: _canEdit, run: _resetToLinear })
        list.push("-")
        list.push({ text: "Revert to Saved", hint: "", enabled: _canEdit && _canRevert, run: _revertToSaved })
        return list
    }

    // --- the control API's action list (13 S118-S127) ----------------------
    // One declaration; a click, a key and the API run the same function.
    property string _actions: ""
    function act(id, args) {
        return _actions.length ? Menus.Commands.runOwn(_actions, "sensitivity." + id, args || {}) : undefined
    }
    function _undeclare() {
        if (!_actions.length)
            return
        var t = _actions
        _actions = ""
        Menus.Commands.closeWindow(t)
    }
    function _declared() {
        function a(id, text, run, o) {
            var sp = { id: "sensitivity." + id, text: text, run: run }
            for (var k in (o || {}))
                sp[k] = o[k]
            return sp
        }
        var edit = function() { return _root._canEdit }
        var editWhy = function() { return _model.running ? "The profile is running." : "Bind Button is listening." }
        var rowArg = [ { name: "row", type: "string", required: true, about: "The axis's shown name." } ]
        return [
            a("undo", "Undo", function() { _root._undo() }, { shortcut: "Ctrl+Z", enabled: function() { return _root._canEdit && _model.canUndo }, reason: function() { return _root._canEdit ? "Nothing to undo." : editWhy() } }),
            a("redo", "Redo", function() { _root._redo() }, { shortcut: "Ctrl+Y", enabled: function() { return _root._canEdit && _model.canRedo }, reason: function() { return _root._canEdit ? "Nothing to redo." : editWhy() } }),
            a("curve.copy", "Copy the curve to the other one", function() { _root._copyCurve() },
              { enabled: function() { return _root._canEdit && _model.precisionOn }, reason: function() { return _root._canEdit ? "Precision mode is off." : editWhy() } }),
            a("curve.resetLinear", "Reset to Linear", function() { _root._resetToLinear() }, { enabled: edit, reason: editWhy }),
            a("curve.resetDefault", "Reset to Default", function() { _root._resetBasicToDefault() },
              { enabled: function() { return _root._canEdit && _root._basicNow }, reason: function() { return _root._canEdit ? "Only the Basic curve has a default." : editWhy() } }),
            a("revert", "Revert to Saved", function() { _root._revertToSaved() },
              { enabled: function() { return _root._canEdit && _root._canRevert }, reason: function() { return _root._canEdit ? "There is nothing to revert." : editWhy() } }),
            a("copyTo.open", "Copy to other axes…", function() { _root._copyTicks = ({}); _copyPopup.open() },
              { enabled: function() { return _root._canEdit && _root._otherAxes.length > 0 }, reason: function() { return _root._canEdit ? "No other axes." : editWhy() } }),
            a("copyTo.tick", "Tick an axis to copy to", function(args) {
                  var row = Menus.Commands.matchRow(_root._otherAxes, args.row, function(r) { return String(r.name) },
                                              function(r) { return String(r.key) })
                  var ticks = Object.assign({}, _root._copyTicks)
                  ticks[row.key] = (args.on !== undefined) ? !!args.on : !ticks[row.key]
                  _root._copyTicks = ticks
              },
              { args: rowArg.concat([ { name: "on", type: "bool", required: false, about: "On or off; left out, it flips." } ]),
                enabled: function() { return _copyPopup.opened }, reason: function() { return "Copy to other axes is not open." } }),
            a("copyTo.go", "Copy", function() { _root._copyTo() },
              { enabled: function() { for (var k in _root._copyTicks) { if (_root._copyTicks[k]) return _root._canEdit } return false },
                reason: function() { return "Tick an axis first." } }),
            a("kind.set", "Curve kind", function(args) { _root._setKind(_root._which, args.kind) },
              { args: [ { name: "kind", type: "choice", required: true, about: "Basic or Advanced.", choices: function() { return ["basic", "advanced"] } } ],
                enabled: function() { return _root._editable }, reason: function() { return "The profile is running." } }),
            a("axis.pick", "Pick an axis", function(args) {
                  var row = Menus.Commands.matchRow(_model.axes, args.row, function(r) { return String(r.name) },
                                              function(r) { return String(r.key) })
                  _root._pickAxis(row.key)
              },
              { args: rowArg, enabled: function() { return !_pressPopup.opened }, reason: function() { return "Bind Button is listening." } }),
            a("editing.set", "Curve being edited", function(args) { _root.editing = args.which },
              { args: [ { name: "which", type: "choice", required: true, about: "Normal or Precision.", choices: function() { return ["normal", "precision"] } } ] }),
            a("pick", "Start from", function(args) {
                  _root._model.quickPick(_root._which, args.row)
                  _root._commit()
              },
              { args: [ { name: "row", type: "choice", required: true, about: "The starting shape.", choices: function() { return ["Linear", "Gentle", "Very gentle", "Half speed"] } } ],
                enabled: function() { return _root._basicNow && _root._editable }, reason: function() { return _root._editable ? "Only the Basic curve has a Start from pick." : "The profile is running." } }),
            a("shape.set", "Axis shape", function(args) { _root._choose("shape", args.shape) },
              { args: [ { name: "shape", type: "choice", required: true, about: "center (sticks) or one-end (throttles).",
                          choices: function() { return ["center", "one-end"] } } ],
                enabled: function() { return _root._editable }, reason: function() { return "The profile is running." } }),
            a("gentle.set", "Gentle at", function(args) { _root._model.setGentle(args.at); _root._commit() },
              { args: [ { name: "at", type: "choice", required: true, about: "Where the curve is gentle: none, center, start or end.",
                          choices: function() { return ["none", "center", "start", "end"] } } ],
                enabled: function() { return _root._editable }, reason: function() { return "The profile is running." } }),
            a("works.set", "How the button works", function(args) { _root._choose("works", args.works) },
              { args: [ { name: "works", type: "choice", required: true, about: "held (Hold) or switched (Toggle).",
                          choices: function() { return ["held", "switched"] } } ],
                enabled: function() { return _root._editable }, reason: function() { return "The profile is running." } }),
            a("precision.set", "Precision mode", function(args) { _root._choose("precisionOn", (args && args.on !== undefined) ? !!args.on : !_model.precisionOn) },
              { args: [ { name: "on", type: "bool", required: false, about: "On or off; left out, it flips." } ],
                checked: function() { return _model.precisionOn }, enabled: function() { return _root._editable }, reason: function() { return "The profile is running." } }),
            a("button.bind", "Bind Button", function() { _pressPopup.open() }),
            a("press.cancel", "Cancel Bind Button", function() { _pressPopup.close() },
              { enabled: function() { return _pressPopup.opened }, reason: function() { return "Bind Button is not listening." } }),
            a("remove", "Remove from this axis", function() { _root._askRemove() },
              { destructive: true, undoable: true, enabled: function() { return _model.hasSensitivity && !_model.running },
                reason: function() { return _model.running ? "The profile is running." : "This axis has no saved sensitivity." } }),
            a("cancel", "Cancel", function() {
                  if (!_model.unsaved)
                      _model.traceCancel()
                  _root.close()
              }),
            a("save", "Save", function() { _root._save() },
              { enabled: function() { return _model.canSave && !_model.running }, reason: function() { return _model.saveProblem.length ? _model.saveProblem : "There is nothing to save." } })
        ]
    }
    onVisibleChanged: {
        if (visible && !_actions.length) {
            _actions = Menus.Commands.openWindow(_root, "sensitivity")
            Menus.Commands.defineActions(_actions, _declared())
        } else if (!visible) {
            _undeclare()
        }
    }
    Component.onDestruction: _undeclare()

    // As the Device Bindings page: a focused text box keeps these keys.
    Shortcut {
        property string actionId: "sensitivity.undo"
        enabled: _root._canEdit && _model.canUndo
        sequences: [StandardKey.Undo]
        onActivated: _root.act("undo")
    }
    // On Windows StandardKey.Redo is Ctrl+Y and Ctrl+Shift+Z; listing either
    // again makes that key ambiguous and it never fires.
    Shortcut {
        property string actionId: "sensitivity.redo"
        enabled: _root._canEdit && _model.canRedo
        sequences: [StandardKey.Redo]
        onActivated: _root.act("redo")
    }

    // The right-click menu (A29). Rows that can't be used now are grey.
    Menus.ThemedMenu {
        id: _menu
        objectName: "sensitivityMenu"
        compact: false

        Menus.ThemedMenuItem {
            actionId: "sensitivity.undo"
            objectName: "sensitivityMenuUndo"
            text: "Undo"
            hint: "Ctrl+Z"
            enabled: _root._canEdit && _model.canUndo
            onTriggered: _root.act("undo")
        }
        Menus.ThemedMenuItem {
            actionId: "sensitivity.redo"
            objectName: "sensitivityMenuRedo"
            text: "Redo"
            hint: "Ctrl+Y"
            enabled: _root._canEdit && _model.canRedo
            onTriggered: _root.act("redo")
        }
        Menus.ThemedMenuSeparator {}
        Menus.ThemedMenuItem {
            actionId: "sensitivity.curve.copy"
            objectName: "sensitivityMenuCopy"
            text: _root._copyText
            shown: _model.precisionOn
            enabled: _root._canEdit
            onTriggered: _root.act("curve.copy")
        }
        Menus.ThemedMenuItem {
            actionId: "sensitivity.curve.resetLinear"
            objectName: "sensitivityMenuReset"
            text: "Reset to Linear"
            enabled: _root._canEdit
            onTriggered: _root.act("curve.resetLinear")
        }
        Menus.ThemedMenuItem {
            actionId: "sensitivity.curve.resetDefault"
            objectName: "sensitivityMenuResetDefault"
            text: "Reset to Default"
            shown: _root._basicNow
            enabled: _root._canEdit
            onTriggered: _root.act("curve.resetDefault")
        }
        Menus.ThemedMenuSeparator {}
        Menus.ThemedMenuItem {
            actionId: "sensitivity.revert"
            objectName: "sensitivityMenuRevert"
            text: "Revert to Saved"
            enabled: _root._canEdit && _root._canRevert
            onTriggered: _root.act("revert")
        }
    }

    function _save() {
        if (!_model.canSave || _model.running)
            return
        // S31: an action pane open on these inputs closes first (asks when
        // it has changes); Cancel there keeps the window as it is.
        Helpers.closeActionPanes(function() {
            if (_model.save())
                _root._closeNow()
        })
    }

    // S159 (round 4, A27): a short question, no body text.
    function _askRemove() {
        Confirm.ask(_root, {
            title: "Remove sensitivity settings from "
                + (_axisName.length ? "the " + _axisName : "this axis") + "?",
            undoable: true,
            action: "Remove Settings",
            onAccept: function() {
                Helpers.closeActionPanes(function() {
                    if (_model.remove())
                        _root._closeNow()
                })
            }
        })
    }

    // Basic ↔ Advanced at once, no question: each curve keeps both sides
    // until Save, Revert or close; Save writes the selected one.
    function _setKind(which, kind) {
        if (kind === _model[which + "Kind"])
            return
        _model.setKind(which, kind)
        _commit()
    }

    // Copy to other axes… (D-SENS-FLOW): the ticked axes get this axis's
    // settings as their kept edits; nothing is written until Save, Cancel
    // drops them.
    property var _copyTicks: ({})
    function _copyTo() {
        var keys = []
        for (var k in _copyTicks) {
            if (_copyTicks[k])
                keys.push(k)
        }
        if (!keys.length || !_canEdit)
            return
        _commit()
        _model.copyToAxes(keys)
        _copyPopup.close()
    }

    // The precision button is what keeps Save off (S156): Bind Button is lit.
    readonly property bool _needsButton: !_model.running && _model.precisionOn
        && _model.buttonText.length === 0

    // Why Save is grey (the profile running too), or why a Save was
    // refused: amber at the left of the bottom bar; the model's sentence
    // names its axis (D-SENS-CLEANUP 2a); "" when Save can run.
    readonly property string _saveNote: _model.saveProblem

    // Controls that change the curves are grey while the profile runs.
    readonly property bool _editable: !_model.running

    // The header's one-line summary: it always matches the window. With
    // Precision on and the two curves of different kinds, both are named.
    readonly property string _summary: {
        var parts = []
        var kindName = function(kind) { return kind === "advanced" ? "Advanced" : "Basic" }
        parts.push(_model.shape === "one-end" ? "One end (throttle)" : "Center stick")
        if (_model.precisionOn && _model.normalKind !== _model.precisionKind)
            parts.push("Normal: " + kindName(_model.normalKind)
                + " · Precision: " + kindName(_model.precisionKind))
        else
            parts.push(kindName(_kindNow) + " curve")
        parts.push(_model.precisionOn
            ? (_model.works === "switched" ? "Precision on (toggle)" : "Precision on (hold)")
            : "Precision off")
        return parts.join(" · ")
    }

    // The Stick Position table: the curve's name in its colour (Output with
    // one curve), then its four output percents.
    readonly property var _stickCells: {
        var cells = []
        var rows = _model.stickTable
        for (var r = 0; r < rows.length; ++r) {
            var row = rows[r]
            if (row.curve === "precision" && !_model.precisionOn)
                continue
            var tint = !_model.precisionOn ? Style.fgSoft
                : row.curve === "precision" ? _root._precisionColor : Style.accent
            cells.push({
                name: "sensitivityStickRow_" + row.curve,
                tint: tint,
                text: _model.precisionOn ? row.name : "Output"
            })
            for (var i = 0; i < row.values.length; ++i)
                cells.push({
                    name: "sensitivityStick_" + row.curve + "_" + i,
                    tint: Style.fg,
                    text: row.values[i] + " %"
                })
        }
        return cells
    }

    // Tooltips (S136: the program's one tooltip and delay).
    readonly property string _previewTip: !_model.running
        ? "This is a preview. Nothing is sent to vJoy until you press Run." : ""
    readonly property string _dotTip: "A filled dot is the curve in use. A hollow dot is the other curve."
    readonly property string _curvatureTip: _model.shape === "one-end"
        ? "At 0 the curve is unchanged. Above 0 it's gentler near the gentle end and quicker at the other end. "
          + "Below 0 it's quicker near the gentle end. ±100 is the strongest."
        : "At 0 the curve is unchanged. Above 0 it's gentler near the center and quicker at the edges. "
          + "Below 0 it's quicker near the center. ±100 is the strongest."
    readonly property string _outputTip: _model.shape === "one-end"
        ? "Full throttle gives this much output."
        : "Full stick gives this much output."

    // +---------------------------------------------------------------------
    // | Sizes

    readonly property real _margin: Style.dp(16)
    readonly property real _axisListWidth: Style.dp(220)
    // A step's badge and the gap after it: the steps' own rows start here.
    readonly property real _badge: Style.dp(26)
    readonly property real _indent: _badge + Style.dp(14)
    // Where a step's choices start (past its name).
    readonly property real _choicesX: Style.dp(240)
    // The Stick Position table's columns: fixed, so the Precision row never
    // widens it (the window's smallest width doesn't change).
    readonly property real _tableNameWidth: Style.dp(80)
    readonly property real _tableValueWidth: Style.dp(52)
    readonly property real _tableColumnGap: Style.dp(16)
    readonly property real _tableWidth: _tableNameWidth + 4 * (_tableValueWidth + _tableColumnGap)
    readonly property real _tableGap: Style.dp(56)
    readonly property real _barsRoom: _chartRow.graph.barsGap + _chartRow.graph.barsWidth
    // The chart is one size in every state (Basic or Advanced, Precision on
    // or off, any window size: D-SENS-CLEANUP), so it never moves or shrinks.
    readonly property real _chartSize: Style.dp(360)
    // The scroll bar's room, kept always.
    readonly property real _scrollRoom: Style.dp(16)
    // The content's width: the chart, the bars and the table beside them.
    readonly property real _fitWidth: Math.ceil(2 * _margin
        + (deviceWide ? _axisListWidth + _margin + Style.dp(12) + 1 + Style.dp(24) - _margin : 0)
        + _indent + _chartSize + _barsRoom + _tableGap + _tableWidth + _scrollRoom)
    // Only for the first fit (no saved size yet).
    readonly property real _fitHeight: Math.ceil(_header.implicitHeight + _main.spacing
        + _content.implicitHeight + 1 + _bottomBar.implicitHeight + 4 * _margin)

    // +---------------------------------------------------------------------
    // | Layout

    ColumnLayout {
        id: _page
        objectName: "sensitivityPage"
        anchors.fill: parent
        spacing: 0

        // Right-click anywhere (A29); text boxes and the Response Curve
        // editor's chart keep their own menus (the nearest one opens).
        ContextMenu.menu: _menu

        // The device isn't plugged in (03 S150): its axes can be edited and saved; the
        // Stick and Output bars stay empty.
        NotConnectedNote {
            Layout.fillWidth: true
            Layout.margins: _root._notPluggedIn ? _root._margin : 0
            shown: _root._notPluggedIn
        }

        RowLayout {
            id: _body
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            SensitivityAxisList {
                win: _root
                pressOpen: _pressPopup.opened
            }
            Rectangle {
                visible: _root.deviceWide
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                color: Style.line
            }

            // The shown axis: header, then the steps.
            ColumnLayout {
                id: _main
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.margins: _root._margin
                Layout.leftMargin: _root.deviceWide ? Style.dp(24) : _root._margin
                spacing: Style.dp(12)

                SensitivityHeader {
                    id: _header
                    win: _root
                }

                ScrollView {
                    id: _scroll
                    objectName: "sensitivityScroll"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    contentWidth: availableWidth
                    clip: true
                    // A scrollbar always shows while the steps don't fit
                    // (D-SENS-SPACE); none when they do.
                    ScrollBar.vertical.policy: _content.implicitHeight > _scroll.availableHeight
                        ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
                    ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                    // Room for the bar kept always, so it never covers the
                    // steps.
                    rightPadding: _root._scrollRoom

                    ColumnLayout {
                        id: _content
                        width: _scroll.availableWidth
                        spacing: Style.dp(14)

                        SensitivityStyleStep {
                            win: _root
                        }

                        SensitivityCurveHead {
                            win: _root
                        }

                        SensitivityCurveTools {
                            win: _root
                        }

                        SensitivityChartRow {
                            id: _chartRow
                            win: _root
                        }

                        SensitivityFineTune {
                            win: _root
                        }

                        // Under the chart: the editor's Chosen Point and
                        // Deadzone (Advanced).
                        SensitivityCurveEditor {
                            win: _root
                            id: _belowPart
                            objectName: "sensitivityCurveEditorControls"
                            parts: "values"
                            visible: !_root._basicNow
                            enabled: _root._editable
                            Layout.leftMargin: _root._indent
                            Layout.preferredWidth: _root._chartSize + _root._barsRoom
                            Layout.preferredHeight: item ? item.implicitHeight : 0
                            editor: _root._advancedEditor
                        }

                        SensitivityPrecisionStep {
                            win: _root
                        }

                        Item {
                            id: _contentEnd
                            implicitHeight: Style.dp(4)
                        }
                    }
                }
            }
        }

        // The bottom bar: why Save is grey, with the axis it is about (amber;
        // D-SENS-CLEANUP 2a), else what Save does; Remove from <axis> (in line
        // with the steps when the axis list shows), Cancel and Save right.
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: Style.line
        }
        SensitivityBottomBar {
            id: _bottomBar
            win: _root
        }
    }

    // +---------------------------------------------------------------------
    // | Copy to other axes… (D-SENS-FLOW): a tick list of the other axes
    // | under the header button.

    SensitivityCopyPopup {
        id: _copyPopup
        win: _root
        anchorItem: _header.copyButton
    }

    // +---------------------------------------------------------------------
    // | Bind Button (S158): the next press of a stick button or key the input
    // | modules read (an unticked button isn't heard); a held Esc cancels.

    SensitivityPressPopup {
        id: _pressPopup
        win: _root
    }
}
