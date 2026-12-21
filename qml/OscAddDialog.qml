// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The OSC Add window (D-09-OSC-INPUT): one OSC input with its settings.
// Typed, Listen and Bulk capture all use the settings chosen here. Encoder
// mode (D-09-OSC-ENCODER) adds format, output and step size / pulse delay.
// openWith() opens it filled in for a new input (the OSC Monitor's Add as
// Input…). The OSC page opens it with openForKeys() to edit one or several
// inputs (OX6, 09 S146): a setting they don't share starts blank, and OK sends only the
// settings changed here, through the page's applySettings (one Undo step).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import "control_menu.js" as ControlMenu
import Gremlin.UI

Popup {
    id: _root

    property var deviceModel: null
    property string lastParameters: ""
    property string lastSource: ""
    property bool closeOnCapture: true
    // The page's inputs edited (openForKeys): their row keys, and
    // function(keys, changed) -> "" or the error (OscLayoutModel.applySettings).
    property var editKeys: []
    property var applySettings: null
    // settings() as the window opened on keys; OK sends what differs from it.
    property var _startSettings: null
    // The settings the inputs don't share (shown blank): {key: true}.
    // No {} here: a literal is a binding, and the window assigns it
    // (qt.qml.binding.removal); null = nothing differs.
    property var differs: null
    readonly property bool editingMany: editKeys.length > 1
    readonly property bool editing: editKeys.length > 0
    // The values of the last captured message (P1..Pn).
    readonly property var capturedValues: _splitValues(lastParameters)
    // Source choices: the captured values, or as many as the edited input needs.
    property int _extraSources: 0
    readonly property int sourceCount: Math.max(capturedValues.length, _extraSources)
    property int sourceIndex: 0
    // trigger as loaded for an edit (false is kept when the box stays off).
    property var _loadedTrigger: null
    // The address Bulk capture put in the box: it is in the list already, so OK only closes.
    property string _bulkAddress: ""
    // An input with actions keeps its type (axis or button): "" / "axis" / "button".
    property string lockedKind: ""
    // Every change to the window's settings (pushed to the model while listening).
    readonly property var currentSettings: settings()

    readonly property string buttonHelpText: "The input presses when the value is anything but 0 and releases when it is 0.\nA message with no value presses the input, then releases it after the delay.\nUse this mode to press buttons from OSC messages."
    readonly property string axisHelpText: "The value is used as the axis position.\nValues from Min to Max are scaled to the range -1.0 to 1.0."
    readonly property string changeHelpText: "The input presses when the value at the source changes, then releases after the delay."
    readonly property string encoderHelpText: "Each message is one turn of the encoder.\nAxis: each turn moves the axis by the step size, up for clockwise and down for counter-clockwise.\nPulses: each turn in the chosen direction presses the button, then releases it after the delay.\nAuto works out the format from the values it receives."

    signal accepted(var settings)

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    padding: Style.dp(20)
    width: Style.dp(860)

    // The Rust OscSettingsInfo (Gremlin.Backend); lives as long as this popup.
    readonly property OscSettingsInfo _oscInfo: OscSettingsInfo {}

    // Acceleration (09 S164): turning fast multiplies the step or the pulses.
    component AccelBox: RowLayout {
        spacing: Style.dp(8)
        property alias box: _accelBox
        property var labels: []
        property int chosen: 0
        signal picked(int index)
        Label {
            text: "Acceleration:"
            Layout.leftMargin: Style.dp(12)
        }
        ComboBox {
            id: _accelBox
            objectName: "oscAcceleration"
            model: parent.labels
            currentIndex: parent.chosen
            displayText: currentIndex < 0 ? "Differs" : currentText
            implicitWidth: Style.dp(120)
            onActivated: (index) => parent.picked(index)
            PointerTip {
                text: "Turning fast multiplies the step size or the number of pulses, up to 8 times. When this is off, every turn counts once."
                show: parent.hovered
            }
        }
    }
    readonly property OscBulkCapture _bulk:
        ModelFactory.create("OscBulkCapture", _root)

    // A Device Mapping Editor card (osc_style.md): card fill, strong line, round corners.
    background: Rectangle {
        color: Style.bgCard
        border.color: Style.lineStrong
        border.width: 1
        radius: Style.dp(8)
    }

    // The action list (13 S119): this window's actions, declared under the
    // window's token (the window sets `_actions`); gone when it unloads.
    property string _actionOwner: ""
    readonly property var _hostWindow: _root.parent ? _root.parent.Window.window : null
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_hostWindow, "osc.addDialog", [
            { id: "osc.add.listen", text: "Listen", page: "osc",
              enabled: function() { return opened && !editing },
              reason: function() { return opened ? "Editing an input does not listen." : "The Add window is not open." },
              run: function() { startListen() } },
            { id: "osc.add.bulkCapture", text: "Bulk capture", page: "osc",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return _bulkCapture.checked },
              enabled: function() { return opened && !editing },
              reason: function() { return opened ? "Editing an input does not listen." : "The Add window is not open." },
              run: function(a) { _bulkCapture.checked = !!a.on } },
            { id: "osc.add.ok", text: "OK", page: "osc",
              enabled: function() { return opened },
              reason: function() { return "The Add window is not open." },
              run: function() { accept() } },
            { id: "osc.add.cancel", text: "Cancel", page: "osc",
              enabled: function() { return opened },
              reason: function() { return "The Add window is not open." },
              run: function() { close() } }
        ])
    }
    on_HostWindowChanged: _declareActions()
    Connections {
        target: _root._hostWindow
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onCompleted: _declareActions()
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    function _splitValues(text) {
        var t = String(text || "").trim()
        if (!t.length)
            return []
        return t.split(",").map(function(v) { return v.trim() })
    }

    function resetFields() {
        editKeys = []
        _startSettings = null
        differs = ({})
        _cmd.text = ""
        lastParameters = ""
        lastSource = ""
        closeOnCapture = true
        _extraSources = 0
        sourceIndex = 0
        _loadedTrigger = null
        lockedKind = ""
        _modeButton.checked = true
        _messageOnly.checked = true
        _data.text = ""
        _rangeMin.text = "0"
        _rangeMax.text = "1"
        _triggerOn.checked = false
        _delay.text = "250"
        _encFormatAuto.checked = true
        _encStep.text = "0.05"
        _encOutAxis.checked = true
        _encDelay.text = "100"
        accelIndex = 0
        _dzLow.text = "0"
        _dzHigh.text = "0"
        _shapingAll = false
        _bulkAddress = ""
        _message.clear()
    }

    // A new input filled in from a settings map (the shape
    // osc_device_model.settings_of gives); OK adds it.
    function openWith(s) {
        resetFields()
        _fill(s || {})
        open()
    }

    function _same(a, b) {
        return JSON.stringify(a === undefined ? null : a) === JSON.stringify(b === undefined ? null : b)
    }

    // The page's inputs (OX6, 09 S146): keys and their shared settings
    // (OscLayoutModel.editSettingsFor: a setting that differs is "" and
    // named in "mixed"; "locked": any of them has actions).
    function openForKeys(keys, shared) {
        resetFields()
        if (!keys || keys.length === 0)
            return false
        var st = Object.assign({}, shared || {})
        var diff = {}
        var mixed = st.mixed || []
        for (var i = 0; i < mixed.length; i++)
            diff[mixed[i]] = true
        var locked = !!st.locked
        st.locked = false
        _fill(st)
        // An input with actions keeps its kind (S16a); inputs of both kinds
        // (or of a kind not known here) keep their modes.
        if (locked) {
            var encAxis = st.mode === "encoder" && st.enc_output === "axis"
            if (diff.mode || (st.mode === "encoder" && diff.enc_output))
                lockedKind = "mixed"
            else
                lockedKind = (st.mode === "axis" || encAxis) ? "axis" : "button"
        }
        if (diff.mode)
            _modeChange.checked = _modeButton.checked = _modeAxis.checked = _modeEncoder.checked = false
        if (diff.cmd_mode)
            _messageOnly.checked = _messageData.checked = false
        if (diff.data)
            _data.text = ""
        if (diff.source)
            sourceIndex = -1
        if (diff.range_min)
            _rangeMin.text = ""
        if (diff.range_max)
            _rangeMax.text = ""
        if (diff.trigger)
            _triggerOn.checked = false
        if (diff.delay_ms) {
            _delay.text = ""
            _encDelay.text = ""
        }
        if (diff.enc_format)
            _encFormatAuto.checked = _encFormatDirection.checked = _encFormatSigned.checked = false
        if (diff.enc_step)
            _encStep.text = ""
        if (diff.enc_output)
            _encOutAxis.checked = _encOutCw.checked = _encOutCcw.checked = false
        if (diff.enc_accel)
            accelIndex = -1
        if (diff.deadzone_low)
            _dzLow.text = ""
        if (diff.deadzone_high)
            _dzHigh.text = ""
        // Shaping shows only when every chosen input is an axis input.
        _shapingAll = st.shaping === true
        differs = diff
        editKeys = keys.slice()
        _startSettings = settings()
        open()
        return true
    }

    // What OK sends for the page's inputs: only the settings changed since
    // the window opened (the address is changed with Change Address…).
    function changedSettings() {
        var now = settings()
        var out = {}
        if (!_startSettings)
            return out
        for (var key in now) {
            if (key === "address")
                continue
            if (!_same(now[key], _startSettings[key]))
                out[key] = now[key]
        }
        return out
    }

    function _fill(st) {
        _cmd.text = st.address || ""
        if (st.enc_format === "direction")
            _encFormatDirection.checked = true
        else if (st.enc_format === "signed")
            _encFormatSigned.checked = true
        if (st.enc_step !== undefined && st.enc_step !== null)
            _encStep.text = String(st.enc_step)
        var accel = encAccelValues.indexOf(String(st.enc_accel || "off"))
        accelIndex = accel >= 0 ? accel : 0
        if (st.deadzone_low !== undefined && st.deadzone_low !== null && st.deadzone_low !== "")
            _dzLow.text = String(st.deadzone_low)
        if (st.deadzone_high !== undefined && st.deadzone_high !== null && st.deadzone_high !== "")
            _dzHigh.text = String(st.deadzone_high)
        if (st.enc_output === "pulse_cw")
            _encOutCw.checked = true
        else if (st.enc_output === "pulse_ccw")
            _encOutCcw.checked = true
        if (st.mode === "encoder") {
            _modeEncoder.checked = true
            if (st.delay_ms !== undefined && st.delay_ms !== null)
                _encDelay.text = String(st.delay_ms)
        } else if (st.mode === "axis")
            _modeAxis.checked = true
        else if (st.mode === "change")
            _modeChange.checked = true
        else
            _modeButton.checked = true
        var data = st.data || []
        if (st.cmd_mode === "data")
            _messageData.checked = true
        _data.text = data.join(", ")
        sourceIndex = st.source || 0
        _extraSources = Math.max(data.length, sourceIndex > 0 ? sourceIndex + 1 : 0)
        _rangeMin.text = st.range_min !== undefined && st.range_min !== null ? String(st.range_min) : "0"
        _rangeMax.text = st.range_max !== undefined && st.range_max !== null ? String(st.range_max) : "1"
        _loadedTrigger = st.trigger === undefined ? null : st.trigger
        _triggerOn.checked = st.trigger === true
        if (st.delay_ms !== undefined && st.delay_ms !== null)
            _delay.text = String(st.delay_ms)
    }

    function selectedMode() {
        if (_modeAxis.checked)
            return "axis"
        if (_modeChange.checked)
            return "change"
        if (_modeEncoder.checked)
            return "encoder"
        if (_modeButton.checked || !editingMany)
            return "button"
        return ""
    }

    function encoderFormat() {
        if (_encFormatDirection.checked)
            return "direction"
        if (_encFormatSigned.checked)
            return "signed"
        if (_encFormatAuto.checked || !editingMany)
            return "auto"
        return ""
    }

    function encoderOutput() {
        if (_encOutCw.checked)
            return "pulse_cw"
        if (_encOutCcw.checked)
            return "pulse_ccw"
        if (_encOutAxis.checked || !editingMany)
            return "axis"
        return ""
    }

    // Encoder acceleration presets (09 S164): stored value, shown text.
    readonly property var encAccelValues: ["off", "low", "medium", "high"]
    readonly property var encAccelLabels: ["Off", "Low", "Medium", "High"]

    // The chosen preset (-1: differs on several inputs, none chosen). Shown
    // next to Step size (axis output) or Release after (pulses).
    property int accelIndex: 0

    function encoderAccel() {
        if (accelIndex >= 0)
            return encAccelValues[accelIndex]
        return editingMany ? "" : "off"
    }

    // Axis shaping (09 S161): the centre deadzone shows for an axis and an
    // encoder's axis output; on several inputs only when all are axis inputs.
    property bool _shapingAll: false
    readonly property bool shapingShown: editKeys.length > 0 ? _shapingAll
        : (_modeAxis.checked || (_modeEncoder.checked && _encOutAxis.checked))

    function _dzError(text, low) {
        var t = String(text).trim()
        if (!t.length)
            return ""
        var v = Number(t)
        if (low && (isNaN(v) || v < -0.99 || v > 0))
            return "Deadzone low must be a number from -0.99 to 0."
        if (!low && (isNaN(v) || v < 0 || v > 0.99))
            return "Deadzone high must be a number from 0 to 0.99."
        return ""
    }

    // A blank value is 0, or on several inputs keeps each input's own.
    function deadzoneError() {
        if (!shapingShown)
            return ""
        return _dzError(_dzLow.text, true) || _dzError(_dzHigh.text, false)
    }

    function _dzValue(text) {
        var t = String(text).trim()
        if (!t.length || isNaN(Number(t)))
            return editingMany ? "" : 0
        return Number(t)
    }

    readonly property bool encoderPulses: _modeEncoder.checked && (_encOutCw.checked || _encOutCcw.checked)

    // An encoder on a locked input keeps its kind: axis output, or pulses.
    function fitEncoderOutput() {
        if (lockedKind === "mixed")
            return
        if (lockedKind === "axis")
            _encOutAxis.checked = true
        else if (lockedKind === "button" && _encOutAxis.checked)
            _encOutCw.checked = true
    }

    function stepError() {
        if (!_modeEncoder.checked)
            return ""
        if (editingMany && !_encStep.text.trim().length)
            return ""
        var v = Number(_encStep.text)
        if (!_encStep.text.trim().length || isNaN(v) || v <= 0 || v > 2)
            return "Step size must be a number above 0, up to 2."
        return ""
    }

    function rangeError() {
        if (!_modeAxis.checked)
            return ""
        // Several inputs: a blank Min or Max keeps each input's own.
        if (editingMany && (!_rangeMin.text.trim().length || !_rangeMax.text.trim().length)) {
            if ((_rangeMin.text.trim().length && isNaN(Number(_rangeMin.text)))
                    || (_rangeMax.text.trim().length && isNaN(Number(_rangeMax.text))))
                return "Min and Max must both be numbers."
            return ""
        }
        var lo = Number(_rangeMin.text)
        var hi = Number(_rangeMax.text)
        if (!_rangeMin.text.trim().length || !_rangeMax.text.trim().length
                || isNaN(lo) || isNaN(hi))
            return "Min and Max must both be numbers."
        if (lo >= hi)
            return "Min must be less than Max."
        return ""
    }

    function delayError() {
        if (encoderPulses) {
            if (editingMany && !_encDelay.text.trim().length)
                return ""
            if (!/^\d+$/.test(_encDelay.text.trim()))
                return "Release after must be a whole number of milliseconds."
            return ""
        }
        if (!_triggerOn.checked || !_modeButton.checked)
            return ""
        var t = _delay.text.trim()
        if (editingMany && !t.length)
            return ""
        if (!/^\d+$/.test(t))
            return "Release after must be a whole number of milliseconds."
        return ""
    }

    function settings() {
        var trigger = _triggerOn.checked ? true
            : (_loadedTrigger === false ? false : null)
        var dataMode = _messageData.checked
        var delay = null
        if (encoderPulses)
            delay = delayError() === "" && _encDelay.text.trim().length ? parseInt(_encDelay.text.trim()) : null
        else if (_triggerOn.checked && delayError() === "" && _delay.text.trim().length)
            delay = parseInt(_delay.text.trim())
        return {
            "address": _cmd.text.trim(),
            "mode": selectedMode(),
            "cmd_mode": dataMode ? "data" : (_messageOnly.checked || !editingMany ? "message" : ""),
            "data": dataMode ? _splitValues(_data.text) : [],
            "source": sourceIndex,
            "range_min": Number(_rangeMin.text) || 0.0,
            "range_max": _rangeMax.text.trim().length ? Number(_rangeMax.text) : 1.0,
            "trigger": trigger,
            "delay_ms": delay,
            "enc_format": encoderFormat(),
            "enc_step": stepError() === "" ? Number(_encStep.text) : 0.05,
            "enc_output": encoderOutput(),
            "enc_accel": encoderAccel(),
            "deadzone_low": _dzValue(_dzLow.text),
            "deadzone_high": _dzValue(_dzHigh.text)
        }
    }

    function helpText() {
        if (_modeAxis.checked)
            return axisHelpText
        if (_modeChange.checked)
            return changeHelpText
        if (_modeEncoder.checked)
            return encoderHelpText
        return buttonHelpText
    }

    function footerText() {
        if (_messageData.checked)
            return "The OSC message and its data together make up the input."
        return "The OSC message alone makes up the input. The data is ignored."
    }

    function pauseHighlight() {
        if (backend)
            backend.pauseInputHighlighting("osc-add")
    }

    function resumeHighlight() {
        if (backend)
            backend.resumeInputHighlighting("osc-add")
    }

    function pushCaptureSettings() {
        if (deviceModel && typeof deviceModel.setCaptureSettings === "function")
            deviceModel.setCaptureSettings(settings())
    }

    onCurrentSettingsChanged: {
        if (deviceModel && deviceModel.listening)
            pushCaptureSettings()
    }

    function bindCapturedCommand(address) {
        var cmd = (address || "").trim()
        if (!cmd.length)
            return
        _listenSettings.close()
        var chosen = _root.settings()
        var why = deviceModel ? String(deviceModel.checkNewInput(chosen) || "") : ""
        if (why.length) {
            _message.show(why, true)
            return
        }
        _root.accepted(chosen)
        _root.close()
    }

    // OK: adds the input, or saves the edited inputs' settings.
    function accept() {
        var err = rangeError() || stepError() || delayError() || deadzoneError()
        if (err.length) {
            _message.show(err, true)
            return false
        }
        if (editKeys.length > 0)
            return _acceptKeys()
        var s = settings()
        if (!s.address.length)
            return false
        if (_bulkAddress.length > 0 && s.address === _bulkAddress.trim()) {
            close()
            return true
        }
        // A refused address (no leading "/", a pattern that can't be, an address an input
        // already answers) keeps this window open with what was typed.
        var why = deviceModel ? String(deviceModel.checkNewInput(s) || "") : ""
        if (why.length) {
            _message.show(why, true)
            return false
        }
        _root.accepted(s)
        close()
        return true
    }

    // OK on the page's inputs: the changed settings, one Undo step; a
    // refusal (naming each input and why) stays on the message line.
    function _acceptKeys() {
        var changed = changedSettings()
        if (Object.keys(changed).length > 0 && typeof applySettings === "function") {
            var res = applySettings(editKeys, changed)
            if (res && String(res).length) {
                _message.show(String(res), true)
                return false
            }
        }
        close()
        return true
    }

    function startListen() {
        if (!deviceModel)
            return
        if (deviceModel.listening) {
            deviceModel.cancelListen()
            resumeHighlight()
            return
        }
        closeOnCapture = !_bulkCapture.checked
        pauseHighlight()
        _listenSettings.messageText = _oscInfo.summary()
        _listenSettings.open()
        pushCaptureSettings()
        if (_bulkCapture.checked)
            _bulk.start(deviceModel, settings())
        else
            deviceModel.listenForCommand(settings())
    }

    function stopListen() {
        if (deviceModel && deviceModel.listening)
            deviceModel.cancelListen()
        resumeHighlight()
    }

    Connections {
        target: _root.deviceModel

        function onCommandCaptured(address, parameters) {
            _cmd.text = address
            lastParameters = parameters
            lastSource = address
            if (sourceIndex >= Math.max(capturedValues.length, 1))
                sourceIndex = 0
            _data.text = capturedValues.join(", ")
            if (!_root.closeOnCapture) {
                _root._bulkAddress = address
                return
            }
            _root.bindCapturedCommand(address)
        }
    }

    DismissibleDialog {
        id: _listenSettings
        objectName: "oscListenBox"

        titleText: "Listening for OSC"
        confirmText: "Stop"
        messageText: ""

        onOpened: _root.closePolicy = Popup.NoAutoClose
        onClosed: {
            _root.closePolicy = Popup.CloseOnEscape | Popup.CloseOnPressOutside
            // Stop (or Escape) ends listening; after a capture it has ended already.
            _root.stopListen()
        }
    }

    contentItem: ColumnLayout {
        spacing: Style.dp(10)

        Label {
            text: _root.editingMany ? "OSC Input Settings (" + _root.editKeys.length + " inputs)"
                  : (_root.editing ? "OSC Input Settings" : "OSC Input Mapper")
            font.bold: true
            font.pixelSize: Style.dp(16)
            color: Style.fgStrong
        }

        Label { text: "OSC message:" }

        RowLayout {
            Label { text: "Address:"; Layout.preferredWidth: Style.dp(70) }
            TextField {
                id: _cmd
                objectName: "oscCmd"
                Layout.fillWidth: true
                placeholderText: _root.editingMany ? _root.editKeys.length + " inputs, each keeps its address" : "/button/1"
                readOnly: _root.editing
            }
        }

        // A pattern address (09 S147): how many of the Monitor's recent
        // addresses it matches.
        Label {
            objectName: "oscPatternHint"
            readonly property string address: _cmd.text.trim()
            visible: !_root.editingMany && /[*?\[\]{}]/.test(address)
            text: visible && deviceModel && deviceModel.matchesSeen
                  ? "Matches " + deviceModel.matchesSeen(address) + " of the addresses seen so far" : ""
            color: Style.fgMuted
            font.pixelSize: Style.dp(11)
            Layout.leftMargin: Style.dp(76)
        }

        Label { visible: !_root.editingMany; text: "Parameters:  " + (_root.lastParameters || "") }
        Label { visible: !_root.editingMany; text: "Source:  " + (_root.lastSource || "") }
        Label {
            objectName: "oscManyNote"
            visible: _root.editingMany
            text: "Settings that differ between the inputs are blank. Only what you change here is applied to them."
            color: Style.fgMuted
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        RowLayout {
            spacing: Style.dp(16)
            Layout.fillWidth: true
            Label { text: "Action mode:" }
            RadioButton { noAction: "Chooses a form value that OK applies.";
                id: _modeChange
                objectName: "oscModeChange"
                text: "Change"
                enabled: _root.lockedKind !== "axis" && _root.lockedKind !== "mixed"
            }
            RadioButton { noAction: "Chooses a form value that OK applies.";
                id: _modeButton
                objectName: "oscModeButton"
                text: "Button"
                checked: true
                enabled: _root.lockedKind !== "axis" && _root.lockedKind !== "mixed"
            }
            RadioButton { noAction: "Chooses a form value that OK applies.";
                id: _modeAxis
                objectName: "oscModeAxis"
                text: "Axis"
                enabled: _root.lockedKind !== "button" && _root.lockedKind !== "mixed"
            }
            RadioButton { noAction: "Chooses a form value that OK applies.";
                id: _modeEncoder
                objectName: "oscModeEncoder"
                text: "Encoder"
                enabled: _root.lockedKind !== "mixed"
                onCheckedChanged: if (checked) _root.fitEncoderOutput()
            }
            Item { Layout.fillWidth: true }
            RadioButton { noAction: "Chooses a form value that OK applies."; id: _messageOnly; objectName: "oscMessageOnly"; text: "Message only"; checked: true }
            RadioButton { noAction: "Chooses a form value that OK applies."; id: _messageData; objectName: "oscMessageData"; text: "Message + data" }
        }

        ButtonGroup { buttons: [_modeChange, _modeButton, _modeAxis, _modeEncoder] }
        ButtonGroup { buttons: [_messageOnly, _messageData] }

        RowLayout {
            visible: _messageData.checked
            Label { text: "Data:"; Layout.preferredWidth: Style.dp(70) }
            TextField {
                id: _data
                objectName: "oscData"
                Layout.fillWidth: true
                placeholderText: (_root.differs || {}).data ? "The inputs differ here. Leave this blank to keep each one's value." : "1, 0.5"
            }
        }

        // Which value of the message the input reads (P1 = the first).
        RowLayout {
            objectName: "oscSourceRow"
            visible: _root.sourceCount > 0
            spacing: Style.dp(8)
            Label { text: "Source value:" }
            Repeater {
                model: _root.sourceCount
                RadioButton { noAction: "Chooses a form value that OK applies.";
                    objectName: "oscSource" + index
                    text: "P" + (index + 1)
                    checked: _root.sourceIndex === index
                    onClicked: _root.sourceIndex = index
                }
            }
        }

        RowLayout {
            objectName: "oscRangeRow"
            visible: _modeAxis.checked
            spacing: Style.dp(8)
            Label { text: "Min:" }
            TextField {
                id: _rangeMin
                objectName: "oscRangeMin"
                text: "0"
                implicitWidth: Style.dp(80)
            }
            Label { text: "Max:" }
            TextField {
                id: _rangeMax
                objectName: "oscRangeMax"
                text: "1"
                implicitWidth: Style.dp(80)
            }
            Label {
                objectName: "oscRangeError"
                text: _root.rangeError()
                color: Style.dangerText
            }
        }

        RowLayout {
            spacing: Style.dp(6)
            visible: _modeButton.checked
            CheckBox { noAction: "Chooses a form value that OK applies."; id: _triggerOn; objectName: "oscTrigger"; text: "Trigger on message" }
            TextField {
                id: _delay
                objectName: "oscDelay"
                text: "250"
                implicitWidth: Style.dp(60)
                enabled: _triggerOn.checked
            }
            Label { text: "ms" }
            Repeater {
                model: [
                    {"label": "1/10s", "ms": "100"},
                    {"label": "1/4s", "ms": "250"},
                    {"label": "1/2s", "ms": "500"},
                    {"label": "3/4s", "ms": "750"},
                    {"label": "1s", "ms": "1000"}
                ]
                Button {
                    noAction: "Fills the delay box with a preset value."
                    text: modelData.label
                    enabled: _triggerOn.checked
                    onClicked: _delay.text = modelData.ms
                }
            }
            Label {
                text: _root.delayError()
                color: Style.dangerText
            }
        }

        // Encoder (D-09-OSC-ENCODER): format, output, step size or pulse delay.
        RowLayout {
            objectName: "oscEncoderFormatRow"
            visible: _modeEncoder.checked
            spacing: Style.dp(8)
            Label { text: "Format:" }
            RadioButton { noAction: "Chooses a form value that OK applies."; id: _encFormatAuto; objectName: "oscEncFormatAuto"; text: "Auto"; checked: true }
            RadioButton { noAction: "Chooses a form value that OK applies."; id: _encFormatDirection; objectName: "oscEncFormatDirection"; text: "1 = clockwise, 0 = counter-clockwise" }
            RadioButton { noAction: "Chooses a form value that OK applies."; id: _encFormatSigned; objectName: "oscEncFormatSigned"; text: "+n and −n" }
        }
        ButtonGroup { buttons: [_encFormatAuto, _encFormatDirection, _encFormatSigned] }

        RowLayout {
            objectName: "oscEncoderOutputRow"
            visible: _modeEncoder.checked
            spacing: Style.dp(8)
            Label { text: "Output:" }
            RadioButton { noAction: "Chooses a form value that OK applies.";
                id: _encOutAxis
                objectName: "oscEncOutAxis"
                text: "Axis"
                checked: true
                enabled: _root.lockedKind !== "button" && _root.lockedKind !== "mixed"
            }
            RadioButton { noAction: "Chooses a form value that OK applies.";
                id: _encOutCw
                objectName: "oscEncOutCw"
                text: "Pulses clockwise"
                enabled: _root.lockedKind !== "axis" && _root.lockedKind !== "mixed"
            }
            RadioButton { noAction: "Chooses a form value that OK applies.";
                id: _encOutCcw
                objectName: "oscEncOutCcw"
                text: "Pulses counter-clockwise"
                enabled: _root.lockedKind !== "axis" && _root.lockedKind !== "mixed"
            }
        }
        ButtonGroup { buttons: [_encOutAxis, _encOutCw, _encOutCcw] }

        RowLayout {
            objectName: "oscEncoderStepRow"
            visible: _modeEncoder.checked && _encOutAxis.checked
            spacing: Style.dp(8)
            Label { text: "Step size:" }
            TextField {
                id: _encStep
                objectName: "oscEncStep"
                text: "0.05"
                implicitWidth: Style.dp(80)
            }
            AccelBox {
                box.objectName: "oscEncAccel"
                labels: _root.encAccelLabels
                chosen: _root.accelIndex
                onPicked: (index) => _root.accelIndex = index
            }
            Label {
                text: _root.stepError()
                color: Style.dangerText
            }
        }

        RowLayout {
            objectName: "oscEncoderDelayRow"
            visible: _root.encoderPulses
            spacing: Style.dp(6)
            Label { text: "Release after:" }
            TextField {
                id: _encDelay
                objectName: "oscEncDelay"
                text: "100"
                implicitWidth: Style.dp(60)
            }
            Label { text: "ms" }
            Repeater {
                model: [
                    {"label": "1/10s", "ms": "100"},
                    {"label": "1/4s", "ms": "250"},
                    {"label": "1/2s", "ms": "500"}
                ]
                Button {
                    noAction: "Fills the delay box with a preset value."
                    text: modelData.label
                    onClicked: _encDelay.text = modelData.ms
                }
            }
            AccelBox {
                box.objectName: "oscEncAccelPulses"
                labels: _root.encAccelLabels
                chosen: _root.accelIndex
                onPicked: (index) => _root.accelIndex = index
            }
            Label {
                text: _root.delayError()
                color: Style.dangerText
            }
        }

        // Shaping (09 S161): a centre deadzone, applied before any action.
        // Invert is the check box on the input's row.
        ColumnLayout {
            objectName: "oscShapingSection"
            visible: _root.shapingShown
            Layout.fillWidth: true
            spacing: Style.dp(6)
            SectionHeading {
                text: "Shaping"
                Layout.fillWidth: true
            }
            RowLayout {
                objectName: "oscDeadzoneRow"
                spacing: Style.dp(8)
                Label { text: "Deadzone low:" }
                TextField {
                    id: _dzLow
                    objectName: "oscDeadzoneLow"
                    text: "0"
                    implicitWidth: Style.dp(80)
                    placeholderText: (_root.differs || {}).deadzone_low ? "Differs" : "0"
                }
                Label { text: "high:" }
                TextField {
                    id: _dzHigh
                    objectName: "oscDeadzoneHigh"
                    text: "0"
                    implicitWidth: Style.dp(80)
                    placeholderText: (_root.differs || {}).deadzone_high ? "Differs" : "0"
                }
                Label {
                    objectName: "oscDeadzoneError"
                    text: _root.deadzoneError()
                    color: Style.dangerText
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
            Label {
                visible: _root.deadzoneError() === ""
                text: "Values between low and high, around the center, give 0. For example, -0.1 and 0.1."
                color: Style.fgMuted
                font.pixelSize: Style.dp(11)
            }
        }

        Item {
            Layout.fillWidth: true
            implicitHeight: _helpMeasure.implicitHeight + Style.dp(16)

            Label {
                id: _helpMeasure
                visible: false
                width: parent.width - Style.dp(16)
                wrapMode: Text.WordWrap
                text: _root.helpText()
            }

            Rectangle {
                anchors.fill: parent
                color: Style.noteFill
                border.color: Style.noteLine
                radius: Style.dp(4)

                Label {
                    id: _help
                    anchors.fill: parent
                    anchors.margins: Style.dp(8)
                    wrapMode: Text.WordWrap
                    verticalAlignment: Text.AlignTop
                    text: _root.helpText()
                    color: Style.noteText
                }
            }
        }

        Label { text: _root.footerText() }

        MessageLine {
            id: _message
            Layout.fillWidth: true
        }

        Item { Layout.preferredHeight: Style.dp(8) }

        RowLayout {
            Button {
                actionId: "osc.add.listen"
                objectName: "oscListen"
                visible: !_root.editing
                text: deviceModel && deviceModel.listening ? "Listening…" : "Listen"
                onClicked: _root.startListen()
            }
            CheckBox {
                id: _bulkCapture
                actionId: "osc.add.bulkCapture"
                objectName: "oscBulk"
                visible: !_root.editing
                text: "Bulk capture"
                PointerTip {
                    text: "Bulk capture is for simple devices, such as a Stream Deck, where you press buttons by hand. Each new message is added with this window's settings."
                    show: true
                }
                onCheckedChanged: {
                    if (!checked && deviceModel && deviceModel.listening)
                        deviceModel.cancelListen()
                }
            }
            // Bulk capture leaves out addresses an input already answers (09 S151).
            Label {
                objectName: "oscBulkSkipped"
                readonly property int skipped: deviceModel && deviceModel.bulkSkipped ? deviceModel.bulkSkipped : 0
                visible: !_root.editing && skipped > 0
                text: "Skipped " + skipped + " that were already answered"
                color: Style.fgMuted
            }
            Item { Layout.fillWidth: true }
            Button {
                actionId: "osc.add.ok"
                objectName: "oscOk"
                text: "OK"
                highlighted: true
                enabled: (_root.editingMany || _cmd.text.trim().length > 0)
                         && _root.rangeError() === "" && _root.stepError() === ""
                         && _root.delayError() === "" && _root.deadzoneError() === ""
                onClicked: _root.accept()
            }
            Button {
                actionId: "osc.add.cancel"
                text: "Cancel"
                onClicked: _root.close()
            }
        }
    }

    onClosed: {
        if (deviceModel && deviceModel.listening)
            deviceModel.cancelListen()
        resumeHighlight()
    }
}
