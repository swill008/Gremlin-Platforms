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
import "confirm.js" as Confirm
import "row_lookup.js" as RowLookup
import "window_actions.js" as WindowActions

// Plugins (15 S3-S5, S8, S11; drawings 1 and 2): every plugin found, its state, what it can do
// and which files it reads, and the buttons Settings, Enable / Disable, Open Plugins Folder and
// Remove (the same actions are in the right-click menu of a plugin, 15 G8). Its list is the PluginsModel (Gremlin.Backend) Main.qml makes and passes in as
// `plugins`; Main.qml also builds the Plugins menu from it. Opened by the command plugins.window.
ApplicationWindow {
    id: _win
    objectName: "pluginsWindow"
    font.pixelSize: Style.fontSize
    font.family: Style.uiFont

    // The PluginsModel, given by Main.qml (one model for the menu and this window).
    property var plugins: null

    // No width/height binding: ToolWindowMemory sets the size once when the window opens.
    minimumWidth: Style.fitWidth(Style.dp(760), Screen)
    minimumHeight: Style.fitHeight(Style.dp(460), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: "Plugins"

    ToolWindowMemory {
        host: _win
        name: "plugins"
        defaultWidth: Style.fitWidth(Style.dp(1280), Screen)
        // 1280 x 980: Elite's four sections (about 890 px of details, 60 of buttons) show without scrolling.
        defaultHeight: Style.fitHeight(Style.dp(980), Screen)
    }

    EscapeCloses { host: _win }

    // The plugin picked in the list, by id so a refresh keeps it.
    property string pickedId: ""
    // What the last Open, Enable or Remove said when it didn't work.
    property string problem: ""
    readonly property var picked: _list.currentItem ? _list.currentItem.info : null

    function _answer(raw) {
        // The model's {ok, text} answers; an empty or plain text answer is read as it is.
        var text = String(raw === undefined || raw === null ? "" : raw)
        if (!text.length)
            return { ok: true, text: "" }
        try {
            var r = JSON.parse(text)
            if (r && typeof r === "object" && !Array.isArray(r))
                return { ok: r.ok !== false, text: String(r.text || "") }
        } catch (e) {
        }
        return { ok: false, text: text }
    }

    function _tell(raw) {
        var r = _answer(raw)
        problem = r.ok ? "" : r.text
        return r.ok
    }

    function toneOf(state) {
        return state === "on" ? "ok"
            : state === "needsUpdate" ? "warn"
            : state === "failed" || state === "notAnswering" ? "danger" : "soft"
    }

    function stateText(state) {
        return state === "on" ? "On"
            : state === "needsUpdate" ? "Needs update"
            : state === "failed" ? "Failed"
            : state === "notAnswering" ? "Not answering" : "Off"
    }

    // A list given as text with one item a line, or as an array.
    function lines(text) {
        if (Array.isArray(text))
            return text.map(String).filter(l => l.length > 0)
        return String(text || "").split("\n").filter(l => l.length > 0)
    }

    // What the plugin says it can change ("It can change: ..."), one phrase a line.
    function changesText(writes) {
        return lines(writes).join(", ")
    }

    // The one list of what can be done with a plugin: the button bar and the right-click menu
    // both read it, so they cannot drift apart. `menuOnly` ones have no button.
    function _actions(info) {
        if (!info)
            return []
        var on = info.state === "on"
        // actionId: the declared action each button / menu row runs (13 S119).
        return [
            { id: "open", text: "Settings", kind: "main", enabled: on,
              actionId: "plugins.open", tip: "Turn the plugin on first." },
            { id: on ? "off" : "on", text: on ? "Disable" : "Enable", kind: "plain",
              enabled: info.state !== "needsUpdate",
              actionId: on ? "plugins.disable" : "plugins.enable",
              tip: "This plugin needs an update before it can be enabled." },
            { id: "folder", text: "Open Plugin's Folder", kind: "plain", enabled: true,
              actionId: "plugins.openFolder", menuOnly: true },
            { id: "remove", text: "Remove\u2026", kind: "danger", enabled: true,
              actionId: "plugins.remove" }
        ]
    }

    // The window's declared actions (13 S119, S124): a plugin is named by its shown name
    // (or its id), matched without case.
    property string _acts: ""
    onClosing: _acts = WindowActions.closeWindow(_acts)
    Component.onDestruction: _acts = WindowActions.closeWindow(_acts)
    function _infos() {
        var out = []
        for (var i = 0; i < _list.count; i++) {
            var item = _list.itemAtIndex(i)
            if (item)
                out.push(item.info)
        }
        return out
    }
    // The plugin a row argument names (the shared lookup, row_lookup.js); no row: the one
    // picked in the list. _byRow throws not_found, or bad_args when several are called that;
    // _ok, for `enabled`, is false for none, true for several (the run then refuses with
    // bad_args, which says why) and else what test(plugin) says (null: none is picked).
    function _byRow(row) {
        if (row === undefined || row === null || String(row) === "")
            return _win.picked
        return RowLookup.find(_infos(), row, p => p.pluginId, p => p.name)
    }
    function _ok(row, test) {
        if (row === undefined || row === null || String(row) === "")
            return !!test(_win.picked)
        return RowLookup.ask(_infos(), row, p => p.pluginId, p => p.name, test)
    }
    function _rowArg(required) {
        return { name: "row", type: "string", required: required,
                 about: "The plugin's id, or its shown name when only one is called that."
                     + (required ? "" : " Without it, the plugin picked in the list."),
                 choices: () => RowLookup.choices(_win._infos(), p => p.pluginId, p => p.name) }
    }
    function _declare() {
        var self = _win
        Commands.defineActions(_acts, [
            { id: "plugins.select", text: qsTr("Pick a plugin"), args: [self._rowArg(true)],
              run: (a) => {
                  var p = self._byRow(a.row)
                  for (var i = 0; p && i < _list.count; i++) {
                      var item = _list.itemAtIndex(i)
                      if (item && item.info.pluginId === p.pluginId) {
                          _list.currentIndex = i
                          break
                      }
                  }
              } },
            { id: "plugins.open", text: "Settings", args: [self._rowArg(false)],
              enabled: (a) => self._ok(a && a.row, p => !!p && p.state === "on"),
              reason: () => qsTr("Turn the plugin on first."),
              run: (a) => { self.openIt(self._byRow(a && a.row)) } },
            { id: "plugins.enable", text: "Enable", args: [self._rowArg(false)],
              enabled: (a) => self._ok(a && a.row, p => !!p && p.state !== "on" && p.state !== "needsUpdate"),
              reason: () => qsTr("This plugin is on already, or needs an update first."),
              run: (a) => { self.turnOn(self._byRow(a && a.row)) } },
            { id: "plugins.disable", text: "Disable", args: [self._rowArg(false)],
              enabled: (a) => self._ok(a && a.row, p => !!p && p.state === "on"),
              reason: () => qsTr("This plugin is not on."),
              run: (a) => { self.turnOff(self._byRow(a && a.row)) } },
            { id: "plugins.openFolder", text: "Open Plugin's Folder", args: [self._rowArg(false)],
              enabled: (a) => self._ok(a && a.row, p => !!p) && !!self.plugins,
              reason: () => qsTr("Pick a plugin first."),
              run: (a) => { var p = self._byRow(a && a.row); if (self.plugins && p) self.plugins.openFolder(p.pluginId) } },
            { id: "plugins.remove", text: "Remove\u2026", args: [self._rowArg(false)],
              destructive: true, undoable: true,
              enabled: (a) => self._ok(a && a.row, p => !!p) && !!self.plugins,
              reason: () => qsTr("Pick a plugin first."),
              run: (a) => { self.removeIt(self._byRow(a && a.row)) } },
            { id: "plugins.openPluginsFolder", text: "Open Plugins Folder",
              enabled: () => !!self.plugins,
              reason: () => qsTr("The plugin list is not loaded."),
              run: () => { self.plugins.openPluginsFolder() } }
        ])
    }

    // A button or menu row runs the declared action on that plugin (same code as action.run).
    // LibraryButtons item id -> declared action id (the shared bar reads this to set each
    // button's actionId).
    readonly property var _buttonActions: ({
        open: "plugins.open", on: "plugins.enable", off: "plugins.disable",
        folder: "plugins.openFolder", remove: "plugins.remove" })
    function _do(id, info) {
        if (_buttonActions[id] && info)
            Commands.runOwn(_acts, _buttonActions[id], {row: info.pluginId})
    }

    // The plugin the right-click menu was opened on.
    property var _menuInfo: null

    // Enable asks first (15 S5, drawing 2); Cancel has the focus.
    function turnOn(info) {
        if (!plugins || !info)
            return
        var q = {}
        try {
            q = JSON.parse(plugins.turnOnQuestion(info.pluginId))
        } catch (e) {
            q = { name: info.name, maker: info.maker, version: info.version, dllPath: info.dllFile }
        }
        var changes = changesText(q.writes !== undefined ? q.writes : info.writes)
        Confirm.ask(_win, {
            title: "Enable \u201C" + q.name + "\u201D?",
            text: "A plugin is a program. It can do anything on this PC that you can, such as "
                + "read and change your files. Enable it only if you trust where it came from."
                + (changes.length > 0 ? "\n\nIt can change: " + changes : "")
                + "\n\nMade by: " + q.maker + "\nVersion: " + q.version + "\nFile: " + q.dllPath,
            note: "If this file changes later, the program asks again.",
            action: "Enable",
            cancelText: "Cancel",
            onAccept: function() { _win._tell(_win.plugins.turnOn(info.pluginId)) }
        })
    }

    function turnOff(info) {
        if (!plugins || !info)
            return
        plugins.turnOff(info.pluginId)
        problem = ""
    }

    function openIt(info) {
        if (!info)
            return
        // The same command the Plugins menu runs, so there is one way in.
        if (!Commands.trigger("plugin.open." + info.pluginId))
            problem = "This plugin has no window to open yet. Enable it first."
        else
            problem = ""
    }

    function removeIt(info) {
        if (!plugins || !info)
            return
        Confirm.ask(_win, {
            title: "Remove \u201C" + info.name + "\u201D?",
            text: "The plugin's folder moves to the Recycle Bin:\n" + info.folder,
            note: "You can restore it from the Recycle Bin.",
            action: "Remove",
            onAccept: function() { _win._tell(_win.plugins.remove(info.pluginId)) }
        })
    }

    function _restorePick() {
        for (var i = 0; i < _list.count; i++) {
            var item = _list.itemAtIndex(i)
            if (item && item.info.pluginId === pickedId) {
                _list.currentIndex = i
                return
            }
        }
    }

    Connections {
        target: _win.plugins
        function onChanged() { _restore.restart() }
    }
    Timer {
        id: _restore
        interval: 0
        onTriggered: _win._restorePick()
    }

    Component.onCompleted: {
        _acts = Commands.openWindow(_win, "plugins")
        _declare()
        if (plugins) plugins.refresh()
    }

    ContextMenu {
        id: _menu
        objectName: "pluginMenu"
        build: function() {
            var i = _win._menuInfo
            if (!i)
                return MenuModel.menu("plugin", "", [])
            return MenuModel.menu("plugin", i.name, _win._actions(i).map(a =>
                MenuModel.action(a.text, function() { _win._do(a.id, i) }, a.enabled,
                    { shownOff: true, danger: a.kind === "danger",
                      tip: a.enabled ? "" : (a.tip || ""),
                      actionId: a.actionId || _win._buttonActions[a.id] || "" })))
        }
    }

    // One box with the text wrapped inside it (15 G2). Only this window uses it; the Library's
    // LibraryCard, with a bordered row a line, is left as it is.
    component TextCard: Rectangle {
        property alias text: _cardText.text
        implicitHeight: _cardText.implicitHeight + Style.dp(20)
        color: Style.bgCard
        border.color: Style.line
        radius: Style.dp(3)
        Label {
            id: _cardText
            anchors.fill: parent
            anchors.margins: Style.dp(10)
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: Style.fg
        }
    }

    // The same box with one bullet point a line (gripe list 2 item 3): a wrapped line hangs
    // under its text. `text` is the lines joined, so a reader of the box sees what it shows.
    component BulletCard: Rectangle {
        id: _bc
        property var lines: []
        readonly property string text: lines.join("\n")
        implicitHeight: _bullets.implicitHeight + Style.dp(20)
        color: Style.bgCard
        border.color: Style.line
        radius: Style.dp(3)
        ColumnLayout {
            id: _bullets
            anchors.fill: parent
            anchors.margins: Style.dp(10)
            spacing: Style.dp(3)
            Repeater {
                model: _bc.lines
                delegate: RowLayout {
                    required property string modelData
                    Layout.fillWidth: true
                    spacing: Style.dp(8)
                    Label {
                        Layout.alignment: Qt.AlignTop
                        text: "\u2022"
                        color: Style.fgMuted
                    }
                    Label {
                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: Style.fg
                    }
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // A plugin that was running when the program stopped is off again (CONTRACT section 5).
        LibraryWarnings {
            objectName: "pluginsNotice"
            Layout.fillWidth: true
            Layout.margins: Style.dp(12)
            Layout.bottomMargin: 0
            title: "A plugin was disabled"
            lines: _win.plugins && _win.plugins.notice ? [_win.plugins.notice] : []
        }

        SplitView {
            id: _split
            objectName: "pluginsSplit"
            Layout.fillWidth: true
            Layout.fillHeight: true
            orientation: Qt.Horizontal

            // | The list of plugins
            Pane {
                SplitView.preferredWidth: Math.round(_split.width * 0.28)
                SplitView.minimumWidth: Math.min(Style.dp(240), _split.width * 0.4)
                padding: Style.dp(12)
                background: Rectangle { color: Style.bgPage }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: Style.dp(12)

                    SectionHeading {
                        Layout.fillWidth: true
                        text: "Plugins"
                        help: "A plugin adds commands for a game or a program. Pick one to see what it can do, then enable it."
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        color: Style.bgCard
                        border.color: Style.line
                        radius: Style.dp(3)

                        ListView {
                            id: _list
                            objectName: "pluginsList"
                            anchors.fill: parent
                            anchors.margins: 1
                            clip: true
                            model: _win.plugins
                            boundsBehavior: Flickable.StopAtBounds
                            keyNavigationEnabled: true
                            activeFocusOnTab: true
                            ScrollBar.vertical: ScrollBar {}
                            onCurrentIndexChanged: {
                                if (currentItem)
                                    _win.pickedId = currentItem.info.pluginId
                            }

                            delegate: Rectangle {
                                id: _row
                                objectName: "pluginRow_" + model.pluginId
                                required property int index
                                // The model's roles (PluginsModel): `state` and `name` can't be
                                // declared here, so they are read from `model`.
                                required property var model
                                readonly property var info: ({
                                    pluginId: model.pluginId, name: model.name,
                                    version: model.version, maker: model.maker,
                                    description: model.description, can: model.can,
                                    reads: model.reads, writes: model.writes || "",
                                    folder: model.folder,
                                    dllFile: model.dllFile, sha256: model.sha256,
                                    shipped: model.shipped, state: model.state, note: model.note
                                })
                                readonly property bool current: ListView.isCurrentItem

                                width: ListView.view ? ListView.view.width : 0
                                height: Math.max(Style.dp(52), _rowText.implicitHeight + Style.dp(16))
                                color: current ? Style.bgSelected : _hover.hovered ? Style.bgHover : "transparent"

                                Rectangle {
                                    width: Style.dp(3)
                                    height: parent.height
                                    color: Style.accent
                                    visible: _row.current
                                }
                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: 1
                                    color: Style.line
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: Style.dp(12)
                                    anchors.rightMargin: Style.dp(10)
                                    spacing: Style.dp(8)

                                    ColumnLayout {
                                        id: _rowText
                                        Layout.fillWidth: true
                                        spacing: 0
                                        Label {
                                            Layout.fillWidth: true
                                            text: _row.info.name
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            maximumLineCount: 2
                                            font.bold: true
                                            color: Style.fgStrong
                                        }
                                        Label {
                                            Layout.fillWidth: true
                                            text: _row.info.version + " \u00B7 " + _row.info.maker
                                            textFormat: Text.PlainText
                                            elide: Text.ElideRight
                                            font.pixelSize: Style.dp(12)
                                            color: Style.fgMuted
                                        }
                                    }
                                    StatePill {
                                        objectName: "pluginState_" + _row.info.pluginId
                                        text: _win.stateText(_row.info.state)
                                        tone: _win.toneOf(_row.info.state)
                                    }
                                }

                                HoverHandler { id: _hover }
                                TapHandler {
                                    property string actionId: "plugins.select"
                                    onTapped: {
                                        Commands.runOwn(_win._acts, "plugins.select", {row: _row.info.pluginId})
                                        _list.forceActiveFocus()
                                    }
                                }
                                // A right click picks the row first, then opens its menu.
                                TapHandler {
                                    // Opens the row's menu: no action of its own, its rows are the actions.
                                    property string noAction: "Opens the plugin's menu, whose rows are the declared actions."
                                    acceptedButtons: Qt.RightButton
                                    onTapped: (point) => {
                                        _list.currentIndex = _row.index
                                        _list.forceActiveFocus()
                                        _win._menuInfo = _row.info
                                        _menu.openAt(_row, point.position.x, point.position.y)
                                    }
                                }
                            }
                        }

                        EmptyState {
                            anchors.fill: parent
                            visible: _list.count === 0
                            text: "No plugins found. Put a plugin's folder in the plugins folder."
                            actionText: "Open Plugins Folder"
                            actionId: "plugins.openPluginsFolder"
                            onAction: Commands.runOwn(_win._acts, "plugins.openPluginsFolder")
                        }
                    }

                    Button {
                        objectName: "pluginsOpenFolder"
                        actionId: "plugins.openPluginsFolder"
                        text: "Open Plugins Folder"
                        enabled: !!_win.plugins
                        onClicked: Commands.runOwn(_win._acts, "plugins.openPluginsFolder")
                    }
                }
            }

            // | The picked plugin
            Pane {
                SplitView.fillWidth: true
                SplitView.minimumWidth: Math.min(Style.dp(380), _split.width * 0.55)
                padding: 0
                background: Rectangle { color: Style.background }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 0

                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                    ScrollView {
                        id: _scroll
                        anchors.fill: parent
                        contentWidth: availableWidth
                        clip: true

                        ColumnLayout {
                            id: _details
                            objectName: "pluginDetails"
                            width: _scroll.availableWidth
                            spacing: Style.dp(12)
                            visible: !!_win.picked

                            // The title line: name, version, maker, state.
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.margins: Style.dp(16)
                                Layout.bottomMargin: 0
                                spacing: Style.dp(4)

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: Style.dp(10)
                                    Label {
                                        objectName: "pluginName"
                                        Layout.fillWidth: true
                                        text: _win.picked ? _win.picked.name : ""
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        font.pixelSize: Style.dp(18)
                                        font.bold: true
                                        color: Style.fgStrong
                                    }
                                    StatePill {
                                        text: _win.picked ? _win.stateText(_win.picked.state) : ""
                                        tone: _win.picked ? _win.toneOf(_win.picked.state) : "soft"
                                    }
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: _win.picked ? "Version " + _win.picked.version
                                        + " \u00B7 Made by " + _win.picked.maker : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.pixelSize: Style.dp(12)
                                    color: Style.fgMuted
                                }
                                Label {
                                    Layout.fillWidth: true
                                    Layout.topMargin: Style.dp(6)
                                    visible: text.length > 0
                                    text: _win.picked ? _win.picked.description : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: Style.fg
                                }
                            }

                            // Why it isn't working, when it isn't.
                            LibraryWarnings {
                                objectName: "pluginStateNote"
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(16)
                                Layout.rightMargin: Style.dp(16)
                                title: _win.picked ? _win.stateText(_win.picked.state) : ""
                                lines: _win.picked && _win.picked.state !== "on"
                                    && _win.picked.state !== "off" && _win.picked.note.length > 0
                                    ? [_win.picked.note] : []
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(16)
                                Layout.rightMargin: Style.dp(16)
                                spacing: Style.dp(8)
                                SectionHeading {
                                    Layout.fillWidth: true
                                    text: "What it can do"
                                    help: "What the plugin says it can do. A plugin is a program, so enable it only if you trust it."
                                }
                                BulletCard {
                                    objectName: "pluginCan"
                                    Layout.fillWidth: true
                                    lines: _win.picked ? _win.lines(_win.picked.can) : []
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(16)
                                Layout.rightMargin: Style.dp(16)
                                spacing: Style.dp(8)
                                SectionHeading {
                                    Layout.fillWidth: true
                                    text: "Files it reads"
                                    help: "The files and folders the plugin looks at. It says so itself, so check the list yourself if you aren't sure."
                                }
                                BulletCard {
                                    objectName: "pluginReads"
                                    Layout.fillWidth: true
                                    lines: _win.picked ? _win.lines(_win.picked.reads) : []
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(16)
                                Layout.rightMargin: Style.dp(16)
                                spacing: Style.dp(8)
                                visible: !!_win.picked && _win.lines(_win.picked.writes).length > 0
                                SectionHeading {
                                    Layout.fillWidth: true
                                    text: "It can change"
                                    help: "The files and folders the plugin may write to. It says so itself, and it writes only when you ask it to."
                                }
                                BulletCard {
                                    objectName: "pluginWrites"
                                    Layout.fillWidth: true
                                    lines: _win.picked ? _win.lines(_win.picked.writes) : []
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(16)
                                Layout.rightMargin: Style.dp(16)
                                Layout.bottomMargin: Style.dp(16)
                                spacing: Style.dp(8)
                                SectionHeading {
                                    Layout.fillWidth: true
                                    text: "Where it is"
                                    help: "The plugin's folder. Remove moves this whole folder to the Recycle Bin."
                                }
                                TextCard {
                                    objectName: "pluginWhere"
                                    Layout.fillWidth: true
                                    text: _win.picked
                                        ? _win.picked.folder
                                            + " \u00B7 " + String(_win.picked.dllFile).split(/[\\/]/).pop()
                                            + (_win.picked.shipped ? " \u00B7 Comes with the program" : "")
                                        : ""
                                }
                            }
                        }

                    }

                    EmptyState {
                        anchors.fill: parent
                        visible: !_win.picked
                        text: "Pick a plugin to see what it can do."
                    }
                    }

                    // What the last Open, Enable or Remove said when it didn't work (15 S8: a
                    // plugin's window that fails to load names its file and line here).
                    LibraryWarnings {
                        objectName: "pluginProblem"
                        Layout.fillWidth: true
                        Layout.margins: Style.dp(12)
                        Layout.bottomMargin: 0
                        title: "That didn't work"
                        lines: _win.problem.length > 0 ? [_win.problem] : []
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 1
                        color: Style.line
                    }
                    LibraryButtons {
                        objectName: "pluginButtons"
                        Layout.fillWidth: true
                        Layout.margins: Style.dp(10)
                        visible: !!_win.picked
                        items: _win._actions(_win.picked).filter(a => !a.menuOnly)
                        onChosen: (id) => _win._do(id, _win.picked)
                    }
                }
            }
        }
    }
}
