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
import Gremlin.Menus
import "row_lookup.js" as RowLookup

// Screen Saver Mode (12 S1-S20): Gremlin's own idle time from the keyboard
// and mouse only; two timers on it, the screen saver and the displays off,
// each with its own switch and wait.
// The status is read once a second while the window is open; three
// sections (Devices, Programs, System; S12, S13, S17) list what keeps the
// PC awake, each with its own Refresh button.
// The switch, Test now and the description stay at the top; below them three
// tabs (S28): Settings, Devices (the devices that never go quiet, S27) and
// Wake PC, the keyboards and mice allowed to reset the idle time; a key or
// button pressed while Wake PC is open selects its device (S30).
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _win
    objectName: "screenSaverModeWindow"

    // Opens at the size it was left at (capped to the screen).
    ToolWindowMemory {
        host: _win
        name: "screenSaverMode"
        defaultWidth: Math.max(Style.dp(760), _win.minimumWidth)
        defaultHeight: Math.max(Style.dp(820), _win.minimumHeight)
    }
    width: 760
    height: 820
    minimumWidth: Style.fitWidth(Style.dp(620), Screen)
    minimumHeight: Style.fitHeight(Style.dp(480), Screen)
    title: "Screen Saver Mode"
    color: Style.background
    U.Universal.theme: Style.theme

    EscapeCloses { host: _win }

    // The Rust ScreenSaverModeModel (Gremlin.Backend); it lives as long as this
    // window.
    readonly property ScreenSaverModeModel _ssm: ScreenSaverModeModel {}
    readonly property ScreenSaverModeModel ssm: _ssm

    onVisibleChanged: _ssm.setOpen(visible)
    Component.onCompleted: {
        _ssm.setOpen(visible)
        _declare()
    }
    onClosing: {
        _ssm.setOpen(false)
        Commands.closeWindow(_actions)
    }

    // Declared actions (13 S119-S125): this window's key is "screenSaver".
    property string _actions: ""
    function _act(id, args) { return Commands.runOwn(_actions, id, args || {}) }
    // The device, program or wake row a row argument names (name or key, any case).
    // The shared lookup (row_lookup.js). _need throws not_found, or bad_args when several rows
    // are called that; _find, for `reason`, answers null for none or several; _ok, for `enabled`,
    // is false for none, true for several (the run then refuses with bad_args, which says why)
    // and else what test(row) says.
    function _ofKind(list, kind) {
        return (list || []).filter((r) => !kind || r.kind === kind)
    }
    // A device's key, a wake row's id; a program has none, so its key is "<kind>:<name>".
    function _rowKey(r) {
        if (r.key || r.id)
            return String(r.key || r.id)
        return r.kind !== undefined && r.name !== undefined ? String(r.kind) + ":" + String(r.name) : ""
    }
    function _need(list, row, kind) {
        return RowLookup.find(_ofKind(list, kind), row, _rowKey, (r) => r.name)
    }
    function _find(list, row, kind) {
        return RowLookup.lookup(_ofKind(list, kind), row, _rowKey, (r) => r.name).row || null
    }
    function _ok(list, row, kind, test) {
        return RowLookup.ask(_ofKind(list, kind), row, _rowKey, (r) => r.name, test)
    }
    function _names(list) { return RowLookup.choices(list || [], _rowKey, (r) => r.name) }
    function _programRows() { return (_ssm.programs || []).concat(_ssm.system || []) }
    function _needProgram(row, kind) { return _need(_programRows(), row, kind) }
    function _program(row, kind) { return _find(_programRows(), row, kind) }
    readonly property var _tabNames: ["Settings", "Devices", "Wake PC"]
    function _rowArg(about, list) {
        return { name: "row", type: "string", required: true, about: about, choices: list }
    }
    function _declare() {
        _actions = Commands.openWindow(_win, "screenSaver")
        Commands.defineActions(_actions, [
            { id: "screenSaver.enable", text: "Screen Saver Mode",
              args: [{ name: "on", type: "bool", required: true, about: "True to turn Screen Saver Mode on." }],
              checked: function() { return _ssm.enabled },
              run: function(a) { _ssm.setEnabled(!!a.on); _enabled.checked = !!a.on } },
            { id: "screenSaver.test", text: "Test now",
              enabled: function() { return _testNow.countdown > 0 || _ssm.canTest !== false },
              reason: function() { return "Turn Screen Saver Mode on first" },
              run: function() { _testNow.countdown > 0 ? _ssm.cancelTest() : _ssm.testNow() } },
            { id: "screenSaver.saver.enable", text: "Screen saver timer",
              args: [{ name: "on", type: "bool", required: true, about: "True to turn the screen saver timer on." }],
              checked: function() { return _ssm.saverOn },
              run: function(a) { _ssm.setSaverOn(!!a.on) } },
            { id: "screenSaver.saver.clearWait", text: "Use Windows' time (screen saver)",
              run: function() { _saverRow.dropTyped(); _ssm.clearSaverWait() } },
            { id: "screenSaver.off.enable", text: "Power off displays timer",
              args: [{ name: "on", type: "bool", required: true, about: "True to turn the display power-off timer on." }],
              checked: function() { return _ssm.offOn },
              run: function(a) { _ssm.setOffOn(!!a.on) } },
            { id: "screenSaver.off.clearWait", text: "Use Windows' time (power off displays)",
              run: function() { _offRow.dropTyped(); _ssm.clearOffWait() } },
            { id: "screenSaver.holdFullscreen", text: "Hold off during full-screen programs",
              args: [{ name: "on", type: "bool", required: true, about: "True to hold off during full-screen programs." }],
              checked: function() { return _ssm.holdFullscreen },
              run: function(a) { _ssm.setHoldFullscreen(!!a.on) } },
            { id: "screenSaver.holdController", text: "Hold off while a game controller is in use",
              args: [{ name: "on", type: "bool", required: true, about: "True to hold off while a controller is in use." }],
              checked: function() { return _ssm.holdController },
              run: function(a) { _ssm.setHoldController(!!a.on) } },
            { id: "screenSaver.showTab", text: "Show tab",
              args: [{ name: "tab", type: "choice", required: true, about: "The tab to show.",
                       choices: function() { return _win._tabNames } }],
              enabled: function(a) { return _win._tabNames.indexOf(a.tab) >= 0 },
              reason: function(a) { return "No tab called " + a.tab + "." },
              run: function(a) { _tabs.currentIndex = _win._tabNames.indexOf(a.tab) } },
            { id: "screenSaver.devices.show", text: "Open Devices",
              run: function() { _tabs.currentIndex = 1 } },
            { id: "screenSaver.devices.refresh", text: "Refresh Devices",
              enabled: function() { return !_ssm.scanningDevices },
              reason: function() { return "Devices are being checked." },
              run: function() { _ssm.refreshDevices() } },
            { id: "screenSaver.devices.retry", text: "Try again (device list)",
              enabled: function() { return !!_ssm.devicesBackRetry },
              reason: function() { return "There is nothing to try again." },
              run: function() { _ssm.retryDevices() } },
            { id: "screenSaver.helper.tryAgain", text: "Try again (helper)",
              enabled: function() { return _ssm.helperMessage.length > 0 },
              reason: function() { return "The helper has no problem to retry." },
              run: function() { _ssm.tryAgain() } },
            { id: "screenSaver.programs.refresh", text: "Refresh Programs",
              enabled: function() { return !_ssm.scanningPrograms },
              reason: function() { return "Programs are being checked." },
              run: function() { _ssm.refreshPrograms() } },
            { id: "screenSaver.system.refresh", text: "Refresh System",
              enabled: function() { return !_ssm.scanningSystem },
              reason: function() { return "The system is being checked." },
              run: function() { _ssm.refreshSystem() } },
            { id: "screenSaver.ignore", text: "Ignore a program",
              args: [_win._rowArg("The program's key (its kind, a colon, its name), or its shown name when only one row has it.", function() { return _win._names(_win._programRows()) }),
                     { name: "on", type: "bool", required: true, about: "True to ignore the program." },
                     { name: "kind", type: "string", required: false, about: "Its kind, to tell two rows of one name apart." }],
              enabled: function(a) { return _win._ok(_win._programRows(), a.row, a.kind) && _ssm.pendingIgnore.length === 0 },
              reason: function(a) { return _win._program(a.row, a.kind) ? "A change is still being saved." : "No program called " + a.row + "." },
              run: function(a) { var p = _win._needProgram(a.row, a.kind); _ssm.setIgnored(p.name, !!a.on, p.kind) } },
            { id: "screenSaver.device.choose", text: "Choose Automatic or Manual",
              args: [_win._rowArg("The device's shown name or key.", function() { return _win._names(_ssm.devices) }),
                     { name: "choice", type: "choice", required: true, about: "Automatic or manual.",
                       choices: function() { return ["automatic", "manual"] } }],
              enabled: function(a) { return _win._ok(_ssm.devices, a.row, undefined, function(d) { return !d.virtual }) },
              reason: function(a) { return _win._find(_ssm.devices, a.row) ? "A virtual device has no choice." : "No device called " + a.row + "." },
              run: function(a) { _ssm.setDeviceChoice(_win._need(_ssm.devices, a.row).key, a.choice) } },
            { id: "screenSaver.device.remove", text: "Remove device",
              args: [_win._rowArg("The device's shown name or key.", function() { return _win._names(_ssm.devices) })],
              enabled: function(a) { return _win._ok(_ssm.devices, a.row) },
              reason: function(a) { return "No device called " + a.row + "." },
              run: function(a) { _ssm.removeDevice(_win._need(_ssm.devices, a.row).key) } },
            { id: "screenSaver.wake.select", text: "Wake the PC from a device",
              args: [_win._rowArg("The device's shown name.", function() { return _win._names(_ssm.wakeRows) }),
                     { name: "on", type: "bool", required: true, about: "True to let the device wake the PC." }],
              enabled: function(a) { return _win._ok(_ssm.wakeRows, a.row) },
              reason: function(a) { return "No device called " + a.row + "." },
              run: function(a) { _ssm.setWakeSelected(_win._need(_ssm.wakeRows, a.row).id, !!a.on) } }
        ])
    }
    Component.onDestruction: Commands.closeWindow(_actions)

    // S30: presses are detected only while the Wake PC tab is shown.
    readonly property bool wakeShown: visible && _tabs.currentIndex === 2
    onWakeShownChanged: _ssm.wakeTabOpen(wakeShown)

    // One timer (S4, S5): its switch, its wait box (minutes; empty shows
    // Windows' time greyed and uses it), ✕ to clear, Windows' time named
    // next to it, and the row's problem under it. The typed wait is saved
    // when the box is left or Enter is pressed; text that isn't a time goes
    // back to what is saved.
    component TimerRow: ColumnLayout {
        id: _row
        property string title
        property bool on
        property string waitText
        property string placeholder
        property string windowsLabel
        property string problem
        property string switchName
        property string boxName
        property string clearName
        property string windowsName
        property string problemName
        property string switchAction
        property string clearAction
        property var setWait: function(text) { return true }
        // What a click on the clear button does first (it moves focus out of the box):
        // the action runs it too, so typed text that was never entered is dropped.
        function dropTyped() {
            _box.focus = false
            _box.text = ""
        }
        Layout.fillWidth: true
        spacing: Style.dp(4)
        RowLayout {
            spacing: Style.dp(8)
            Switch {
                objectName: _row.switchName
                actionId: _row.switchAction
                Layout.preferredWidth: Style.dp(200)
                text: _row.title
                property bool shown: _row.on
                onShownChanged: if (!pressed) checked = shown
                Component.onCompleted: checked = shown
                onToggled: _win._act(_row.switchAction, { on: checked })
            }
            TextField {
                id: _box
                objectName: _row.boxName
                Layout.preferredWidth: Style.dp(110)
                placeholderText: _row.placeholder
                validator: RegularExpressionValidator {
                    regularExpression: /^\s*\d{0,3}([.,]\d{0,2})?\s*(min)?\s*$/
                }
                property string saved: _row.waitText
                onSavedChanged: if (!activeFocus) text = saved
                Component.onCompleted: text = saved
                onEditingFinished: {
                    if (!_row.setWait(text))
                        text = _row.waitText
                }
            }
            Label {
                text: "min"
                color: Style.fgMuted
                visible: _box.text.length > 0
            }
            ToolButton {
                objectName: _row.clearName
                actionId: _row.clearAction
                text: "✕"
                visible: _box.text.length > 0
                ToolTip.visible: hovered
                ToolTip.text: "Use Windows' time"
                onClicked: _win._act(_row.clearAction)
            }
            Label {
                objectName: _row.windowsName
                text: _row.windowsLabel
                color: _box.text.length > 0 ? Style.fgMuted : Style.fg
            }
        }
        Label {
            objectName: _row.problemName
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            visible: text.length > 0
            text: _row.problem
            color: Style.dangerText
        }
    }

    // A framed section of "What keeps the PC awake": title, its Refresh
    // button on the right, a one-line description, then its list.
    component AwakeSection: Rectangle {
        id: _section
        property string title
        property string description
        property string buttonName
        property string buttonText
        property bool buttonEnabled: true
        property string buttonAction
        default property alias content: _content.data
        Layout.fillWidth: true
        implicitHeight: _col.implicitHeight + Style.dp(24)
        radius: Style.dp(4)
        color: Style.backgroundShade
        border.color: Style.line
        ColumnLayout {
            id: _col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: Style.dp(12)
            spacing: Style.dp(6)
            RowLayout {
                Layout.fillWidth: true
                Label {
                    Layout.fillWidth: true
                    text: _section.title
                    font.bold: true
                    color: Style.fg
                }
                Button {
                    objectName: _section.buttonName
                    actionId: _section.buttonAction
                    text: _section.buttonText
                    enabled: _section.buttonEnabled
                    onClicked: _win._act(_section.buttonAction)
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                visible: text.length > 0
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
                text: _section.description
            }
            ColumnLayout {
                id: _content
                Layout.fillWidth: true
                spacing: Style.dp(4)
            }
        }
    }

    // The Programs or System list (S13, S14, S17): name, "(driver)" or
    // "(service)", "also keeps the PC awake", the detail line, Ignore.
    component RequestList: ColumnLayout {
        id: _list
        property var ssm
        property var rows: []
        property string listName
        property string heading
        property string message
        property string messageName
        Layout.fillWidth: true
        spacing: Style.dp(4)
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(4)
            visible: _list.rows.length > 0
            Label { text: _list.heading; color: Style.fgMuted; Layout.fillWidth: true }
            Label { text: "Ignore"; color: Style.fgMuted }
        }
        ListView {
            objectName: _list.listName
            Layout.fillWidth: true
            Layout.preferredHeight: contentHeight
            interactive: false
            model: _list.rows
            delegate: RowLayout {
                id: _rowItem
                required property var modelData
                width: ListView.view.width
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(4)
                        Label {
                            objectName: "ssmProgramName"
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Layout.maximumWidth: _kindWord.visible ? Math.ceil(implicitWidth) : Infinity
                            elide: Text.ElideMiddle
                            text: _rowItem.modelData.name
                            color: Style.fg
                        }
                        Label {
                            id: _kindWord
                            objectName: "ssmProgramKind"
                            visible: (_rowItem.modelData.kindWord || "").length > 0
                            text: "(" + (_rowItem.modelData.kindWord || "") + ")"
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                        }
                        Item { Layout.fillWidth: true; visible: _kindWord.visible }
                    }
                    Label {
                        objectName: "ssmAlsoAwake"
                        visible: !!_rowItem.modelData.alsoAwake
                        text: "also keeps the PC awake"
                        color: Style.fgMuted
                        font.pixelSize: Style.dp(12)
                    }
                    Label {
                        objectName: "ssmProgramDetail"
                        Layout.fillWidth: true
                        visible: (_rowItem.modelData.detail || "").length > 0
                        wrapMode: Text.Wrap
                        text: _rowItem.modelData.detail || ""
                        color: Style.fgMuted
                        font.pixelSize: Style.dp(12)
                    }
                }
                Switch {
                    id: _ignore
                    objectName: "ssmIgnoreSwitch"
                    actionId: "screenSaver.ignore"
                    enabled: _list.ssm.pendingIgnore.length === 0
                    // What Windows has, read again after every change, so a
                    // refused one goes back (S14). Every row has it:
                    // programs, drivers and services alike.
                    function reread() {
                        checked = _list.ssm.isIgnored(_rowItem.modelData.name, _rowItem.modelData.kind)
                    }
                    Component.onCompleted: reread()
                    onToggled: _win._act("screenSaver.ignore", {
                        row: _win._rowKey(_rowItem.modelData), on: checked })
                    Connections {
                        target: _list.ssm
                        function onProgramsChanged() { _ignore.reread() }
                        function onSystemChanged() { _ignore.reread() }
                    }
                }
            }
        }
        Label {
            objectName: _list.messageName
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            visible: text.length > 0
            color: Style.fgMuted
            font.pixelSize: Style.dp(12)
            text: _list.message
        }
    }

    // A device row's Automatic or Manual cell (S35): its radio button in the
    // middle. A virtual device is never switched off: locked on Manual.
    component ChoiceCell: Item {
        id: _cell
        property string choiceName
        property string choice
        property string word
        property var device
        property ButtonGroup group
        property string choiceAction
        implicitHeight: _radio.implicitHeight
        RadioButton {
            id: _radio
            objectName: _cell.choiceName
            actionId: _cell.choiceAction
            anchors.centerIn: parent
            ButtonGroup.group: _cell.group
            enabled: !_cell.device.virtual
            readonly property bool shown:
                (!_cell.device.virtual && _cell.device.choice === "automatic")
                === (_cell.choice === "automatic")
            onShownChanged: checked = shown
            Component.onCompleted: checked = shown
            onToggled: if (checked) _win._act(_cell.choiceAction, {
                row: _win._rowKey(_cell.device), choice: _cell.choice })
            Accessible.name: _cell.device.name + ": " + _cell.word
        }
    }

    // S28: a tab, a third of the bar; the open one is filled in and larger.
    component FullTab: TabButton {
        id: _tab
        actionId: "screenSaver.showTab"
        onClicked: _win._act("screenSaver.showTab", { tab: text })
        contentItem: Text {
            text: _tab.text
            font.pixelSize: _tab.checked ? Style.dp(17) : Style.dp(14)
            font.bold: _tab.checked
            color: _tab.checked ? Style.fgStrong : Style.fg
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        background: Rectangle {
            implicitHeight: Style.dp(42)
            color: _tab.checked ? Style.bgSelected
                 : _tab.hovered ? Style.bgHover : Style.backgroundShade
            border.width: _tab.visualFocus ? 2 : 1
            border.color: _tab.visualFocus ? Style.accent : Style.line
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: Style.dp(3)
                visible: _tab.checked
                color: Style.accent
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // S2: the on/off switch; Test now on the right.
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(10)
            Layout.leftMargin: Style.dp(16)
            Layout.rightMargin: Style.dp(16)
            Switch {
                id: _enabled
                objectName: "ssmEnabled"
                actionId: "screenSaver.enable"
                text: "Screen Saver Mode"
                font.bold: true
                property bool shown: _ssm.enabled
                onShownChanged: if (!pressed) checked = shown
                Component.onCompleted: checked = shown
                onToggled: _win._act("screenSaver.enable", { on: checked })
            }
            Item { Layout.fillWidth: true }
            Button {
                id: _testNow
                objectName: "ssmTestNow"
                actionId: "screenSaver.test"
                highlighted: true
                // Greyed unless Screen Saver Mode is on (canTest);
                // a running countdown can always be cancelled.
                enabled: countdown > 0 || _ssm.canTest !== false
                readonly property int countdown: _ssm.testCountdown || 0
                text: countdown > 0 ? "Cancel test (" + countdown + ")" : "Test now"
                onClicked: _win._act("screenSaver.test")
            }
            // A greyed button gets no hover of its own: the reason sits beside it.
            DisabledReason { target: _testNow; reason: "Turn Screen Saver Mode on first" }
        }
        Label {
            objectName: "ssmDescription"
            Layout.fillWidth: true
            Layout.bottomMargin: Style.dp(10)
            Layout.leftMargin: Style.dp(16)
            Layout.rightMargin: Style.dp(16)
            wrapMode: Text.Wrap
            color: Style.fgMuted
            text: "The program tracks idle time from your keyboard and mouse only, so sticks "
                  + "and other devices that never go quiet can't keep your screens on. "
                  + "It works only while Gremlin-Platforms is open. "
                  + "Test now runs the whole sequence after 5 seconds."
        }

        TabBar {
            id: _tabs
            objectName: "ssmTabs"
            Layout.fillWidth: true
            // Each tab is a third of the column the bar sits in, and the bar's own
            // implicitWidth is that width too: the style's default (the tabs' sum)
            // reads tab widths, so it would be a binding loop (audit K1).
            implicitWidth: parent.width
            spacing: 0
            FullTab { objectName: "ssmTabSettings"; text: "Settings"; width: _tabs.parent.width / 3 }
            FullTab { objectName: "ssmTabDevices"; text: "Devices"; width: _tabs.parent.width / 3 }
            FullTab { objectName: "ssmTabWake"; text: "Wake PC"; width: _tabs.parent.width / 3 }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: _tabs.currentIndex

            ScrollView {
                id: _scroll
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    id: _body
                    width: _scroll.availableWidth
                    spacing: Style.dp(10)

                    Item { Layout.preferredHeight: Style.dp(6) }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        spacing: Style.dp(8)

                        // S4, S5: two timers, each with its own switch and wait.
                        SectionHeading { Layout.fillWidth: true; text: "Timers" }
                        TimerRow {
                            id: _saverRow
                            title: "Screen saver"
                            on: _ssm.saverOn
                            waitText: _ssm.saverWaitText
                            placeholder: _ssm.saverWindowsWaitText
                            windowsLabel: _ssm.saverWindowsWaitLabel
                            problem: _ssm.saverProblemText
                            switchName: "ssmSaverOn"
                            switchAction: "screenSaver.saver.enable"
                            clearAction: "screenSaver.saver.clearWait"
                            boxName: "ssmSaverWaitBox"
                            clearName: "ssmSaverWaitClear"
                            windowsName: "ssmSaverWindowsWait"
                            problemName: "ssmSaverProblem"
                            setWait: function(text) { return _ssm.setSaverWaitText(text) }
                        }
                        TimerRow {
                            id: _offRow
                            title: "Power off displays"
                            on: _ssm.offOn
                            waitText: _ssm.offWaitText
                            placeholder: _ssm.offWindowsWaitText
                            windowsLabel: _ssm.offWindowsWaitLabel
                            problem: _ssm.offProblemText
                            switchName: "ssmOffOn"
                            switchAction: "screenSaver.off.enable"
                            clearAction: "screenSaver.off.clearWait"
                            boxName: "ssmOffWaitBox"
                            clearName: "ssmOffWaitClear"
                            windowsName: "ssmOffWindowsWait"
                            problemName: "ssmOffProblem"
                            setWait: function(text) { return _ssm.setOffWaitText(text) }
                        }
                        // Wait for devices to switch off: no switch, seconds.
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Style.dp(8)
                            Label {
                                Layout.preferredWidth: Style.dp(200)
                                text: "Wait for devices to switch off"
                                color: Style.fg
                                elide: Text.ElideRight
                            }
                            TextField {
                                id: _waitBox
                                objectName: "ssmDevicesWait"
                                Layout.preferredWidth: Style.dp(110)
                                validator: RegularExpressionValidator {
                                    regularExpression: /^\s*\d{0,2}\s*(s)?\s*$/
                                }
                                readonly property int saved: _ssm.devicesWaitS || 10
                                function show() { text = saved + " s" }
                                onSavedChanged: if (!activeFocus) show()
                                Component.onCompleted: show()
                                onEditingFinished: {
                                    var n = parseInt(text)
                                    if (isNaN(n)) { show(); return }
                                    n = Math.max(1, Math.min(60, n))
                                    _ssm.setDevicesWaitS(n)
                                    text = n + " s"
                                }
                            }
                            Label {
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                                text: "at most. The displays go off as soon as the devices are done."
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                            text: "Both count from your last keyboard or mouse input."
                        }
                        Label {
                            objectName: "ssmOrderWarning"
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            visible: text.length > 0
                            text: _ssm.orderWarning
                            color: Style.warn
                        }

                        // S7
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Style.dp(8)
                            Switch {
                                objectName: "ssmHoldFullscreen"
                                actionId: "screenSaver.holdFullscreen"
                                text: "Hold off during full-screen programs"
                                property bool shown: _ssm.holdFullscreen
                                onShownChanged: if (!pressed) checked = shown
                                Component.onCompleted: checked = shown
                                onToggled: _win._act("screenSaver.holdFullscreen", { on: checked })
                            }
                            Label {
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                                text: "Gremlin-Platforms' own window never counts"
                            }
                        }

                        // S7b: hold off while a game controller is in use.
                        Switch {
                            id: _holdController
                            objectName: "ssmHoldController"
                            actionId: "screenSaver.holdController"
                            text: "Hold off while a game controller is in use"
                            property bool shown: _ssm.holdController
                            onShownChanged: if (!pressed) checked = shown
                            Component.onCompleted: checked = shown
                            onToggled: _win._act("screenSaver.holdController", { on: checked })
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Layout.leftMargin: Style.dp(32)
                            spacing: Style.dp(8)
                            enabled: _holdController.checked
                            Label {
                                Layout.preferredWidth: Style.dp(130)
                                text: "Movement needed"
                                color: Style.fg
                                elide: Text.ElideRight
                            }
                            TextField {
                                objectName: "ssmControllerMovement"
                                Layout.preferredWidth: Style.dp(70)
                                validator: IntValidator { bottom: 0; top: 99 }
                                readonly property int saved: _ssm.controllerMovementPct || 5
                                function show() { text = String(saved) }
                                onSavedChanged: if (!activeFocus) show()
                                Component.onCompleted: show()
                                onEditingFinished: {
                                    var n = parseInt(text)
                                    if (isNaN(n)) { show(); return }
                                    n = Math.max(1, Math.min(50, n))
                                    _ssm.setControllerMovementPct(n)
                                    text = String(n)
                                }
                            }
                            Label {
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                                text: "% of the axis range, within 1 second"
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Layout.leftMargin: Style.dp(32)
                            spacing: Style.dp(8)
                            enabled: _holdController.checked
                            Label {
                                Layout.preferredWidth: Style.dp(130)
                                text: "Hold for"
                                color: Style.fg
                                elide: Text.ElideRight
                            }
                            TextField {
                                objectName: "ssmControllerHold"
                                Layout.preferredWidth: Style.dp(70)
                                validator: IntValidator { bottom: 0; top: 99 }
                                readonly property int saved: _ssm.controllerHoldMin || 5
                                function show() { text = String(saved) }
                                onSavedChanged: if (!activeFocus) show()
                                Component.onCompleted: show()
                                onEditingFinished: {
                                    var n = parseInt(text)
                                    if (isNaN(n)) { show(); return }
                                    n = Math.max(1, Math.min(60, n))
                                    _ssm.setControllerHoldMin(n)
                                    text = String(n)
                                }
                            }
                            Label {
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                color: Style.fgMuted
                                font.pixelSize: Style.dp(12)
                                text: "minutes after the last button press or movement"
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            Layout.leftMargin: Style.dp(32)
                            wrapMode: Text.Wrap
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                            text: "Buttons and hats always count. A throttle resting anywhere doesn't. Devices on the Devices tab and the program's own vJoy and Xbox outputs never count."
                        }

                        // S9, S15: the status table (label | value · detail).
                        SectionHeading { Layout.fillWidth: true; text: "Status" }
                        GridLayout {
                            objectName: "ssmStatusGrid"
                            Layout.fillWidth: true
                            columns: 2
                            columnSpacing: Style.dp(12)
                            rowSpacing: Style.dp(4)
                            Repeater {
                                model: _ssm.statusRows || []
                                delegate: Item {
                                    id: _stRow
                                    required property var modelData
                                    required property int index
                                    Layout.columnSpan: 2
                                    Layout.fillWidth: true
                                    implicitHeight: _stLine.implicitHeight
                                    RowLayout {
                                        id: _stLine
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        spacing: Style.dp(12)
                                        Label {
                                            objectName: "ssmStatusLabel_" + _stRow.index
                                            Layout.preferredWidth: Style.dp(150)
                                            Layout.alignment: Qt.AlignTop
                                            text: _stRow.modelData.label || ""
                                            color: Style.fgMuted
                                        }
                                        Flow {
                                            Layout.fillWidth: true
                                            // 63: a long line wraps inside the column.
                                            Label {
                                                objectName: "ssmStatusValue_" + _stRow.index
                                                width: Math.min(implicitWidth, parent.width)
                                                wrapMode: Text.Wrap
                                                text: _stRow.modelData.value || ""
                                                color: _stRow.modelData.tone === "ok" ? Style.okText
                                                     : _stRow.modelData.tone === "warn" ? Style.warn : Style.fg
                                            }
                                            Label {
                                                objectName: "ssmStatusDetail_" + _stRow.index
                                                width: Math.min(implicitWidth, parent.width)
                                                wrapMode: Text.Wrap
                                                visible: text.length > 0
                                                text: (_stRow.modelData.detail || "").length > 0
                                                      ? " · " + _stRow.modelData.detail : ""
                                                color: Style.fgMuted
                                                font.pixelSize: Style.dp(12)
                                            }
                                        }
                                        Button {
                                            objectName: "ssmDevicesRetry"
                                            actionId: "screenSaver.devices.retry"
                                            visible: _stRow.index === 8 && !!(_ssm && _ssm.devicesBackRetry)
                                            text: "Try again"
                                            onClicked: _win._act("screenSaver.devices.retry")
                                        }
                                    }
                                }
                            }
                        }
                        Label {
                            objectName: "ssmProblemText"
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            visible: text.length > 0
                            text: _ssm.problemText
                            color: Style.dangerText
                        }

                        // S12-S14, S17: what keeps the PC awake, in three sections.
                        SectionHeading { Layout.fillWidth: true; text: "What keeps the PC awake" }

                        AwakeSection {
                            objectName: "ssmSectionDevices"
                            title: "Devices"
                            buttonName: "ssmOpenDevices"
                            buttonText: "Open Devices"
                            buttonAction: "screenSaver.devices.show"

                            Label {
                                objectName: "ssmDevicesSummary"
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: _ssm.devicesSummary
                                color: Style.fg
                            }
                        }

                        AwakeSection {
                            objectName: "ssmSectionPrograms"
                            title: "Programs"
                            description: "These programs keep the display on, which holds Screen Saver Mode "
                                         + "off until they stop. This needs administrator rights."
                            buttonName: "ssmRefreshPrograms"
                            buttonText: _ssm.scanningPrograms ? "Checking…" : "🛡 Refresh Programs"
                            buttonEnabled: !_ssm.scanningPrograms
                            buttonAction: "screenSaver.programs.refresh"

                            RequestList {
                                ssm: _ssm
                                rows: _ssm.programs
                                listName: "ssmProgramList"
                                heading: "Program"
                                message: _ssm.programsMessage
                                messageName: "ssmProgramsMessage"
                            }
                        }

                        AwakeSection {
                            objectName: "ssmSectionSystem"
                            title: "System"
                            description: "These programs, drivers and services keep the PC awake. They stop "
                                         + "sleep, not the screens. This needs administrator rights."
                            buttonName: "ssmRefreshSystem"
                            buttonText: _ssm.scanningSystem ? "Checking…" : "🛡 Refresh System"
                            buttonEnabled: !_ssm.scanningSystem
                            buttonAction: "screenSaver.system.refresh"

                            RequestList {
                                ssm: _ssm
                                rows: _ssm.system
                                listName: "ssmSystemList"
                                heading: "Program, driver or service"
                                message: _ssm.systemMessage
                                messageName: "ssmSystemMessage"
                            }
                        }

                        Item { Layout.preferredHeight: Style.dp(10) }
                    }
                }
            }

            // Devices (S27, S35): the remembered devices that never go quiet,
            // one choice each; Refresh Devices never removes a row.
            ScrollView {
                id: _devScroll
                objectName: "ssmDevicesPage"
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    id: _devPage
                    width: _devScroll.availableWidth
                    spacing: Style.dp(8)

                    // The columns after the name, shared by the header and the rows.
                    readonly property real rateWidth: Style.dp(84)
                    readonly property real autoWidth: Math.max(Style.dp(76), Math.ceil(_autoHead.implicitWidth))
                    readonly property real manualWidth: Math.max(Style.dp(64), Math.ceil(_manualHead.implicitWidth))
                    readonly property real removeWidth: Style.dp(84)

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: Style.dp(14)
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        spacing: Style.dp(12)
                        SectionHeading {
                            objectName: "ssmDevicesHeading"
                            Layout.fillWidth: true
                            text: "Devices that never go quiet"
                        }
                        Button {
                            objectName: "ssmRefreshDevices"
                            actionId: "screenSaver.devices.refresh"
                            text: _ssm.scanningDevices ? "Checking… (4 s)" : "Refresh Devices"
                            enabled: !_ssm.scanningDevices
                            onClicked: _win._act("screenSaver.devices.refresh")
                        }
                    }
                    Label {
                        objectName: "ssmDevicesDescription"
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        font.pixelSize: Style.dp(12)
                        text: "The program switches off Automatic devices while the displays are off. "
                              + "Manual devices stay on the list and it leaves them alone."
                    }
                    RowLayout {
                        objectName: "ssmDeviceHeader"
                        Layout.fillWidth: true
                        Layout.topMargin: Style.dp(4)
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        spacing: Style.dp(8)
                        visible: _ssm.devices.length > 0
                        Label {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: "Device"
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                        }
                        Label {
                            // Two lines, so the name has the room.
                            wrapMode: Text.Wrap
                            Layout.preferredWidth: _devPage.rateWidth
                            horizontalAlignment: Text.AlignHCenter
                            text: "Reports per second"
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                        }
                        Label {
                            id: _autoHead
                            Layout.preferredWidth: _devPage.autoWidth
                            horizontalAlignment: Text.AlignHCenter
                            text: "Automatic"
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                        }
                        Label {
                            id: _manualHead
                            Layout.preferredWidth: _devPage.manualWidth
                            horizontalAlignment: Text.AlignHCenter
                            text: "Manual"
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                        }
                        Label {
                            Layout.preferredWidth: _devPage.removeWidth
                            horizontalAlignment: Text.AlignHCenter
                            text: "Remove"
                            color: Style.fgMuted
                            font.pixelSize: Style.dp(12)
                        }
                    }
                    ListView {
                        objectName: "ssmDeviceList"
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        Layout.preferredHeight: contentHeight
                        interactive: false
                        spacing: Style.dp(4)
                        model: _ssm.devices
                        delegate: RowLayout {
                            id: _devRow
                            objectName: "ssmDeviceRow"
                            required property var modelData
                            readonly property bool locked: !!modelData.virtual
                            width: ListView.view.width
                            spacing: Style.dp(8)
                            ButtonGroup { id: _choice }

                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                spacing: 0
                                Label {
                                    objectName: "ssmDeviceName"
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: _devRow.modelData.name
                                    color: Style.fg
                                    HoverHandler { id: _nameHover }
                                    ToolTip.visible: _nameHover.hovered && truncated
                                    ToolTip.text: text
                                }
                                Label {
                                    objectName: "ssmDeviceFound"
                                    Layout.fillWidth: true
                                    visible: text.length > 0
                                    wrapMode: Text.Wrap
                                    text: _devRow.modelData.foundText || ""
                                    color: Style.warn
                                    font.pixelSize: Style.dp(12)
                                }
                                Label {
                                    objectName: "ssmDeviceVirtual"
                                    Layout.fillWidth: true
                                    visible: _devRow.locked
                                    wrapMode: Text.Wrap
                                    text: "(virtual: never switched off)"
                                    color: Style.fgMuted
                                    font.pixelSize: Style.dp(12)
                                }
                            }
                            Label {
                                objectName: "ssmDeviceRate"
                                Layout.preferredWidth: _devPage.rateWidth
                                horizontalAlignment: Text.AlignHCenter
                                // Not found: no rate (S27).
                                text: _devRow.modelData.found ? Math.round(_devRow.modelData.rate) : ""
                                color: Style.fg
                            }
                            ChoiceCell {
                                Layout.preferredWidth: _devPage.autoWidth
                                choiceName: "ssmDeviceAutomatic"
                                choiceAction: "screenSaver.device.choose"
                                choice: "automatic"
                                word: "Automatic"
                                device: _devRow.modelData
                                group: _choice
                            }
                            ChoiceCell {
                                Layout.preferredWidth: _devPage.manualWidth
                                choiceName: "ssmDeviceManual"
                                choiceAction: "screenSaver.device.choose"
                                choice: "manual"
                                word: "Manual"
                                device: _devRow.modelData
                                group: _choice
                            }
                            Button {
                                objectName: "ssmDeviceRemove"
                                actionId: "screenSaver.device.remove"
                                Layout.preferredWidth: _devPage.removeWidth
                                text: "Remove"
                                Accessible.name: "Remove " + _devRow.modelData.name
                                onClicked: _win._act("screenSaver.device.remove", { row: _win._rowKey(_devRow.modelData) })
                            }
                        }
                    }
                    Label {
                        objectName: "ssmDevicesMessage"
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        wrapMode: Text.Wrap
                        visible: text.length > 0
                        color: Style.fgMuted
                        font.pixelSize: Style.dp(12)
                        text: _ssm.devicesMessage
                    }
                    // S26: the helper should run and doesn't.
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        visible: _ssm.helperMessage.length > 0
                        Label {
                            objectName: "ssmHelperMessage"
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            text: _ssm.helperMessage
                            color: Style.dangerText
                        }
                        Button {
                            objectName: "ssmHelperTryAgain"
                            actionId: "screenSaver.helper.tryAgain"
                            text: "Try again"
                            onClicked: _win._act("screenSaver.helper.tryAgain")
                        }
                    }

                    Item { Layout.preferredHeight: Style.dp(10) }
                }
            }

            // Wake PC (S28-S30): one row per physical keyboard or mouse, with a
            // checkbox; the note says how it was selected; an unplugged selected one stays.
            ScrollView {
                id: _wakeScroll
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    width: _wakeScroll.availableWidth
                    spacing: Style.dp(8)

                    Item { Layout.preferredHeight: Style.dp(6) }

                    SectionHeading {
                        objectName: "ssmWakeHeading"
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        text: "Allow this device to wake the PC"
                    }
                    Label {
                        objectName: "ssmWakeProgramsNote"
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        font.pixelSize: Style.dp(12)
                        text: "Input sent by programs, such as RustDesk or remote desktop, always counts."
                    }
                    ListView {
                        objectName: "ssmWakeList"
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(16)
                        Layout.rightMargin: Style.dp(16)
                        Layout.preferredHeight: contentHeight
                        interactive: false
                        model: _ssm.wakeRows
                        delegate: Item {
                            id: _wakeRow
                            objectName: "ssmWakeRow"
                            required property var modelData
                            width: ListView.view.width
                            implicitHeight: _wakeLine.implicitHeight
                            // S33: lit while the device sends input (about 2 s
                            // after its last), never a change to the checkbox.
                            Rectangle {
                                objectName: "ssmWakeRowHighlight"
                                anchors.fill: parent
                                visible: !!_wakeRow.modelData.inUse
                                color: Style.bgSelected
                                radius: Style.dp(3)
                            }
                            RowLayout {
                                id: _wakeLine
                                anchors.left: parent.left
                                anchors.right: parent.right
                                spacing: Style.dp(8)
                                CheckBox {
                                    id: _wakeSelect
                                    objectName: "ssmWakeSelect"
                                    actionId: "screenSaver.wake.select"
                                    // What is saved, read again after every change.
                                    property bool shown: !!_wakeRow.modelData.selected
                                    onShownChanged: if (!pressed) checked = shown
                                    Component.onCompleted: checked = shown
                                    onToggled: _win._act("screenSaver.wake.select", { row: _win._rowKey(_wakeRow.modelData), on: checked })
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 0
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: Style.dp(6)
                                        Label {
                                            objectName: "ssmWakeName"
                                            Layout.fillWidth: true
                                            Layout.minimumWidth: 0
                                            Layout.maximumWidth: Math.ceil(implicitWidth)
                                            elide: Text.ElideMiddle
                                            text: _wakeRow.modelData.name
                                            color: _wakeRow.modelData.connected ? Style.fg : Style.fgMuted
                                        }
                                        Label {
                                            id: _wakeKinds
                                            objectName: "ssmWakeKinds"
                                            text: [_wakeRow.modelData.kinds,
                                                   _wakeRow.modelData.connected ? "" : "not connected"]
                                                  .filter(function(t) { return t.length > 0 }).join(" · ")
                                            color: Style.fgMuted
                                        }
                                        Item { Layout.fillWidth: true }
                                    }
                                    Label {
                                        objectName: "ssmWakeNote"
                                        Layout.fillWidth: true
                                        visible: text.length > 0
                                        wrapMode: Text.Wrap
                                        // S33: "in use now" after the note while
                                        // the device sends input.
                                        text: _wakeRow.modelData.inUse
                                              ? [_wakeRow.modelData.note, "in use now"]
                                                .filter(function(t) { return t.length > 0 }).join(" · ")
                                              : _wakeRow.modelData.note
                                        color: Style.fgMuted
                                        font.pixelSize: Style.dp(12)
                                    }
                                }
                            }
                        }
                    }

                    Item { Layout.preferredHeight: Style.dp(10) }
                }
            }
        }
    }
}
