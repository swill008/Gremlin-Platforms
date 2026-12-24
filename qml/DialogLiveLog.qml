// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI
import Gremlin.Backend

import "helpers.js" as Helpers
import "confirm.js" as Confirm
import "window_actions.js" as WindowActions

// Debug → Live Log Reader.
// Config: what the program read and saved this run (logs.txt), for checking
// how profiles, modules and other files load.
// Debug: the diagnostic log files that Options › Logs › Diagnostic logs
// writes; Live adds every line the program logs as it happens, whatever
// the Diagnostic logs level (core log_feed.rs).
// Input Monitor: each input the running profile handles and the actions it
// ran (core input_monitor.rs).
// Trace: the selected controls followed from the device to vJoy
// (core trace.rs, LiveLogTrace.qml); tracing keeps running when the
// window closes.
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _win
    // ToolWindowMemory sets the saved or default size when the window opens.
    width: 1000
    height: 640
    // The Trace tab's bar keeps room for its Find box; the window's own
    // margins are 12 a side (GC-TOOLS-3).
    minimumWidth: Style.fitWidth(Math.max(Style.dp(720), _traceTab.neededWidth + Style.dp(24)), Screen)
    minimumHeight: Style.fitHeight(Style.dp(480), Screen)
    title: qsTr("Live Log Reader")
    color: Style.background
    U.Universal.theme: Style.theme

    ToolWindowMemory {
        host: _win
        name: "liveLog"
        defaultWidth: Style.dp(1000)
        defaultHeight: Style.dp(640)
    }

    // The Rust models (Gremlin.Backend); each lives as long as this window.
    readonly property LiveLog _log: LiveLog {}
    readonly property DebugLog _debug: DebugLog {}
    readonly property InputMonitor _monitor: InputMonitor {}
    readonly property TraceView _trace: TraceView {}

    // The colours follow the theme. Set by hand, not with Binding: their
    // notify signal is the shared "changed", which a Binding reports as
    // "changed from elsewhere" on every refresh.
    readonly property var _colours: [String(Style.warn), String(Style.dangerText),
                                     String(Style.fgMuted)]
    function _applyColours() {
        _debug.warningColor = _colours[0]
        _debug.errorColor = _colours[1]
        _debug.dividerColor = _colours[1]
        _monitor.mutedColor = _colours[2]
    }
    on_ColoursChanged: _applyColours()

    // Live and the Input Monitor stop when the window closes (tracing
    // doesn't: Debug › Tracing or the Trace tab turns it off).
    function _stopAll() {
        _debug.live = false
        _monitor.monitoring = false
    }
    onClosing: { _stopAll(); _acts = WindowActions.closeWindow(_acts) }

    // The window's declared actions (13 S119). (`_actions` is a layout below.)
    property string _acts: ""
    function _clearConfig_() {
        _win._askClear("Clear the Config log?",
            "This removes everything shown here. The log starts empty each time the program starts anyway.",
            function() {
                _configView.follow = true
                _log.clear()
            })
    }
    function _clearDebug_() {
        if (_debug.session) {
            _debugView.follow = true
            _debug.clearView()
            return
        }
        _win._askClear(
            "Clear " + _debug.path.split(/[\\/]/).pop() + "?",
            "This removes every line in the file.",
            function() {
                _debugView.follow = true
                _debug.clear()
            })
    }
    // The Log and Show boxes: a click and the actions share these.
    function _fileNames() {
        var out = []
        var m = _file.model
        for (var i = 0; i < m.length; ++i)
            out.push(String(m[i].text))
        return out
    }
    function _chooseFile(text) {
        var m = _file.model
        for (var i = 0; i < m.length; ++i) {
            if (String(m[i].text) === text) {
                _file.currentIndex = i
                _debug.file = m[i].value
                _debugView.toEnd()
                return
            }
        }
    }
    function _chooseLevel(text) {
        var i = _level.find(text)
        if (i >= 0)
            _level.currentIndex = i
        _debug.level = text
    }
    function _declare() {
        var self = _win
        var tabs = ["Config", "Debug", "Input Monitor", "Trace"]
        var boolArg = (about) => [ { name: "checked", type: "bool", required: true, about: about } ]
        Commands.defineActions(_acts, [
            { id: "liveLog.tab", text: qsTr("Tab"),
              args: [ { name: "value", type: "choice", required: true, about: "The tab to show.",
                        choices: () => tabs } ],
              run: (a) => { var i = tabs.indexOf(String(a.value)); if (i >= 0) _tabs.currentIndex = i } },
            { id: "liveLog.config.clearLog", text: qsTr("Clear Log"), destructive: true, undoable: false,
              run: () => { self._clearConfig_() } },
            { id: "liveLog.config.copyAll", text: qsTr("Copy All"), run: () => { self._log.copyAll() } },
            { id: "liveLog.debug.live", text: qsTr("Live"), args: boolArg("True to catch every line as it happens."),
              checked: () => self._debug.live,
              run: (a) => { self._debug.live = a.checked; _debugView.toEnd() } },
            { id: "liveLog.debug.startEmpty", text: qsTr("Start empty"), args: boolArg("True to clear the view when Live starts."),
              checked: () => self._debug.startEmpty,
              run: (a) => { self._debug.startEmpty = a.checked } },
            { id: "liveLog.debug.file", text: qsTr("Log"),
              args: [ { name: "value", type: "choice", required: true, about: "Which log to show, as the Log box lists it.",
                        choices: () => self._fileNames() } ],
              run: (a) => { self._chooseFile(String(a.value)) } },
            { id: "liveLog.debug.level", text: qsTr("Show"),
              args: [ { name: "value", type: "choice", required: true, about: "Which lines to show, as the Show box lists it.",
                        choices: () => ["All", "Info", "Warning", "Error"] } ],
              run: (a) => { self._chooseLevel(String(a.value)) } },
            { id: "liveLog.trace.show", text: qsTr("Show"),
              args: [ { name: "value", type: "choice", required: true, about: "All lines or only warnings.",
                        choices: () => ["All", "Warnings"] } ],
              run: (a) => { self._trace.warningsOnly = String(a.value) === "Warnings" } },
            { id: "liveLog.debug.showFile", text: qsTr("Show Log File"),
              enabled: () => self._debug.session && !self._debug.live,
              reason: () => qsTr("Only after Live has stopped."),
              run: () => { self._debug.showFile(); _debugView.toEnd() } },
            { id: "liveLog.debug.loadWhole", text: qsTr("Load Whole File"),
              enabled: () => self._debug.truncated && !self._debug.session,
              reason: () => qsTr("The whole file is shown already."),
              run: () => { _debugView.follow = true; self._debug.loadWhole() } },
            { id: "liveLog.debug.clearLog", text: qsTr("Clear Log"), destructive: true, undoable: false,
              enabled: () => self._debug.session || (self._debug.exists && self._debug.file !== "all"),
              reason: () => qsTr("Pick one log first; All logs is not cleared at once."),
              run: () => { self._clearDebug_() } },
            // The Log Files window (01 S250), as Debug › Log Files… opens it.
            { id: "liveLog.debug.logFiles", text: qsTr("Log Files\u2026"), run: () => { self._openLogFiles() } },
            { id: "liveLog.debug.copyShown", text: qsTr("Copy Shown"), run: () => { self._debug.copyShown() } },
            { id: "liveLog.debug.saveFeed", text: qsTr("Save Feed\u2026"),
              args: [ { name: "path", type: "string", required: false,
                        about: "The text file to write; without it the Save dialog opens." } ],
              enabled: () => self._debug.session,
              reason: () => qsTr("Only a Live session can be saved."),
              run: (a) => { if (a && a.path) self._debug.saveTo(String(a.path)); else _saveFeed.open() } },
            { id: "liveLog.debug.saveDiagnostics", text: qsTr("Save Diagnostics\u2026"),
              run: () => { Helpers.createComponent("DialogSaveDiagnostics.qml") } },
            { id: "liveLog.monitor.monitor", text: qsTr("Monitor"), args: boolArg("True to watch inputs."),
              checked: () => self._monitor.monitoring,
              run: (a) => { self._monitor.monitoring = a.checked; _monitorView.toEnd() } },
            { id: "liveLog.monitor.showUnbound", text: qsTr("Inputs with no bindings"),
              args: boolArg("True to also show inputs with no bindings."),
              checked: () => self._monitor.showUnbound,
              run: (a) => { self._monitor.showUnbound = a.checked } },
            { id: "liveLog.monitor.clear", text: qsTr("Clear"),
              run: () => { _monitorView.follow = true; self._monitor.clear() } },
            { id: "liveLog.monitor.copyShown", text: qsTr("Copy Shown"), run: () => { self._monitor.copyShown() } },
            // The Trace tab's controls (LiveLogTrace.qml calls these through runAction).
            { id: "liveLog.trace.switch", text: qsTr("Tracing"), args: boolArg("True to turn tracing on."),
              checked: () => self._trace.tracing,
              run: (a) => { self._trace.tracing = a.checked } },
            { id: "liveLog.trace.keepOn", text: qsTr("Keep tracing on after a restart"),
              args: boolArg("True to start tracing again at the next start."),
              checked: () => self._trace.keepOn,
              run: (a) => { self._trace.keepOn = a.checked } },
            { id: "liveLog.trace.point", text: qsTr("Points"),
              args: [ { name: "row", type: "string", required: true, about: "The point's key or shown name.",
                        choices: () => _traceTab.pointNamesShown() },
                      { name: "checked", type: "bool", required: true, about: "True to show that point." } ],
              run: (a) => { _traceTab.pointChosen(String(a.row), a.checked) } },
            { id: "liveLog.trace.clearView", text: qsTr("Clear View"),
              run: () => { _traceTab.follow = true; self._trace.clearView() } },
            { id: "liveLog.trace.logFiles", text: qsTr("Log Files\u2026"), run: () => { self._openLogFiles() } },
            { id: "liveLog.trace.logSettings", text: qsTr("Log file settings"),
              run: () => { self._openLogSettings() } },
            { id: "liveLog.trace.clearLog", text: qsTr("Clear Log"),
              destructive: true, undoable: false,
              enabled: () => self._trace.canClear, reason: () => qsTr("trace.log is empty."),
              run: () => { _traceTab._askClearLog() } },
            // A row is named by its key (a click passes it) or its shown name, through the one
            // shared lookup: no such row is not_found, a name several rows have is bad_args
            // (13 S124).
            { id: "liveLog.trace.select", text: qsTr("Select a control"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The row's key or shown name; a control is \"<device> / <control>\" "
                            + "and a stick's Out-of-step check \"<device> / Out-of-step check\".",
                        choices: () => _traceTab.treeNames() },
                      { name: "checked", type: "bool", required: true, about: "True to select the control, false to clear it." } ],
              run: (a) => { _traceTab.tickNamed(String(a.row), a.checked) } },
            { id: "liveLog.trace.toggleOpen", text: qsTr("Open or close a device"),
              args: [ { name: "row", type: "string", required: true, about: "The device's key or shown name.",
                        choices: () => _traceTab.treeNames() } ],
              run: (a) => { _traceTab.toggleNamed(String(a.row)) } },
            { id: "liveLog.trace.foldList", text: qsTr("Fold the list away"),
              args: boolArg("True to fold the list away to its tab, false to open it."),
              checked: () => _traceTab.listFolded,
              run: (a) => { _traceTab.setListFolded(a.checked) } },
            { id: "liveLog.trace.foldState", text: qsTr("Open or close a State block"),
              args: [ { name: "line", type: "int", required: true,
                        about: "The shown line's number, from 0." } ],
              run: (a) => { self._trace.toggleFold(Number(a.line)) } },
            { id: "liveLog.trace.oscTestMode", text: qsTr("OSC test mode"), args: boolArg("True to turn OSC test mode on."),
              run: (a) => { _traceTab.oscTest.turn(a.checked) } },
            { id: "liveLog.trace.oscSendTest", text: qsTr("Send test message"),
              enabled: () => _traceTab.oscTest.on && !_traceTab.oscTest.busy,
              reason: () => qsTr("Turn OSC test mode on first."),
              run: () => { _traceTab.oscTest.send() } },
            { id: "liveLog.trace.dismissClearError", text: qsTr("Dismiss"),
              enabled: () => self._trace.clearError.length > 0, reason: () => qsTr("There is no error shown."),
              run: () => { self._trace.dismissClearError() } },
            { id: "liveLog.trace.goToNotice", text: qsTr("Go to line"),
              enabled: () => self._trace.notice.length > 0, reason: () => qsTr("There is no notice shown."),
              run: () => { _traceTab.goToNotice() } },
            { id: "liveLog.trace.dismissNotice", text: qsTr("Hide this notice"),
              enabled: () => self._trace.notice.length > 0, reason: () => qsTr("There is no notice shown."),
              run: () => { self._trace.dismissNotice() } }
        ])
    }
    // The Log Files window (01 S250): Debug › Log Files…, the one command.
    function _openLogFiles() { Commands.trigger("debug.logFiles") }
    // Options on its Logs page (S248), where every log file setting is: the page holding the
    // trace's own size row, shown the way Help's "Show me" links show a setting (S139). The
    // Logs page is a section, not a profile page, so showPage can't open it.
    function _openLogSettings() {
        Commands.trigger("tools.options")
        var options = Helpers.windowOf("DialogOptions.qml")
        if (options && typeof options.revealSetting === "function")
            options.revealSetting("Trace file (trace.log) up to (MB)")
    }
    property bool _choicesBack: false
    // Asks once (01 S140, 01 S108); doClear runs only on the red button.
    function _askClear(title, text, doClear) {
        Confirm.ask(_tabs, {
            title: title,
            text: text,
            undoable: false,
            action: "Clear Log",
            onAccept: function() {
                doClear()
            }
        })
    }
    Component.onDestruction: { _stopAll(); _acts = WindowActions.closeWindow(_acts) }

    Timer {
        interval: 400
        running: _win.visible
        repeat: true
        onTriggered: {
            // Timed for the Response Times trace, with what it redrew inside.
            if (_tabs.currentIndex === 0) {
                windowTrace.responseBegin("list.live_log_refresh", "Config")
                _log.refresh()
            } else if (_tabs.currentIndex === 1) {
                windowTrace.responseBegin("list.live_log_refresh", "Debug")
                _debug.refresh()
            } else if (_tabs.currentIndex === 2) {
                windowTrace.responseBegin("list.live_log_refresh", "Input Monitor")
                _monitor.refresh()
            } else {
                return
            }
            windowTrace.responseEnd("list.live_log_refresh")
        }
    }

    Connections {
        target: _log
        function onTextChanged() { _configView.show(_log.text) }
    }

    Connections {
        target: _debug
        function onChanged() {
            _debugView.show(_debug.html)
            _file.currentIndex = _file.indexOfValue(_debug.file)
        }
        // Live added rows to the view itself: only keep to the end.
        function onAppended() { _debugView.added() }
    }

    Connections {
        target: _monitor
        function onChanged() { _monitorView.show(_monitor.html) }
    }

    Component.onCompleted: {
        _acts = Commands.openWindow(_win, "liveLog")
        _declare()
        _applyColours()
        _debug.attachView(_debugView.document)
        _debug.holdView(_debugView.busy)
        // The last tab, Log and Show chosen (Find starts empty, Live off).
        var last = _debug.restoreChoices()
        _tabs.currentIndex = last.tab
        _traceTab.restoreList(last.traceWidth, last.traceFolded)
        _level.currentIndex = Math.max(0, _level.find(_debug.level))
        _file.currentIndex = _file.indexOfValue(_debug.file)
        _choicesBack = true
        // Each view is drawn by its model's change signal (restoreChoices and
        // the first refreshes always send one), not drawn again here: a big
        // log took most of a second for each draw.
        _log.refresh()
        _debug.refresh()
        _monitor.refresh()
    }

    // A red on/off button (Live, Monitor): dark red with ○ when off, bright
    // red with ● when on.
    component RedToggle: Button {
        id: _toggle

        property string caption: ""
        property string tipOn: ""
        property string tipOff: ""

        checkable: true
        ToolTip.visible: hovered
        ToolTip.text: checked ? tipOn : tipOff
        contentItem: Label {
            text: (_toggle.checked ? "● " : "○ ") + _toggle.caption
            color: _toggle.checked || _toggle.hovered ? "white" : Style.dangerText
            font.bold: _toggle.checked
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            implicitWidth: Style.dp(92)
            implicitHeight: Style.dp(32)
            radius: Style.dp(3)
            color: _toggle.checked
                ? (_toggle.hovered ? Style.dangerHover : Style.danger)
                : (_toggle.hovered ? Style.dangerHover : Style.dangerFill)
            border.color: Style.danger
            border.width: Style.dp(1)
        }
    }

    // A yellow note across the page.
    component Note: Rectangle {
        property alias text: _noteText.text

        Layout.fillWidth: true
        implicitHeight: _noteText.implicitHeight + Style.dp(16)
        radius: Style.dp(3)
        color: Style.noteFill
        border.color: Style.noteLine

        Label {
            id: _noteText
            anchors.fill: parent
            anchors.margins: Style.dp(8)
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.WordWrap
            color: Style.noteText
        }
    }

    // A read-only log area that keeps to the end while it is scrolled there.
    // While text is selected it isn't redrawn (that would drop the
    // selection): it shows the latest text from source() once the selection
    // is cleared. A view on a tab that isn't shown is drawn when its tab
    // shows, from source(): a big log took most of a second to draw.
    component LogView: Rectangle {
        id: _area

        // The tab's name, for the Response Times trace.
        property string name: ""
        property bool follow: true
        property int textFormat: TextEdit.PlainText
        // The text to show after a held redraw.
        property var source: null
        readonly property var document: _view.textDocument
        property bool _held: false
        // A draw waits until the tab shows.
        property bool _waiting: false
        // Its document can't take rows in place: text is selected, its tab isn't
        // shown, or a redraw is held or waiting.
        readonly property bool busy: _view.selectedText.length > 0 || !_area.visible
                || _area._held || _area._waiting

        onVisibleChanged: {
            if (_area.visible && _area._waiting && _area.source)
                _area.show(_area.source())
        }

        function show(text) {
            if (_view.selectedText.length > 0) {
                _held = true
                return
            }
            _held = false
            if (!_area.visible && _area.source) {
                _waiting = true
                return
            }
            _waiting = false
            var at = _view.cursorPosition
            windowTrace.responseBegin("list.live_log_draw", _area.name)
            _view.text = text
            windowTrace.responseEnd("list.live_log_draw")
            if (follow) {
                _view.cursorPosition = _view.length
                Qt.callLater(_flick.scrollToEnd)
            } else {
                _view.cursorPosition = Math.min(at, _view.length)
            }
        }

        function toEnd() {
            follow = true
            Qt.callLater(_flick.scrollToEnd)
        }

        // Rows were added to the document directly.
        function added() {
            if (follow && _view.selectedText.length === 0)
                Qt.callLater(_flick.scrollToEnd)
        }

        color: Style.bgPage
        border.color: Style.line
        radius: Style.dp(3)

        Timer {
            id: _redraw
            interval: 60
            onTriggered: {
                if (_area.source)
                    _area.show(_area.source())
            }
        }

        Flickable {
            id: _flick
            anchors.fill: parent
            anchors.margins: Style.dp(2)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.HorizontalAndVerticalFlick
            contentWidth: _view.width
            contentHeight: _view.height

            function scrollToEnd() {
                contentY = Math.max(0, contentHeight - height)
            }

            // New text of another height: to the end when following, else
            // back inside it. When the text got shorter (a long log left for
            // a short one), the text edit doesn't draw the lines now in view
            // (Qt: they stayed blank until a click): it is set once more,
            // once the view has been drawn where it is now.
            property real _lastHeight: 0
            onContentHeightChanged: {
                if (_area.follow)
                    scrollToEnd()
                else
                    contentY = Math.max(0, Math.min(contentY, contentHeight - height))
                if (contentHeight < _lastHeight - 1 && _area.source)
                    _redraw.restart()
                _lastHeight = contentHeight
            }

            onMovementEnded: {
                _area.follow = height <= 0
                        || (contentY + height >= contentHeight - 16)
            }

            TextEdit {
                id: _view
                width: Math.max(_flick.width - Style.dp(14), contentWidth + Style.dp(16))
                height: Math.max(_flick.height - Style.dp(14), contentHeight + topPadding + bottomPadding)
                leftPadding: Style.dp(8)
                topPadding: Style.dp(8)
                rightPadding: Style.dp(8)
                // Room under the last line (clear of the horizontal scroll bar)
                // so the end of the log is plain to see.
                bottomPadding: Style.dp(48)
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.NoWrap
                color: Style.fg
                selectionColor: U.Universal.accent
                selectedTextColor: U.Universal.chromeWhiteColor
                font.family: Style.monoFont
                font.pixelSize: Style.dp(13)
                textFormat: _area.textFormat
                onSelectedTextChanged: {
                    if (selectedText.length === 0 && _area._held && _area.source)
                        _area.show(_area.source())
                }
            }

            ScrollBar.vertical: ScrollBar {
                id: _vbar
                policy: ScrollBar.AlwaysOn
                contentItem: Rectangle {
                    implicitWidth: Style.dp(8)
                    radius: Style.dp(4)
                    color: _vbar.pressed ? Style.fg : Style.fgDisabled
                }
                background: Rectangle {
                    implicitWidth: Style.dp(12)
                    color: Style.bgRaised
                }
            }
            ScrollBar.horizontal: ScrollBar {
                id: _hbar
                policy: ScrollBar.AlwaysOn
                contentItem: Rectangle {
                    implicitHeight: Style.dp(8)
                    radius: Style.dp(4)
                    color: _hbar.pressed ? Style.fg : Style.fgDisabled
                }
                background: Rectangle {
                    implicitHeight: Style.dp(12)
                    color: Style.bgRaised
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(12)
        spacing: Style.dp(8)

        TabBar {
            id: _tabs
            Layout.fillWidth: true
            // Kept once the last choices are back (not while the bar is made).
            onCurrentIndexChanged: if (_win._choicesBack) _debug.saveTab(currentIndex)
            TabButton { actionId: "liveLog.tab"; text: "Config"; width: implicitWidth }
            // A red dot while Live or the monitor runs, seen from any tab.
            TabButton { actionId: "liveLog.tab"; text: _debug.live ? "Debug ●" : "Debug"; width: implicitWidth }
            TabButton {
                actionId: "liveLog.tab"
                text: _monitor.monitoring ? "Input Monitor ●" : "Input Monitor"
                width: implicitWidth
            }
            TabButton {
                objectName: "traceTab"
                actionId: "liveLog.tab"
                text: _trace.tracing ? "Trace ●" : "Trace"
                width: implicitWidth
            }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: _tabs.currentIndex

            // Config: what was read and saved this run.
            ColumnLayout {
                spacing: Style.dp(8)

                Label {
                    text: _log.path
                    color: Style.fgMuted
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                LogView {
                    id: _configView
                    name: "Config"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    source: () => _log.text
                }

                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    DangerButton {
                        id: _clearConfig
                        actionId: "liveLog.config.clearLog"
                        text: qsTr("Clear Log")
                        onClicked: Commands.runOwn(_win._acts, "liveLog.config.clearLog")
                    }
                    Button {
                        actionId: "liveLog.config.copyAll"
                        text: qsTr("Copy All")
                        onClicked: Commands.runOwn(_win._acts, "liveLog.config.copyAll")
                    }
                }
            }

            // Debug: the diagnostic log files; with Live on, a session view that
            // keeps what was shown and adds every new line as it happens.
            ColumnLayout {
                spacing: Style.dp(8)

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(8)

                    RedToggle {
                        id: _liveButton
                        actionId: "liveLog.debug.live"
                        caption: "Live"
                        checked: _debug.live
                        tipOff: "Catch every line the program logs, as it happens"
                        tipOn: "Stop Live (what was caught stays on screen)"
                        onToggled: Commands.runOwn(_win._acts, "liveLog.debug.live", {checked: checked})
                    }
                    CheckBox {
                        actionId: "liveLog.debug.startEmpty"
                        text: "Start empty"
                        checked: _debug.startEmpty
                        onToggled: Commands.runOwn(_win._acts, "liveLog.debug.startEmpty", {checked: checked})
                        ToolTip.visible: hovered
                        ToolTip.text: "Clears the view when Live starts. "
                            + "Otherwise new lines are added to what's shown."
                    }

                    Label {
                        text: "Log"
                        Layout.leftMargin: Style.dp(8)
                    }
                    ComboBox {
                        id: _file
                        objectName: "liveLogFile"
                        textRole: "text"
                        valueRole: "value"
                        implicitContentWidthPolicy: ComboBox.WidestText
                        // While Live runs: its sources (Qt's messages are not
                        // in Live). Otherwise every log, and All logs merges
                        // them; picking one after Live stops leaves the
                        // session for that log.
                        model: _debug.live
                            ? [
                                { text: "All logs", value: "all" },
                                { text: "System", value: "system" },
                                { text: "Scripts", value: "user" },
                                { text: "Events", value: "event" }
                            ]
                            : [
                                { text: "All logs", value: "all" },
                                { text: "System", value: "system" },
                                { text: "Scripts", value: "user" },
                                { text: "Events", value: "event" },
                                { text: "Qt", value: "qt" }
                            ]
                        onModelChanged: currentIndex = indexOfValue(_debug.file)
                        property string actionId: "liveLog.debug.file"
                        onActivated: Commands.runOwn(_win._acts, actionId, {value: currentText})
                    }

                    Label {
                        text: "Show"
                        Layout.leftMargin: Style.dp(8)
                    }
                    ComboBox {
                        id: _level
                        objectName: "liveLogLevel"
                        implicitContentWidthPolicy: ComboBox.WidestText
                        model: ["All", "Info", "Warning", "Error"]
                        property string actionId: "liveLog.debug.level"
                        onActivated: Commands.runOwn(_win._acts, actionId, {value: currentText})
                    }

                    // The shared search box (01 S141); only the shown tab's
                    // takes Ctrl+F.
                    SearchBox {
                        id: _debugFind
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(8)
                        Layout.alignment: Qt.AlignTop
                        tagWindow: "liveLog"
                        placeholder: "Find"
                        count: _debug.shownCount
                        onQueryChanged: _debug.find = query
                    }
                }

                // Nothing new is written while Diagnostic logs is Off (Live
                // still catches everything).
                Note {
                    visible: !_debug.session && !_debug.loggingOn
                    text: "Diagnostic logs are off, so nothing new is written. "
                        + "Pick a level below to turn them on, or use Live."
                }

                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        Layout.fillWidth: true
                        text: _debug.live
                            ? "Live: every line the program logs, as it happens "
                                + "(the files keep the Diagnostic logs level)"
                            : _debug.session ? "Live stopped. Showing this session."
                            : _debug.path
                        color: _debug.live ? Style.dangerText : Style.fgMuted
                        elide: Text.ElideMiddle
                    }
                    Button {
                        actionId: "liveLog.debug.showFile"
                        visible: _debug.session && !_debug.live
                        text: qsTr("Show Log File")
                        onClicked: Commands.runOwn(_win._acts, "liveLog.debug.showFile")
                    }
                    Label {
                        color: Style.fgMuted
                        text: !_debug.session && !_debug.exists ? "No file yet"
                            : _debug.shownCount === _debug.totalCount
                                ? _debug.totalCount + " entries"
                                : _debug.shownCount + " of " + _debug.totalCount + " entries"
                    }
                }

                // A big file: only its end is read until asked for all of it.
                RowLayout {
                    visible: _debug.truncated && !_debug.session
                    Layout.fillWidth: true
                    Label {
                        Layout.fillWidth: true
                        text: "Showing the last " + _debug.tailKilobytes
                            + " KB of a large file."
                        color: Style.fgMuted
                        wrapMode: Text.WordWrap
                    }
                    Button {
                        actionId: "liveLog.debug.loadWhole"
                        text: qsTr("Load Whole File")
                        onClicked: Commands.runOwn(_win._acts, "liveLog.debug.loadWhole")
                    }
                }

                LogView {
                    id: _debugView
                    name: "Debug"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    textFormat: TextEdit.RichText
                    source: () => _debug.html
                    // A log file's new rows go into the view only while it can take them.
                    onBusyChanged: _debug.holdView(busy)
                }

                // Levels on the left, buttons on the right; on a narrow window
                // the buttons go under the levels.
                GridLayout {
                    id: _bottom
                    Layout.fillWidth: true
                    columns: _bottom.width >= _levels.implicitWidth + _actions.implicitWidth
                        + Style.dp(24) ? 2 : 1
                    columnSpacing: Style.dp(16)
                    rowSpacing: Style.dp(8)

                    // The same setting as Options › Logs › Diagnostic logs (01 S55,
                    // kept here so the level can change while the log runs): what is
                    // written to the files.
                    RowLayout {
                        id: _levels
                        spacing: Style.dp(8)
                        Label {
                            text: "Diagnostic logs"
                            color: Style.fgSoft
                        }
                        OptionLogLevel {
                            // Wide enough for "Warning" on its button.
                            Layout.preferredWidth: Style.dp(400)
                            Layout.minimumWidth: Style.dp(400)
                        }
                    }

                    RowLayout {
                        id: _actions
                        Layout.fillWidth: true

                        Item { Layout.fillWidth: true }

                        DangerButton {
                            id: _clearDebug
                            actionId: "liveLog.debug.clearLog"
                            // A session: empty the view only, never a file.
                            text: _debug.session ? qsTr("Clear View") : qsTr("Clear Log")
                            // All logs: one file at a time is cleared, not all.
                            enabled: _debug.session || (_debug.exists && _debug.file !== "all")
                            onClicked: Commands.runOwn(_win._acts, "liveLog.debug.clearLog")
                        }
                        Button {
                            objectName: "liveLogLogFiles"
                            actionId: "liveLog.debug.logFiles"
                            text: qsTr("Log Files…")
                            onClicked: Commands.runOwn(_win._acts, "liveLog.debug.logFiles")
                        }
                        Button {
                            actionId: "liveLog.debug.copyShown"
                            text: qsTr("Copy Shown")
                            onClicked: Commands.runOwn(_win._acts, "liveLog.debug.copyShown")
                        }
                        Button {
                            actionId: "liveLog.debug.saveFeed"
                            visible: _debug.session
                            text: qsTr("Save Feed…")
                            onClicked: Commands.runOwn(_win._acts, "liveLog.debug.saveFeed")
                        }
                        // The same as Help → Save Diagnostics… (01 S132).
                        Button {
                            id: _saveDiagnostics
                            actionId: "liveLog.debug.saveDiagnostics"
                            text: qsTr("Save Diagnostics…")
                            onClicked: Commands.runOwn(_win._acts, "liveLog.debug.saveDiagnostics")
                        }
                    }
                }
            }

            // Input Monitor: each input the running profile handles, as it
            // happens, with the actions it ran.
            ColumnLayout {
                spacing: Style.dp(8)

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(8)

                    RedToggle {
                        actionId: "liveLog.monitor.monitor"
                        caption: "Monitor"
                        checked: _monitor.monitoring
                        tipOff: "Show each input the running profile handles, as it happens"
                        tipOn: "Stop the Input Monitor"
                        onToggled: Commands.runOwn(_win._acts, "liveLog.monitor.monitor", {checked: checked})
                    }

                    SearchBox {
                        id: _monitorFind
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(8)
                        Layout.alignment: Qt.AlignTop
                        tagWindow: "liveLog"
                        placeholder: "Find"
                        count: _monitor.shownCount
                        onQueryChanged: _monitor.find = query
                    }
                }

                Note {
                    visible: _monitor.monitoring && !_monitor.running
                    text: "No profile is running. Start the profile, then use your "
                        + "devices, and each input shows here with the actions it ran."
                }

                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        Layout.fillWidth: true
                        text: _monitor.monitoring
                            ? "Shows each input the running profile handles, as it happens"
                            : "Click Monitor to watch inputs and the actions they run."
                        color: _monitor.monitoring ? Style.dangerText : Style.fgMuted
                        elide: Text.ElideRight
                    }
                    Label {
                        color: Style.fgMuted
                        text: _monitor.shownCount === _monitor.totalCount
                            ? _monitor.totalCount + " entries"
                            : _monitor.shownCount + " of " + _monitor.totalCount + " entries"
                    }
                }

                LogView {
                    id: _monitorView
                    name: "Input Monitor"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    textFormat: TextEdit.RichText
                    source: () => _monitor.html
                }

                RowLayout {
                    Layout.fillWidth: true

                    CheckBox {
                        actionId: "liveLog.monitor.showUnbound"
                        text: "Inputs with no bindings"
                        checked: _monitor.showUnbound
                        onToggled: Commands.runOwn(_win._acts, "liveLog.monitor.showUnbound", {checked: checked})
                        ToolTip.visible: hovered
                        ToolTip.text: "Also show inputs that have no bindings (dimmed)"
                    }

                    Item { Layout.fillWidth: true }

                    Button {
                        actionId: "liveLog.monitor.clear"
                        text: qsTr("Clear")
                        onClicked: Commands.runOwn(_win._acts, "liveLog.monitor.clear")
                    }
                    Button {
                        actionId: "liveLog.monitor.copyShown"
                        text: qsTr("Copy Shown")
                        onClicked: Commands.runOwn(_win._acts, "liveLog.monitor.copyShown")
                    }
                }
            }

            // Trace: the selected controls, from the device to vJoy.
            LiveLogTrace {
                id: _traceTab
                view: _trace
                runAction: (id, args) => Commands.runOwn(_win._acts, id, args)
                saveList: (width, folded) => _debug.saveTraceList(width, folded)
                askClear: (title, text, doClear) => _win._askClear(title, text, doClear)
            }
        }
    }

    // Opens in the last folder a log was saved to (01 S143).
    FilePicker {
        id: _saveFeed
        kind: "log"
        mode: "save"
        title: "Save Feed"
        defaultSuffix: "txt"
        nameFilters: ["Text files (*.txt)"]
        onPicked: (selected) => _debug.saveTo(String(selected))
    }
}
