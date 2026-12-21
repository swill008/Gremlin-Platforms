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
    readonly property real _barsRoom: _graph.barsGap + _graph.barsWidth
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
    // | Pieces

    // A step's number in a filled circle.
    component StepBadge: Rectangle {
        property string number: ""
        implicitWidth: _root._badge
        implicitHeight: _root._badge
        radius: width / 2
        color: Style.accent
        Label {
            anchors.centerIn: parent
            text: parent.number
            font.bold: true
            color: Style.onColor
        }
    }

    // A step's name.
    component StepTitle: Label {
        font.bold: true
        font.pixelSize: Math.round(Style.fontSize * 1.25)
        color: Style.fgStrong
    }

    // A choice with an optional tooltip (S136).
    component Choice: RadioButton {
        property string tip: ""
        autoExclusive: false
        checkable: false
        ToolTip.visible: hovered && tip.length > 0
        ToolTip.text: tip
    }

    // One side of a joined two-button switch ([Basic][Advanced],
    // [Normal][Precision]): lit when chosen; its text in tint otherwise.
    component SegmentButton: Button {
        property color tint: Style.fg
        property string tip: ""
        highlighted: checked
        leftPadding: Style.dp(16)
        rightPadding: Style.dp(16)
        U.Universal.foreground: checked ? Style.onColor : tint
        ToolTip.visible: hovered && tip.length > 0
        ToolTip.text: tip
    }

    // A slider with its number box (one Undo step per drag or held arrow).
    component SliderRow: RowLayout {
        id: _sliderRow
        property string label: ""
        property string tip: ""
        property string field: ""
        property int from: 0
        property int to: 100
        property int value: 0
        property string unit: ""
        spacing: Style.dp(12)
        Label {
            Layout.preferredWidth: _root._choicesX - _root._indent - Style.dp(54)
            text: _sliderRow.label
        }
        Slider {
            objectName: "sensitivity_" + _sliderRow.field + "Slider"
            Layout.fillWidth: true
            Layout.minimumWidth: Style.dp(80)
            from: _sliderRow.from
            to: _sliderRow.to
            stepSize: 1
            snapMode: Slider.SnapAlways
            value: _sliderRow.value
            onMoved: {
                _root._set(_root._which + _sliderRow.field, Math.round(value))
                if (!pressed)
                    _root._commit()
            }
            onPressedChanged: if (!pressed) _root._commit()
            ToolTip.visible: hovered && !pressed
            ToolTip.text: _sliderRow.tip
        }
        SpinBox {
            objectName: "sensitivity_" + _sliderRow.field + "Box"
            Layout.preferredWidth: Style.dp(110)
            editable: true
            from: _sliderRow.from
            to: _sliderRow.to
            value: _sliderRow.value
            validator: RegularExpressionValidator { regularExpression: /-?\d{0,4}/ }
            readonly property bool held: up.pressed || down.pressed
            onValueModified: {
                _root._set(_root._which + _sliderRow.field, value)
                if (!held)
                    _root._commit()
            }
            onHeldChanged: if (!held) _root._commit()
            ToolTip.visible: hovered
            ToolTip.text: _sliderRow.tip
        }
        Label {
            Layout.preferredWidth: Style.dp(16)
            text: _sliderRow.unit
            color: Style.fgSoft
        }
    }

    // The Response Curve action's own editor (one owner for curves:
    // action_plugins/response_curve) on the edited Advanced curve, made
    // with its action set (the editor reads action.deadzone as it is made).
    // parts is which part of the editor this one shows (its partsShown):
    // "type" the curve-type row, "grid" the grid alone on the chart square,
    // "values" the Chosen Point and Deadzone rows; set as it is made, so it
    // never lays out as the whole editor. Every instance has the chart's
    // size, since each sets the model's widget size. Its height is
    // item.implicitHeight, never the Loader's: a cleared Loader keeps the
    // last item's implicit size.
    component CurveEditor: Loader {
        id: _editorLoader
        property var editor: null
        property string parts: "all"
        onEditorChanged: _load()
        Component.onCompleted: _load()
        function _load() {
            if (!editor || !editor.qmlPath) {
                setSource("")
                return
            }
            setSource(Qt.resolvedUrl(editor.qmlPath),
                      { action: editor, partsShown: parts })
        }
        // RestoreNone: the editor is replaced as a whole, so there is
        // nothing to restore.
        Binding {
            target: _editorLoader.item
            property: "fixedSize"
            restoreMode: Binding.RestoreNone
            value: _root._chartSize
            when: !!_editorLoader.item && _editorLoader.item.fixedSize !== undefined
        }
        // A finished edit ends one Undo step.
        Connections {
            target: _editorLoader.item
            ignoreUnknownSignals: true
            function onEditFinished() { _root._commit() }
        }
    }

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

            // The device's axes (opened for the whole device, 05 S155): a dot
            // on the ones with sensitivity, the name in italics and "edited"
            // on unsaved ones (D-NF2-UNSAVED-MARK); a click shows that axis
            // with its own kept edits (answer 3a).
            ColumnLayout {
                id: _axisList
                objectName: "sensitivityAxisList"
                visible: _root.deviceWide
                Layout.fillHeight: true
                Layout.preferredWidth: _root._axisListWidth
                Layout.maximumWidth: _root._axisListWidth
                Layout.margins: _root._margin
                Layout.rightMargin: Style.dp(12)
                spacing: Style.dp(10)

                Label {
                    text: "AXES"
                    font.bold: true
                    font.pixelSize: Math.round(Style.fontSize * 0.85)
                    color: Style.fgMuted
                }
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.min(_axisView.contentHeight + 2 * Style.dp(6),
                        _axisList.height - Style.dp(120))
                    color: Style.bgCard
                    border.color: Style.line
                    border.width: 1
                    radius: Style.dp(4)

                    ListView {
                        id: _axisView
                        objectName: "sensitivityAxes"
                        anchors.fill: parent
                        anchors.margins: Style.dp(6)
                        clip: true
                        model: _model.axes
                        ScrollBar.vertical: ScrollBar {}
                        delegate: ItemDelegate {
                            required property var modelData
                            objectName: "sensitivityAxis_" + modelData.key
                            actionId: "sensitivity.axis.pick"
                            width: ListView.view.width
                            highlighted: modelData.key === _model.inputKey
                            enabled: !_pressPopup.opened
                            onClicked: _root.act("axis.pick", { row: modelData.key })
                            contentItem: RowLayout {
                                spacing: Style.dp(10)
                                Label {
                                    text: modelData.name
                                    font.italic: !!modelData.edited
                                    elide: Text.ElideRight
                                    Layout.maximumWidth: Style.dp(130)
                                }
                                Label {
                                    objectName: "sensitivityAxisEdited_" + modelData.key
                                    visible: !!modelData.edited
                                    text: "edited"
                                    font.italic: true
                                    color: Style.warn
                                }
                                Item { Layout.fillWidth: true }
                                Rectangle {
                                    objectName: "sensitivityAxisDot_" + modelData.key
                                    visible: !!modelData.has
                                    implicitWidth: Style.dp(9)
                                    implicitHeight: Style.dp(9)
                                    radius: width / 2
                                    color: Style.accent
                                }
                            }
                        }
                    }
                }
                // The key to the marks.
                RowLayout {
                    Layout.topMargin: Style.dp(6)
                    spacing: Style.dp(8)
                    Rectangle {
                        implicitWidth: Style.dp(8)
                        implicitHeight: Style.dp(8)
                        radius: width / 2
                        color: Style.accent
                    }
                    Label {
                        objectName: "sensitivityAxisKey"
                        text: "Has sensitivity settings"
                        color: Style.fgMuted
                    }
                }
                RowLayout {
                    spacing: Style.dp(8)
                    Label {
                        text: "edited"
                        font.italic: true
                        color: Style.warn
                    }
                    Label {
                        objectName: "sensitivityAxisEditedKey"
                        text: "Not saved yet"
                        color: Style.fgMuted
                    }
                }
                Item { Layout.fillHeight: true }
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

                // The axis name, a one-line summary and Copy to other axes….
                ColumnLayout {
                    id: _header
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(28)
                        Label {
                            objectName: "sensitivityAxisName"
                            text: _root._axisName
                            font.bold: true
                            font.pixelSize: Math.round(Style.fontSize * 1.75)
                            color: Style.fgStrong
                        }
                        Label {
                            objectName: "sensitivitySummary"
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignBaseline
                            elide: Text.ElideRight
                            text: _root._summary
                            color: Style.fgMuted
                        }
                        // Greyed, with its reason as the tooltip, when the
                        // device has no other axis (a grey button takes no
                        // hover, so its frame reads it).
                        Item {
                            objectName: "sensitivityCopyFrame"
                            implicitWidth: _copyButton.implicitWidth
                            implicitHeight: _copyButton.implicitHeight
                            HoverHandler { id: _copyHover }
                            ToolTip.visible: _copyHover.hovered && _root._otherAxes.length === 0
                            ToolTip.text: "No other axes"
                            Button {
                                actionId: "sensitivity.copyTo.open"
                                id: _copyButton
                                objectName: "sensitivityCopyButton"
                                anchors.fill: parent
                                leftPadding: Style.dp(14)
                                rightPadding: Style.dp(14)
                                text: "Copy to other axes…  ▾"
                                enabled: _root._canEdit && _root._otherAxes.length > 0
                                onClicked: _root.act("copyTo.open")
                            }
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Style.line
                    }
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

                        // 1 Control style.
                        RowLayout {
                            id: _styleStep
                            objectName: "sensitivityControlStyle"
                            Layout.fillWidth: true
                            enabled: _root._editable
                            spacing: 0

                            StepBadge {
                                number: "1"
                                Layout.rightMargin: _root._indent - _root._badge
                            }
                            StepTitle {
                                Layout.preferredWidth: _root._choicesX - _root._indent
                                text: "Control style"
                            }
                            RowLayout {
                                spacing: Style.dp(40)
                                Choice {
                                    objectName: "sensitivityShapeCenter"
                                    text: "Center (sticks)"
                                    checked: _model.shape === "center"
                                    actionId: "sensitivity.shape.set"
                                    onClicked: _root.act("shape.set", { shape: "center" })
                                }
                                Choice {
                                    objectName: "sensitivityShapeOneEnd"
                                    text: "One end (throttles)"
                                    checked: _model.shape === "one-end"
                                    actionId: "sensitivity.shape.set"
                                    onClicked: _root.act("shape.set", { shape: "one-end" })
                                }
                            }
                            Item { Layout.fillWidth: true }
                        }

                        // 2 Curve: [Basic][Advanced] and, with Precision on,
                        // Editing [Normal][Precision] on its line.
                        RowLayout {
                            id: _curveHead
                            objectName: "sensitivityCurveStep"
                            Layout.fillWidth: true
                            spacing: 0
                            StepBadge {
                                number: "2"
                                Layout.rightMargin: _root._indent - _root._badge
                            }
                            StepTitle {
                                Layout.preferredWidth: _root._choicesX - _root._indent
                                text: "Curve"
                            }
                            // Basic ↔ Advanced at once, for the curve being
                            // edited (_setKind).
                            Row {
                                objectName: "sensitivityCurveKind"
                                enabled: _root._editable
                                SegmentButton {
                                    actionId: "sensitivity.kind.set"
                                    objectName: "sensitivityKindBasic"
                                    tip: "Curvature and Output range, or a Start from pick."
                                    text: "Basic"
                                    checked: _root._basicNow
                                    onClicked: _root.act("kind.set", {kind: "basic"})
                                }
                                SegmentButton {
                                    actionId: "sensitivity.kind.set"
                                    objectName: "sensitivityKindAdvanced"
                                    tip: "Your own points, curve type and deadzone."
                                    text: "Advanced"
                                    checked: !_root._basicNow
                                    onClicked: _root.act("kind.set", {kind: "advanced"})
                                }
                            }
                            // Which curve the Curve step changes (usable
                            // while the profile runs: it only picks what is
                            // shown). Or click a curve on the chart.
                            RowLayout {
                                id: _editingChoice
                                objectName: "sensitivityCurveChoice"
                                visible: _model.precisionOn
                                Layout.leftMargin: Style.dp(56)
                                spacing: Style.dp(12)
                                readonly property string tip:
                                    "Choose which curve the Curve step changes, or click a curve on the chart."
                                Label {
                                    text: "Editing"
                                    color: Style.fgMuted
                                }
                                Row {
                                    SegmentButton {
                                        actionId: "sensitivity.editing.set"
                                        objectName: "sensitivityEditNormal"
                                        tip: _editingChoice.tip
                                        text: "Normal"
                                        tint: Style.accent
                                        checked: _root._which === "normal"
                                        onClicked: _root.act("editing.set", {which: "normal"})
                                    }
                                    SegmentButton {
                                        actionId: "sensitivity.editing.set"
                                        objectName: "sensitivityEditPrecision"
                                        tip: _editingChoice.tip
                                        text: "Precision"
                                        tint: _root._precisionColor
                                        checked: _root._which === "precision"
                                        onClicked: _root.act("editing.set", {which: "precision"})
                                    }
                                }
                            }
                            Item { Layout.fillWidth: true }
                        }

                        // Under the step line: the picks and Gentle at
                        // (Basic) or the editor's curve-type row (Advanced),
                        // in the same height, so the chart never moves.
                        Item {
                            id: _curveTools
                            objectName: "sensitivityCurveTools"
                            Layout.fillWidth: true
                            Layout.leftMargin: _root._indent
                            implicitHeight: Math.max(_basicTools.implicitHeight,
                                _typePart.item ? _typePart.item.implicitHeight : 0)

                            Item {
                                anchors.fill: parent
                                visible: _root._basicNow
                                ColumnLayout {
                                    id: _basicTools
                                    width: parent.width
                                    enabled: _root._editable
                                    spacing: Style.dp(12)

                                    // Start from (S155; code still says quick
                                    // picks): the pick these values match is lit.
                                    Flow {
                                        objectName: "sensitivityStartFrom"
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        Layout.leftMargin: _root._choicesX - _root._indent
                                        spacing: Style.dp(8)
                                        Repeater {
                                            model: ["Linear", "Gentle", "Very gentle", "Half speed"]
                                            Button {
                                                actionId: "sensitivity.pick"
                                                required property string modelData
                                                objectName: "sensitivity_" + _root._which + "Pick_" + modelData.replace(" ", "_")
                                                text: modelData
                                                highlighted: (_root._which === "precision"
                                                    ? _model.precisionPick : _model.normalPick) === modelData
                                                onClicked: _root.act("pick", {row: modelData})
                                            }
                                        }
                                    }
                                    // None for either style; Center for Center,
                                    // Start and End for One end. A pick above
                                    // Linear turns None off (S155).
                                    RowLayout {
                                        spacing: 0
                                        Label {
                                            Layout.preferredWidth: _root._choicesX - _root._indent
                                            text: "Gentle at"
                                            color: Style.fgMuted
                                        }
                                        RowLayout {
                                            id: _gentleRow
                                            objectName: "sensitivityGentleAt"
                                            spacing: Style.dp(40)
                                            Repeater {
                                                model: [
                                                    { key: "none", text: "None", style: "" },
                                                    { key: "center", text: "Center", style: "center" },
                                                    { key: "start", text: "Start", style: "one-end" },
                                                    { key: "end", text: "End", style: "one-end" }
                                                ]
                                                Choice {
                                                    required property var modelData
                                                    objectName: "sensitivityGentle" + modelData.text
                                                    visible: modelData.style === "" || modelData.style === _model.shape
                                                    text: modelData.text
                                                    checked: _model.gentle === modelData.key
                                                    actionId: "sensitivity.gentle.set"
                                                    onClicked: _root.act("gentle.set", { at: modelData.key })
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            CurveEditor {
                                id: _typePart
                                objectName: "sensitivityCurveEditorType"
                                parts: "type"
                                visible: !_root._basicNow
                                enabled: _root._editable
                                x: _root._choicesX - _root._indent
                                width: Math.max(0, parent.width - x)
                                height: item ? item.implicitHeight : 0
                                editor: _root._advancedEditor
                            }
                        }

                        // The chart with the bars, and the Stick Position
                        // table beside it (always: the window's smallest
                        // width keeps the room).
                        Row {
                            id: _chartRow
                            objectName: "sensitivityChartArea"
                            Layout.leftMargin: _root._indent
                            spacing: _root._tableGap

                            Item {
                                id: _chartBlock
                                objectName: "sensitivityChartBlock"
                                width: _graph.implicitWidth
                                height: _graph.implicitHeight

                                SensitivityWindowGraph {
                                    id: _graph
                                    objectName: "sensitivityGraphPart"
                                    // Over the Advanced editor's grid: the live
                                    // dots show on it too.
                                    z: 1
                                    size: _root._chartSize
                                    normalValues: _model.graphNormal
                                    precisionValues: _model.graphPrecision
                                    showPrecision: _model.precisionOn
                                    editing: _root._which
                                    // Advanced: the editor's grid lies on the square.
                                    chartShown: _root._basicNow
                                    liveValue: _model.liveValue
                                    outputValue: _model.outputNow
                                    shape: _model.shape
                                    dotOnPrecision: _model.precisionLive === "on"
                                    barsTip: _root._previewTip
                                    outputTip: _model.outputTip
                                    dotTip: _root._dotTip
                                    // A click on the faint curve edits it.
                                    onCurveClicked: function(which) { _root.editing = which }
                                }

                                // The chart's tooltip (D-SENS-TOOLTIPS): what the
                                // dot is. Only over the square (the bars and
                                // dots keep their own).
                                Item {
                                    objectName: "sensitivityChartTip"
                                    width: _root._chartSize
                                    height: _root._chartSize
                                    z: -1
                                    HoverHandler { id: _chartHover }
                                    ToolTip.visible: _chartHover.hovered
                                    ToolTip.text: "Move the stick and the gold dot shows where it is on the curve."
                                }

                                // Advanced: the Response Curve editor's grid
                                // alone, on the chart square; its other rows are
                                // above and under the chart.
                                CurveEditor {
                                    id: _gridEditor
                                    objectName: "sensitivityCurveEditorGrid"
                                    parts: "grid"
                                    enabled: _root._editable
                                    visible: !_root._basicNow
                                    editor: _root._advancedEditor
                                    x: item && item.gridRect ? -item.gridRect.x : 0
                                    y: item && item.gridRect ? -item.gridRect.y : 0
                                    width: item ? item.implicitWidth : 0
                                    height: item ? item.implicitHeight : 0
                                }
                                // RestoreNone: the editor is replaced as a whole,
                                // so there is nothing to restore.
                                // The window's two dots stand for the editor's one.
                                Binding {
                                    target: _gridEditor.item
                                    property: "liveDotShown"
                                    restoreMode: Binding.RestoreNone
                                    value: false
                                    when: !!_gridEditor.item && _gridEditor.item.liveDotShown !== undefined
                                }
                                // The window's menu rows after the editor's own (A30).
                                Binding {
                                    target: _gridEditor.item
                                    property: "extraActions"
                                    restoreMode: Binding.RestoreNone
                                    value: _root._windowActions
                                    when: !!_gridEditor.item && _gridEditor.item.extraActions !== undefined
                                }
                            }

                            // Stick Position, beside the chart (S155): the
                            // output at 25 / 50 / 75 / 100 % of the stick, one
                            // row per curve; then the colour key.
                            ColumnLayout {
                                id: _readouts
                                objectName: "sensitivityReadouts"
                                width: _root._tableWidth
                                spacing: Style.dp(10)

                                Label {
                                    objectName: "sensitivityStickHeading"
                                    Layout.topMargin: Style.dp(24)
                                    text: "Stick Position"
                                    font.bold: true
                                    color: Style.fgStrong
                                }
                                GridLayout {
                                    id: _stickTable
                                    objectName: "sensitivityStickTable"
                                    columns: 5
                                    columnSpacing: _root._tableColumnGap
                                    rowSpacing: Style.dp(10)

                                    Label {
                                        Layout.preferredWidth: _root._tableNameWidth
                                        text: "Stick"
                                        color: Style.fgMuted
                                    }
                                    Repeater {
                                        model: ["25 %", "50 %", "75 %", "100 %"]
                                        Label {
                                            required property string modelData
                                            Layout.preferredWidth: _root._tableValueWidth
                                            color: Style.fgMuted
                                            text: modelData
                                        }
                                    }
                                    Repeater {
                                        model: _root._stickCells
                                        Label {
                                            required property var modelData
                                            objectName: modelData.name
                                            color: modelData.tint
                                            text: modelData.text
                                        }
                                    }
                                }
                                // The key: the curves' colours (Precision only
                                // while it is on).
                                Flow {
                                    id: _key
                                    objectName: "sensitivityGraphKey"
                                    Layout.fillWidth: true
                                    Layout.topMargin: Style.dp(10)
                                    spacing: Style.dp(16)
                                    HoverHandler { id: _keyHover }
                                    ToolTip.visible: _keyHover.hovered
                                    ToolTip.text: _root._dotTip

                                    Row {
                                        spacing: Style.dp(6)
                                        Rectangle {
                                            width: Style.dp(18); height: Style.dp(2)
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: _graph.normalColor
                                        }
                                        Label { text: "Normal"; color: Style.fgSoft }
                                    }
                                    Row {
                                        objectName: "sensitivityKeyPrecision"
                                        visible: _model.precisionOn
                                        spacing: Style.dp(6)
                                        Rectangle {
                                            width: Style.dp(18); height: Style.dp(2)
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: _graph.precisionColor
                                        }
                                        Label { text: "Precision"; color: Style.fgSoft }
                                    }
                                    Row {
                                        spacing: Style.dp(6)
                                        Rectangle {
                                            width: Style.dp(18); height: Style.dp(1)
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: Style.fgMuted
                                        }
                                        Label { text: "Unchanged"; color: Style.fgSoft }
                                    }
                                }
                            }
                        }

                        // Under the chart: Curvature and Output range (Basic).
                        ColumnLayout {
                            id: _fineTune
                            objectName: "sensitivityFineTune"
                            Layout.fillWidth: true
                            Layout.leftMargin: _root._indent
                            visible: _root._basicNow
                            enabled: _root._editable
                            spacing: Style.dp(8)
                            // Curvature is always lit in Basic: moving it turns
                            // Gentle at on.
                            SliderRow {
                                Layout.fillWidth: true
                                label: "Curvature"
                                tip: _root._curvatureTip
                                field: "Curvature"
                                from: -100
                                to: 100
                                value: _root._which === "precision"
                                    ? _model.precisionCurvature : _model.normalCurvature
                            }
                            SliderRow {
                                Layout.fillWidth: true
                                label: "Output range"
                                tip: _root._outputTip
                                field: "Output"
                                from: 10
                                to: 100
                                unit: "%"
                                value: _root._which === "precision"
                                    ? _model.precisionOutput : _model.normalOutput
                            }
                        }

                        // Under the chart: the editor's Chosen Point and
                        // Deadzone (Advanced).
                        CurveEditor {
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

                        // 3 Precision mode: one switch on the step's line;
                        // while on, the precision button with Bind Button, then
                        // Hold / Toggle.
                        ColumnLayout {
                            id: _precisionStep
                            objectName: "sensitivityPrecisionRow"
                            Layout.fillWidth: true
                            Layout.topMargin: Style.dp(6)
                            spacing: Style.dp(12)

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 0
                                StepBadge {
                                    number: "3"
                                    Layout.rightMargin: _root._indent - _root._badge
                                }
                                StepTitle {
                                    Layout.preferredWidth: _root._choicesX - _root._indent
                                    text: "Precision mode"
                                }
                                Switch {
                                    actionId: "sensitivity.precision.set"
                                    id: _precisionSwitch
                                    objectName: "sensitivityPrecisionSwitch"
                                    enabled: _root._editable
                                    text: checked ? "On" : "Off"
                                    checked: _model.precisionOn
                                    onToggled: _root.act("precision.set", {on: checked})
                                    ToolTip.visible: hovered
                                    ToolTip.text: "This is optional. It adds a second curve that's used while the precision button is on."
                                }
                                Item { Layout.fillWidth: true }
                            }

                            ColumnLayout {
                                id: _precisionSection
                                objectName: "sensitivityPrecisionSection"
                                visible: _model.precisionOn
                                Layout.leftMargin: _root._choicesX
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                spacing: Style.dp(12)

                                RowLayout {
                                    enabled: _root._editable
                                    spacing: Style.dp(12)
                                    Label {
                                        objectName: "sensitivityPrecisionLabel"
                                        text: "Precision button"
                                    }
                                    Rectangle {
                                        implicitWidth: Style.dp(220)
                                        implicitHeight: _pressButton.implicitHeight
                                        color: "transparent"
                                        border.color: Style.lineStrong
                                        border.width: Style.dp(1)
                                        Label {
                                            objectName: "sensitivityButtonText"
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter
                                            anchors.margins: Style.dp(8)
                                            elide: Text.ElideRight
                                            text: _model.buttonText.length ? _model.buttonText : "None"
                                            color: _model.buttonText.length ? Style.fg : Style.fgMuted
                                        }
                                    }
                                    Button {
                                        actionId: "sensitivity.button.bind"
                                        id: _pressButton
                                        objectName: "sensitivityPressButton"
                                        text: "Bind Button"
                                        // Lit while the missing button keeps Save off.
                                        highlighted: _root._needsButton
                                        onClicked: _root.act("button.bind")
                                    }
                                    // Why Save is grey, where it is fixed
                                    // (D-SENS-CLEANUP 2a).
                                    Label {
                                        objectName: "sensitivityNeededToSave"
                                        visible: _root._needsButton
                                        Layout.leftMargin: Style.dp(6)
                                        text: "Needed to save"
                                        color: Style.warn
                                    }
                                }
                                RowLayout {
                                    enabled: _root._editable
                                    spacing: Style.dp(32)
                                    Choice {
                                        id: _holdRadio
                                        objectName: "sensitivityWorksHeld"
                                        tip: "Hold gives precision while you hold the button down. Toggle turns it on with one press and off with the next."
                                        text: "Hold"
                                        checked: _model.works === "held"
                                        actionId: "sensitivity.works.set"
                                        onClicked: _root.act("works.set", { works: "held" })
                                    }
                                    Choice {
                                        objectName: "sensitivityWorksSwitched"
                                        tip: _holdRadio.tip
                                        text: "Toggle"
                                        checked: _model.works === "switched"
                                        actionId: "sensitivity.works.set"
                                        onClicked: _root.act("works.set", { works: "switched" })
                                    }
                                }
                            }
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
        RowLayout {
            id: _bottomBar
            Layout.fillWidth: true
            Layout.margins: _root._margin
            spacing: Style.dp(12)

            Label {
                id: _saveNoteLabel
                objectName: "sensitivitySaveNote"
                readonly property real room: _root._axisListWidth + Style.dp(24) + 1
                Layout.preferredWidth: _root.deviceWide ? room : implicitWidth
                Layout.maximumWidth: _root.deviceWide ? room : Style.dp(420)
                // Room for two lines always: the bar keeps its height.
                Layout.preferredHeight: 2 * Math.ceil(_noteMetrics.height)
                verticalAlignment: Text.AlignVCenter
                FontMetrics {
                    id: _noteMetrics
                    font: _saveNoteLabel.font
                }
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
                text: _root._saveNote.length ? _root._saveNote : "Save saves every axis you've edited."
                color: _root._saveNote.length ? Style.warn : Style.fgMuted
            }
            // Grey when the axis has no saved sensitivity or the profile runs.
            Button {
                actionId: "sensitivity.remove"
                id: _removeButton
                objectName: "sensitivityRemove"
                enabled: _model.hasSensitivity && !_model.running
                text: "Remove from " + (_root._axisName.length ? _root._axisName : "this axis")
                onClicked: _root.act("remove")
            }
            Item { Layout.fillWidth: true }
            // With unsaved edits it asks first (onClosing).
            Button {
                actionId: "sensitivity.cancel"
                objectName: "sensitivityCancel"
                text: "Cancel"
                leftPadding: Style.dp(24)
                rightPadding: Style.dp(24)
                onClicked: _root.act("cancel")
            }
            Button {
                actionId: "sensitivity.save"
                id: _saveButton
                objectName: "sensitivitySave"
                leftPadding: Style.dp(28)
                rightPadding: Style.dp(28)
                text: "Save"
                font.bold: true
                highlighted: true
                enabled: _model.canSave && !_model.running
                onClicked: _root.act("save")
            }
        }
    }

    // +---------------------------------------------------------------------
    // | Copy to other axes… (D-SENS-FLOW): a tick list of the other axes
    // | under the header button.

    Popup {
        id: _copyPopup
        objectName: "sensitivityCopyPopup"
        parent: _copyButton
        x: _copyButton.width - width
        y: _copyButton.height + Style.dp(6)
        width: Math.max(Style.dp(390), _copyButton.width)
        padding: Style.dp(14)
        background: Rectangle {
            color: Style.bgCard
            border.color: Style.accent
            border.width: 1
            radius: Style.dp(4)
        }

        contentItem: ColumnLayout {
            spacing: Style.dp(6)
            Label {
                objectName: "sensitivityCopyTitle"
                Layout.bottomMargin: Style.dp(4)
                text: "Copy " + (_root._axisName.length ? _root._axisName : "this axis") + "'s settings to:"
                font.bold: true
                color: Style.fgStrong
            }
            Repeater {
                model: _root._otherAxes
                RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    CheckBox {
                        actionId: "sensitivity.copyTo.tick"
                        objectName: "sensitivityCopyTo_" + modelData.key
                        Layout.preferredWidth: Style.dp(160)
                        text: modelData.name
                        checked: !!_root._copyTicks[modelData.key]
                        onToggled: _root.act("copyTo.tick", {row: modelData.name, on: checked})
                    }
                    Label {
                        objectName: "sensitivityCopyEdited_" + modelData.key
                        visible: !!modelData.edited
                        text: "edited"
                        color: Style.warn
                        font.pixelSize: Math.round(Style.fontSize * 0.9)
                    }
                    Item { Layout.fillWidth: true }
                    Label {
                        objectName: "sensitivityCopyReplaced_" + modelData.key
                        visible: !!modelData.has
                        text: "● Its own settings will be replaced"
                        color: Style.fgMuted
                        font.pixelSize: Math.round(Style.fontSize * 0.85)
                    }
                }
            }
            // What Copy does is its tooltip (D-SENS-TOOLTIPS); the frame reads
            // the hover while the button is grey.
            Item {
                objectName: "sensitivityCopyGoFrame"
                Layout.topMargin: Style.dp(8)
                Layout.alignment: Qt.AlignRight
                implicitWidth: _copyGo.implicitWidth
                implicitHeight: _copyGo.implicitHeight
                HoverHandler { id: _copyGoHover }
                ToolTip.visible: _copyGoHover.hovered
                ToolTip.text: "Axes you copy to count as edited until you choose Save."
                Button {
                    actionId: "sensitivity.copyTo.go"
                    id: _copyGo
                    objectName: "sensitivityCopyGo"
                    anchors.fill: parent
                    leftPadding: Style.dp(20)
                    rightPadding: Style.dp(20)
                    text: "Copy"
                    font.bold: true
                    highlighted: true
                    enabled: {
                        for (var k in _root._copyTicks) {
                            if (_root._copyTicks[k])
                                return _root._canEdit
                        }
                        return false
                    }
                    onClicked: _root.act("copyTo.go")
                }
            }
        }
    }

    // +---------------------------------------------------------------------
    // | Bind Button (S158): the next press of a stick button or key the input
    // | modules read (an unticked button isn't heard); a held Esc cancels.

    Connections {
        target: _root._model
        function onCaptureDone(ok) {
            _pressPopup.close()
            if (ok)
                _root._commit()
        }
    }

    Popup {
        id: _pressPopup
        objectName: "sensitivityPressPopup"
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        width: Math.min(Style.dp(360), _root.width - Style.dp(24))
        dim: true
        modal: true
        focus: true
        closePolicy: Popup.NoAutoClose
        onAboutToShow: _root._model.startCapture()
        onOpened: _escCatcher.forceActiveFocus()
        // Closed some other way (the window closing): stop listening.
        onClosed: {
            _escHold.stop()
            if (_root._model.capturing)
                _root._model.cancelCapture()
        }

        // Esc held 1 s cancels (a tap does nothing; auto-repeat is ignored).
        // Read through the window's focus: the model hears only the input
        // modules' claimed buttons and keys.
        Timer {
            id: _escHold
            objectName: "sensitivityEscHold"
            interval: 1000
            repeat: false
            onTriggered: {
                if (_root._model.capturing)
                    _root._model.cancelCapture()
                _pressPopup.close()
            }
        }

        contentItem: Item {
            id: _escCatcher
            objectName: "sensitivityEscCatcher"
            focus: true
            implicitWidth: _pressColumn.implicitWidth
            implicitHeight: _pressColumn.implicitHeight

            Keys.onPressed: function(event) {
                if (event.key !== Qt.Key_Escape)
                    return
                event.accepted = true
                if (!event.isAutoRepeat && !_escHold.running)
                    _escHold.start()
            }
            Keys.onReleased: function(event) {
                if (event.key !== Qt.Key_Escape)
                    return
                event.accepted = true
                if (!event.isAutoRepeat)
                    _escHold.stop()
            }
            ColumnLayout {
                id: _pressColumn
                width: parent.width
                Label {
                    id: _prompt
                    objectName: "sensitivityPressPrompt"
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Press a key or button. To stop, hold Esc."
                }
                Button {
                    actionId: "sensitivity.press.cancel"
                    objectName: "sensitivityPressCancel"
                    text: "Cancel"
                    Layout.alignment: Qt.AlignHCenter
                    // Closing the popup stops the capture (onClosed).
                    onClicked: _root.act("press.cancel")
                }
            }
        }
    }
}
