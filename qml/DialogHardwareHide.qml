// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm
import Gremlin.Menus
import "window_actions.js" as WindowActions

ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _win

    // Opens at the size it was left at (capped to the screen).
    ToolWindowMemory {
        id: _mem
        host: _win
        name: "hardwareHide"
        defaultWidth: Math.max(_hh.windowWidth, _win.minimumWidth)
        defaultHeight: Math.max(_hh.windowHeight, _win.minimumHeight)
    }
    width: 720
    height: 640
    minimumWidth: Style.fitWidth(Style.dp(640), Screen)
    minimumHeight: Style.fitHeight(Style.dp(480), Screen)
    title: "HidHide"
    color: Style.background
    U.Universal.theme: Style.theme

    // 15 (01 S131): Esc closes the window.
    EscapeCloses { host: _win }

    // The Rust HidHideModel (Gremlin.Backend); it lives as long as this window.
    readonly property HidHideModel _hh: HidHideModel {}

    onClosing: {
        _split.saveRatio()
        _actions = WindowActions.closeWindow(_actions)
    }
    // Declared actions (13 S119-S125): this window's key is "hidhide". The
    // model keeps its test-mode refusals for the real PC (13 S123).
    property string _actions: ""
    function _act(id, args) { return Commands.runOwn(_actions, id, args || {}) }
    function _device(name) {
        var n = String(name || "").toLowerCase()
        for (var i = 0; i < _hh.deviceCount; i++) {
            var r = _hh.deviceAt(i)
            if (r && String(r.instanceId).toLowerCase() === n)
                return r
        }
        for (var j = 0; j < _hh.deviceCount; j++) {
            var t = _hh.deviceAt(j)
            if (t && titleOf(t).toLowerCase() === n)
                return t
        }
        return null
    }
    function _deviceNames() {
        var out = []
        for (var i = 0; i < _hh.deviceCount; i++)
            out.push(titleOf(_hh.deviceAt(i)))
        return out
    }
    // A program's key is its path (two programs may share a shown name); a click
    // passes the key, and a path beats a name that spells the same (13 S124, T7).
    function _game(name) {
        var n = String(name || "").toLowerCase()
        for (var i = 0; i < _hh.gameCount; i++) {
            var r = _hh.gameAt(i)
            if (r && String(r.path).toLowerCase() === n)
                return r
        }
        for (var j = 0; j < _hh.gameCount; j++) {
            var g = _hh.gameAt(j)
            if (g && String(g.name).toLowerCase() === n)
                return g
        }
        return null
    }
    function _gameNames() {
        var out = []
        for (var i = 0; i < _hh.gameCount; i++)
            out.push(_hh.gameAt(i).name || _hh.gameAt(i).path)
        return out
    }
    function _declare() {
        _actions = Commands.openWindow(_win, "hidhide")
        var onArg = function(about) { return { name: "on", type: "bool", required: true, about: about } }
        var needsControl = function() { return _hh.installed && _hh.gremlinControl }
        var whyControl = function() { return !_hh.installed ? "Install HidHide first." : "Turn on \u201cGremlin-Platforms controls HidHide\u201d first." }
        Commands.defineActions(_actions, [
            { id: "hidhide.getDriver", text: "Get HidHide", run: function() { _hh.openDownload() } },
            { id: "hidhide.testDriver", text: "Test HidHide", run: function() { _hh.openGameControllers() } },
            { id: "hidhide.control", text: "Gremlin-Platforms controls HidHide", args: [onArg("True to let the program control HidHide.")],
              enabled: function() { return _hh.installed }, reason: function() { return "Install HidHide first." },
              checked: function() { return _hh.gremlinControl },
              run: function(a) { _hh.setGremlinControl(!!a.on); controlSwitch.checked = !!a.on } },
            { id: "hidhide.cloak", text: "HidHide Enabled", args: [onArg("True to turn HidHide on.")],
              enabled: needsControl, reason: whyControl,
              checked: function() { return _hh.cloakOn },
              run: function(a) {
                  var ok = _hh.setCloak(!!a.on)
                  cloakSwitch.checked = ok ? !!a.on : cloakSwitch.shown
                  return { applied: ok }
              } },
            { id: "hidhide.start", text: "Start Automatically", args: [onArg("True to start HidHide with Windows.")],
              enabled: function() { return _hh.installed }, reason: function() { return "Install HidHide first." },
              checked: function() { return _hh.startOn },
              run: function(a) { _hh.setStartOn(!!a.on); startSwitch.checked = !!a.on } },
            { id: "hidhide.updateTesterPath", text: "Update path",
              enabled: needsControl, reason: whyControl,
              run: function() { _hh.updateTesterPath() } },
            { id: "hidhide.resetDevices", text: "Reset Devices\u2026",
              enabled: function() { return _hh.resetAvailable },
              reason: function() { return "No USB game controller is plugged in, so there's nothing to reset." },
              run: function() { _win.openResetDevices() } },
            { id: "hidhide.restartTester", text: "Restart Input Tester", run: function() { _hh.restartInputTester() } },
            { id: "hidhide.gamingOnly", text: "Gaming devices only", args: [onArg("True to list gaming devices only.")],
              checked: function() { return _hh.gamingOnly },
              run: function(a) { _hh.setGamingOnly(!!a.on); _gamingOnly.checked = !!a.on } },
            { id: "hidhide.device.setImage", text: "Add or change a device image",
              args: [{ name: "row", type: "string", required: true, about: "The device's shown name or instance id.",
                       choices: function() { return _win._deviceNames() } },
                     { name: "path", type: "string", required: false, about: "The picture's file URL; without it the file picker opens." }],
              enabled: function(a) { return !!_win._device(a.row) },
              reason: function(a) { return "No device called " + a.row + "." },
              run: function(a) {
                  var id = _win._device(a.row).instanceId
                  if (a.path) {
                      _hh.setDevicePhoto(id, String(a.path))
                      return
                  }
                  _pickPhoto.targetId = id
                  _pickPhoto.open()
              } },
            { id: "hidhide.device.hide", text: "Hide a device",
              args: [{ name: "row", type: "string", required: true, about: "The device's shown name or instance id.",
                       choices: function() { return _win._deviceNames() } }, onArg("True to hide the device.")],
              enabled: function(a) { var d = _win._device(a.row); return !!d && _hh.installed && _hh.gremlinControl && !!d.canHide },
              reason: function(a) { return !_win._device(a.row) ? "No device called " + a.row + "." : (needsControl() ? "HidHide can't hide this device." : whyControl()) },
              run: function(a) { _hh.setDeviceHidden(_win._device(a.row).instanceId, !!a.on) } },
            { id: "hidhide.addProgram", text: "Add Program",
              args: [{ name: "path", type: "string", required: false, about: "The program's path; without it the file picker opens." }],
              enabled: function() { return _hh.installed }, reason: function() { return "Install HidHide first." },
              run: function(a) { if (a.path) _hh.addGame("", String(a.path)); else _pickExe.open() } },
            { id: "hidhide.addTester", text: "Add Input Tester to the list",
              enabled: needsControl, reason: whyControl,
              run: function() { _hh.addInputTesterToList() } },
            { id: "hidhide.openTester", text: "Input Tester", run: function() { _hh.openInputTester() } },
            { id: "hidhide.listMode", text: "Allow list or Block list",
              args: [{ name: "mode", type: "choice", required: true, about: "Allow list or block list.",
                       choices: function() { return ["allow", "block"] } }],
              enabled: needsControl, reason: whyControl,
              run: function(a) { _hh.setInverse(a.mode === "block") } },
            { id: "hidhide.program.remove", text: "Remove a program", destructive: true, undoable: false,
              args: [{ name: "row", type: "string", required: true, about: "The program's path (its key), or its shown name when only one is called that.",
                       choices: function() { return _win._gameNames() } }],
              enabled: function(a) { return !!_win._game(a.row) },
              reason: function(a) { return "No program called " + a.row + "." },
              run: function(a) { _win.confirmRemoveGame(_win._game(a.row)) } }
        ])
    }
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)


    // Path checks run on open and every 5 s while the page is shown.
    onVisibleChanged: _hh.setPageOpen(visible)
    Component.onCompleted: {
        _declare()
        _hh.setPageOpen(visible)
        Qt.callLater(fitFirstOpen)
    }

    // 58: a window with no saved size opens high enough for Programs and its list; a
    // window the user sized (or that was saved) keeps its size.
    function fitFirstOpen() {
        if (_mem.hasSaved())
            return
        height = Math.max(height, Style.fitHeight(Style.dp(1050), Screen))
    }

    function titleOf(row) {
        var n = (row && row.name) ? String(row.name) : ""
        var u = n.toUpperCase()
        if (!n || u.indexOf("HID\\") === 0 || u.indexOf("USB\\") === 0)
            return "HID-compliant game controller"
        return n
    }

    // Reset Devices (D-02-RESET-DEVICES), opened by the red buttons.
    DialogResetDevices {
        id: _resetDevices
        transientParent: _win
    }

    function openResetDevices() {
        _resetDevices.openWith(_hh.resetContext())
    }

    // 01 S140: asks before a program leaves HidHide's program list.
    function confirmRemoveGame(row) {
        var name = row.name || row.path
        Confirm.ask(_bodyScroll, {
            title: "Remove " + name + " from the program list?",
            text: _hh.inverseOn
                ? name + " is no longer blocked from the hidden controllers."
                : name + " can no longer see the hidden controllers.",
            note: "Add Program can put it back.",
            action: "Remove Program",
            onAccept: function() {
                _hh.removeGame(row.path)
            }
        })
    }

    // Choosers open in the last folder used for their kind (01 S143).
    FilePicker {
        id: _pickPhoto
        kind: "picture"
        mode: "open"
        title: "Device Image"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.bmp *.webp)", "All files (*)"]
        property string targetId: ""
        onPicked: (selected) => {
            if (targetId)
                _hh.setDevicePhoto(targetId, selected.toString())
        }
    }

    FilePicker {
        id: _pickExe
        kind: "other"
        mode: "open"
        title: "Add a Program"
        nameFilters: ["Programs (*.exe)", "All files (*)"]
        onPicked: (selected) => {
            var url = selected
            var path = url.toString()
            if (path.startsWith("file:///"))
                path = path.substring(8)
            path = path.replace(/\//g, "\\")
            _hh.addGame("", path)
        }
    }

    // Scrolls when the window is too short for everything (a large UI scale).
    Flickable {
        id: _bodyScroll
        anchors.fill: parent
        clip: true
        flickableDirection: Flickable.VerticalFlick
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        contentWidth: width
        contentHeight: _body.height + Style.dp(32)
        ScrollBar.vertical: ScrollBar {}

        ColumnLayout {
            id: _body
            x: Style.dp(16)
            y: Style.dp(16)
            width: _bodyScroll.width - Style.dp(32)
            height: Math.max(_bodyScroll.height - Style.dp(32), implicitHeight)
            spacing: Style.dp(10)

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: driverRow.implicitHeight + Style.dp(20)
                radius: Style.dp(3)
                color: Style.bgPage
                border.color: Style.line

                RowLayout {
                    id: driverRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: Style.dp(10)
                    spacing: Style.dp(10)
                    Rectangle {
                        width: Style.dp(8)
                        height: Style.dp(8)
                        radius: Style.dp(4)
                        Layout.alignment: Qt.AlignVCenter
                        color: _hh.installed ? Style.ok : _hh.inUse ? Style.warn : Style.fgMuted
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Label {
                            color: Style.fg
                            text: _hh.installed ? "HidHide driver found"
                                : _hh.inUse ? "HidHide is in use by another program (its window is open)."
                                : "HidHide isn't installed"
                        }
                        Label {
                            visible: _hh.driverVersion.length > 0
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(11)
                            text: _hh.driverVersion
                        }
                    }
                    RowLayout {
                        spacing: Style.dp(4)
                        Button {
                            actionId: "hidhide.getDriver"
                            text: "Get HidHide"
                            onClicked: _win._act("hidhide.getDriver")
                        }
                        Button {
                            actionId: "hidhide.testDriver"
                            text: "Test HidHide"
                            onClicked: _win._act("hidhide.testDriver")
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: optionRow.implicitHeight + Style.dp(20)
                radius: Style.dp(3)
                color: Style.bgPage
                border.color: Style.line

                // Wraps onto a second line when the window is narrow.
                Flow {
                    id: optionRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: Style.dp(10)
                    spacing: Style.dp(10)
                    Switch {
                        id: controlSwitch
                        actionId: "hidhide.control"
                        enabled: _hh.installed
                        property bool shown: _hh.gremlinControl
                        onShownChanged: if (!pressed) checked = shown
                        Component.onCompleted: checked = shown
                        text: "Gremlin-Platforms controls HidHide"
                        onClicked: _win._act("hidhide.control", { on: checked })
                    }
                    Switch {
                        id: cloakSwitch
                        objectName: "hidHideCloakSwitch"
                        actionId: "hidhide.cloak"
                        enabled: _hh.installed && _hh.gremlinControl
                        property bool shown: _hh.cloakOn
                        onShownChanged: if (!pressed) checked = shown
                        Component.onCompleted: checked = shown
                        text: "HidHide Enabled"
                        // A refused change puts the switch back (shown may not change).
                        onClicked: _win._act("hidhide.cloak", { on: checked })
                    }
                    Switch {
                        id: startSwitch
                        actionId: "hidhide.start"
                        enabled: _hh.installed
                        property bool shown: _hh.startOn
                        onShownChanged: if (!pressed) checked = shown
                        Component.onCompleted: checked = shown
                        text: "Start Automatically"
                        onClicked: _win._act("hidhide.start", { on: checked })
                    }
                }
            }

            // Input Tester (D-02-INPUT-TESTER): its message, an old tester
            // entry and games running from a folder that isn't listed.
            ColumnLayout {
                objectName: "hidHideTesterWarnings"
                Layout.fillWidth: true
                spacing: Style.dp(4)
                visible: _hh.testerMessage.length > 0 || _hh.testerPathProblem.length > 0
                         || _hh.gamePathProblems.length > 0
                         || _hh.staleGameWarnings.length > 0
                         || _hh.staleTesterWarning.length > 0

                Label {
                    objectName: "hidHideTesterMessage"
                    visible: _hh.testerMessage.length > 0
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    color: Style.warn
                    font.pixelSize: Style.dp(12)
                    text: _hh.testerMessage
                }

                RowLayout {
                    visible: _hh.testerPathProblem.length > 0
                    Layout.fillWidth: true
                    spacing: Style.dp(8)
                    Label {
                        objectName: "hidHideTesterPathProblem"
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        color: Style.warn
                        font.pixelSize: Style.dp(12)
                        text: _hh.testerPathProblem
                    }
                    Button {
                        objectName: "hidHideUpdateTesterPath"
                        actionId: "hidhide.updateTesterPath"
                        text: "Update path"
                        enabled: _hh.installed && _hh.gremlinControl
                        onClicked: _win._act("hidhide.updateTesterPath")
                    }
                }

                Repeater {
                    model: _hh.gamePathProblems
                    delegate: Label {
                        required property string modelData
                        objectName: "hidHideGamePathProblem"
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        color: Style.warn
                        font.pixelSize: Style.dp(12)
                        text: modelData
                    }
                }

                // Started before the last HidHide change (D-02 addendum
                // item 4): HidHide only checks devices when they're opened.
                Repeater {
                    model: _hh.staleGameWarnings
                    delegate: Label {
                        required property string modelData
                        objectName: "hidHideStaleGame"
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        color: Style.warn
                        font.pixelSize: Style.dp(12)
                        text: "⚠ " + modelData
                    }
                }

                RowLayout {
                    visible: _hh.staleGameWarnings.length > 0
                    Layout.fillWidth: true
                    Item { Layout.fillWidth: true }
                    DangerButton {
                        id: _resetStaleButton
                        objectName: "hidHideResetDevicesStale"
                        actionId: "hidhide.resetDevices"
                        text: "Reset Devices…"
                        enabled: _hh.resetAvailable
                        onClicked: _win._act("hidhide.resetDevices")
                    }
                    DisabledReason {
                        target: _resetStaleButton
                        reason: "No USB game controller is plugged in, so there's nothing to reset."
                    }
                }

                RowLayout {
                    visible: _hh.staleTesterWarning.length > 0
                    Layout.fillWidth: true
                    spacing: Style.dp(8)
                    Label {
                        objectName: "hidHideStaleTester"
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        color: Style.warn
                        font.pixelSize: Style.dp(12)
                        text: "⚠ " + _hh.staleTesterWarning
                    }
                    Button {
                        objectName: "hidHideRestartTester"
                        actionId: "hidhide.restartTester"
                        text: "Restart Input Tester"
                        onClicked: _win._act("hidhide.restartTester")
                    }
                }
            }

            SectionHeading {
                Layout.fillWidth: true
                text: "HidHide"
            }

            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                // 02 Q13: control replaces HidHide's own lists; say so.
                text: "HidHide Enabled makes HidHide use both lists. When it's off, nothing is hidden. Start Automatically turns on this control and HidHide Enabled each time the program starts.\n\nWhile Gremlin-Platforms controls HidHide, it replaces HidHide's program list and device list with the ones here, so anything you add in HidHide's Configuration Client is removed. The program doesn't install HidHide."
            }

            // Why the switches and lists are greyed out, and what turns them on.
            Label {
                visible: _hh.installed && !_hh.gremlinControl
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: Style.warn
                font.pixelSize: Style.dp(12)
                text: "Turn on 'Gremlin-Platforms controls HidHide' (above) to change HidHide from here."
            }

            Label {
                visible: !_hh.installed && !_hh.inUse
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                text: "Install HidHide from the Nefarius releases page, then open this window again. The program doesn't download or include that installer."
            }

            Switch {
                id: _gamingOnly
                actionId: "hidhide.gamingOnly"
                property bool shown: _hh.gamingOnly
                onShownChanged: if (!pressed) checked = shown
                Component.onCompleted: checked = shown
                text: "Gaming devices only"
                onClicked: _win._act("hidhide.gamingOnly", { on: checked })
            }

            SplitView {
                id: _split
                Layout.fillWidth: true
                Layout.fillHeight: true
                // Room for both lists and Add Program; below that the window scrolls.
                Layout.preferredHeight: Style.dp(260)
                Layout.minimumHeight: Style.dp(260)
                orientation: Qt.Vertical

                // Same pattern as the Home page split: the saved share (thousandths) sets
                // the device list height; only a finished drag or closing saves it.
                property bool applying: false

                function applyRatio() {
                    if (height < 80)
                        return
                    applying = true
                    _devicesPane.SplitView.preferredHeight = Math.round(height * _hh.splitRatio / 1000)
                    applying = false
                }

                function saveRatio() {
                    if (applying || height < 80 || _devicesPane.height < 96)
                        return
                    _hh.saveSplitRatio(Math.round(_devicesPane.height * 1000 / height))
                }

                onHeightChanged: if (visible) applyRatio()
                Component.onCompleted: Qt.callLater(applyRatio)
                onResizingChanged: if (!resizing && visible) saveRatio()
                handle: Rectangle {
                    implicitWidth: Style.dp(8)
                    implicitHeight: Style.dp(10)
                    color: SplitHandle.pressed ? Style.line : (SplitHandle.hovered ? Style.bgRaised : Style.bgCard)
                    Rectangle {
                        anchors.centerIn: parent
                        width: Style.dp(36)
                        height: Style.dp(3)
                        radius: Style.dp(1)
                        color: Style.fgDisabled
                    }
                }

                ColumnLayout {
                    id: _devicesPane
                    SplitView.fillWidth: true
                    SplitView.minimumHeight: Style.dp(96)
                    spacing: Style.dp(6)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(10)
                        SectionHeading {
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignBottom
                            text: "Devices"
                        }
                        // D-02-RESET-DEVICES: HidHide checks a device only when a
                        // program opens it; a restart makes every program open it again.
                        DangerButton {
                            id: _resetDevicesButton
                            objectName: "hidHideResetDevices"
                            actionId: "hidhide.resetDevices"
                            text: "Reset Devices…"
                            enabled: _hh.resetAvailable
                            implicitHeight: Style.dp(28)
                            onClicked: _win._act("hidhide.resetDevices")
                        }
                        DisabledReason {
                            target: _resetDevicesButton
                            reason: "No USB game controller is plugged in, so there's nothing to reset."
                        }
                    }

                    Label {
                        visible: _hh.lastError.length > 0
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                        color: Style.dangerTextSoft
                        font.pixelSize: Style.dp(12)
                        text: _hh.lastError
                    }

                    EmptyState {
                        id: _noDevices
                        objectName: "hidHideNoDevices"
                        visible: _hh.deviceCount === 0
                        Layout.fillWidth: true
                        text: _hh.installed ? "HidHide isn't reporting any HID devices." : "Install the HidHide driver to see the device list."
                        // No button: Get HidHide is in the bar at the top.
                    }

                    ListView {
                        id: _devs
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.minimumHeight: Style.dp(48)
                        clip: true
                        spacing: Style.dp(6)
                        boundsBehavior: Flickable.StopAtBounds
                        model: _hh.deviceCount
                        ScrollBar.vertical: ScrollBar {
                            policy: ScrollBar.AlwaysOn
                            width: Style.dp(10)
                            contentItem: Rectangle {
                                implicitWidth: Style.dp(8)
                                radius: Style.dp(3)
                                color: parent.pressed ? Style.fg : (parent.hovered ? Style.fgMuted : Style.lineStrong)
                            }
                        }
                        delegate: Rectangle {
                            required property int index
                            width: ListView.view.width - Style.dp(12)
                            height: Style.dp(56)
                            radius: Style.dp(3)
                            color: Style.bgPage
                            border.color: Style.line
                            property int _gen: _hh.generation
                            property var row: _gen >= 0 ? _hh.deviceAt(index) : ({})
                            property bool confirmed: !!(row && row.confirmed)
                            clip: true
                            RowLayout {
                                z: 1
                                anchors.fill: parent
                                anchors.margins: Style.dp(8)
                                spacing: Style.dp(8)
                                opacity: confirmed ? 0.55 : 1
                                Rectangle {
                                    width: Style.dp(40)
                                    height: Style.dp(40)
                                    radius: Style.dp(3)
                                    color: Style.bgWell
                                    border.color: Style.line
                                    Image {
                                        anchors.fill: parent
                                        anchors.margins: Style.dp(2)
                                        source: row.photo || ""
                                        fillMode: Image.PreserveAspectFit
                                        visible: !!(row.photo)
                                        asynchronous: true
                                        cache: true
                                        sourceSize.width: Style.dp(80)
                                        sourceSize.height: Style.dp(80)
                                    }
                                }
                                ColumnLayout {
                                    spacing: 0
                                    Layout.fillWidth: true
                                    Label {
                                        text: titleOf(row)
                                        color: confirmed ? Style.fgMuted : Style.fg
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                    Label {
                                        text: {
                                            if (!row.canHide)
                                                return "Can't hide (keyboard or mouse)"
                                            var bits = []
                                            if (row.openDenied)
                                                bits.push("Denied")
                                            if (confirmed)
                                                bits.push("Hidden")
                                            if (row.clientBlocked)
                                                bits.push("Client list")
                                            var prefix = bits.length ? bits.join(" · ") + "  " : ""
                                            return prefix + (row.instanceId || "")
                                        }
                                        color: confirmed ? Style.fgDisabled : Style.fgMuted
                                        font.pixelSize: Style.dp(11)
                                        elide: Text.ElideMiddle
                                        Layout.fillWidth: true
                                    }
                                }
                                Button {
                                    actionId: "hidhide.device.setImage"
                                    text: row.photo ? "Change Image" : "Add Image"
                                    onClicked: _win._act("hidhide.device.setImage", { row: String(row.instanceId) })
                                }
                                Switch {
                                    id: hideSwitch
                                    actionId: "hidhide.device.hide"
                                    enabled: _hh.installed && _hh.gremlinControl && row.canHide
                                    property bool shown: !!(row && row.session)
                                    onShownChanged: if (!pressed) checked = shown
                                    Component.onCompleted: checked = shown
                                    onClicked: _win._act("hidhide.device.hide", { row: String(row.instanceId), on: checked })
                                }
                            }
                            Text {
                                anchors.centerIn: parent
                                visible: confirmed
                                enabled: false
                                z: 2
                                text: "HIDDEN"
                                font.bold: true
                                font.pixelSize: Style.dp(22)
                                color: Style.fgStrong
                            }
                        }
                    }
                }

                ColumnLayout {
                    SplitView.fillWidth: true
                    SplitView.fillHeight: true
                    SplitView.minimumHeight: Style.dp(120)
                    spacing: Style.dp(6)

                    SectionHeading {
                        Layout.fillWidth: true
                        text: "Programs"
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
                        Button {
                            actionId: "hidhide.addProgram"
                            text: "Add Program"
                            enabled: _hh.installed
                            onClicked: _win._act("hidhide.addProgram")
                        }
                        Button {
                            objectName: "hidHideAddTester"
                            actionId: "hidhide.addTester"
                            text: "Add Input Tester to the list"
                            visible: _hh.testerPath.length > 0 && !_hh.testerOnList
                                     && _hh.testerPathProblem.length === 0
                            enabled: _hh.installed && _hh.gremlinControl
                            onClicked: _win._act("hidhide.addTester")
                        }
                        Button {
                            objectName: "hidHideOpenTester"
                            actionId: "hidhide.openTester"
                            text: "Input Tester"
                            onClicked: _win._act("hidhide.openTester")
                        }
                    }

                    // 02 S112: its own row, full width, wrapped (never cut off).
                    Label {
                        objectName: "hidHideTesterResult"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: _hh.lastTesterFailed ? Style.dangerTextSoft : Style.fgMuted
                        font.pixelSize: Style.dp(12)
                        text: "Last Status: " + _hh.lastTesterResult
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(16)
                        RadioButton {
                            id: allowList
                            actionId: "hidhide.listMode"
                            autoExclusive: false
                            checkable: false
                            text: "Allow list"
                            enabled: _hh.installed && _hh.gremlinControl
                            property bool shown: !_hh.inverseOn
                            onShownChanged: if (!pressed) checked = shown
                            Component.onCompleted: checked = shown
                            onClicked: _win._act("hidhide.listMode", { mode: "allow" })
                        }
                        RadioButton {
                            id: blockList
                            actionId: "hidhide.listMode"
                            autoExclusive: false
                            checkable: false
                            text: "Block list"
                            enabled: _hh.installed && _hh.gremlinControl
                            property bool shown: _hh.inverseOn
                            onShownChanged: if (!pressed) checked = shown
                            Component.onCompleted: checked = shown
                            onClicked: _win._act("hidhide.listMode", { mode: "block" })
                        }
                    }

                    Label {
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                        color: Style.fgMuted
                        font.pixelSize: Style.dp(12)
                        text: "Allow list: only these programs can see the hidden controllers. Block list: these programs can't see them. Gremlin-Platforms can see them in both modes."
                    }

                    ListView {
                        id: _games
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.minimumHeight: Style.dp(48)
                        clip: true
                        spacing: Style.dp(6)
                        boundsBehavior: Flickable.StopAtBounds
                        model: _hh.gameCount
                        ScrollBar.vertical: ScrollBar {
                            policy: ScrollBar.AlwaysOn
                            width: Style.dp(10)
                            contentItem: Rectangle {
                                implicitWidth: Style.dp(8)
                                radius: Style.dp(3)
                                color: parent.pressed ? Style.fg : (parent.hovered ? Style.fgMuted : Style.lineStrong)
                            }
                        }
                        delegate: Rectangle {
                            required property int index
                            width: ListView.view.width - Style.dp(12)
                            height: Style.dp(44)
                            radius: Style.dp(3)
                            color: Style.bgPage
                            border.color: Style.line
                            property var row: _hh.gameAt(index)
                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: Style.dp(8)
                                ColumnLayout {
                                    spacing: 0
                                    Layout.fillWidth: true
                                    Label {
                                        text: row.name
                                        color: Style.fg
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                    Label {
                                        text: row.path
                                        color: Style.fgMuted
                                        font.pixelSize: Style.dp(11)
                                        elide: Text.ElideMiddle
                                        Layout.fillWidth: true
                                    }
                                }
                                DangerButton {
                                    objectName: "hidHideRemoveProgram"
                                    actionId: "hidhide.program.remove"
                                    text: "Remove"
                                    onClicked: _win._act("hidhide.program.remove", { row: row.path })
                                }
                            }
                        }
                    }

                    EmptyState {
                        id: _noPrograms
                        objectName: "hidHideNoPrograms"
                        visible: _hh.gameCount === 0
                        Layout.fillWidth: true
                        text: _hh.inverseOn
                              ? "Add a program here to block it from the hidden controllers."
                              : "Add a program here to let it see the hidden controllers. Gremlin-Platforms can still see them."
                        // No button: Add Program is just above.
                    }
                }
            }
        }
    }
}
