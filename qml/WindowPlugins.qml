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

// Plugins (15 S3-S5, S8, S11; drawings 1 and 2): every plugin found, its state, what it can do
// and which files it reads, and the buttons Open, Turn On / Turn Off, Open Plugins Folder and
// Remove. Its list is the PluginsModel (Gremlin.Backend) Main.qml makes and passes in as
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
        defaultWidth: Style.fitWidth(Style.dp(980), Screen)
        defaultHeight: Style.fitHeight(Style.dp(620), Screen)
    }

    EscapeCloses { host: _win }

    // The plugin picked in the list, by id so a refresh keeps it.
    property string pickedId: ""
    // What the last Open, Turn On or Remove said when it didn't work.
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

    function lines(text) {
        return String(text || "").split("\n").filter(l => l.length > 0)
    }

    // Turn On asks first (15 S5, drawing 2); Cancel has the focus.
    function turnOn(info) {
        if (!plugins || !info)
            return
        var q = {}
        try {
            q = JSON.parse(plugins.turnOnQuestion(info.pluginId))
        } catch (e) {
            q = { name: info.name, maker: info.maker, version: info.version, dllPath: info.dllFile }
        }
        Confirm.ask(_win, {
            title: "Turn on \u201C" + q.name + "\u201D?",
            text: "A plugin is a program. It can do anything on this PC that you can, such as "
                + "read and change your files. Turn it on only if you trust where it came from."
                + "\n\nMade by: " + q.maker + "\nVersion: " + q.version + "\nFile: " + q.dllPath,
            note: "If this file changes later, the program asks again.",
            action: "Turn on",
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
            problem = "This plugin has no window to open yet. Turn it on first."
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

    Component.onCompleted: if (plugins) plugins.refresh()

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // A plugin that was running when the program stopped is off again (CONTRACT section 5).
        LibraryWarnings {
            objectName: "pluginsNotice"
            Layout.fillWidth: true
            Layout.margins: Style.dp(12)
            Layout.bottomMargin: 0
            title: "A plugin was turned off"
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
                SplitView.preferredWidth: Math.round(_split.width * 0.42)
                SplitView.minimumWidth: Math.min(Style.dp(280), _split.width * 0.4)
                padding: Style.dp(12)
                background: Rectangle { color: Style.bgPage }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: Style.dp(12)

                    SectionHeading {
                        Layout.fillWidth: true
                        text: "Plugins"
                        help: "A plugin adds commands for a game or a program. Pick one to see what it can do, then turn it on."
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
                                    reads: model.reads, folder: model.folder,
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
                                            elide: Text.ElideRight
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
                                    onTapped: {
                                        _list.currentIndex = _row.index
                                        _list.forceActiveFocus()
                                    }
                                }
                            }
                        }

                        EmptyState {
                            anchors.fill: parent
                            visible: _list.count === 0
                            text: "No plugins found. Put a plugin's folder in the plugins folder."
                            actionText: "Open Plugins Folder"
                            onAction: if (_win.plugins) _win.plugins.openPluginsFolder()
                        }
                    }

                    Button {
                        objectName: "pluginsOpenFolder"
                        text: "Open Plugins Folder"
                        enabled: !!_win.plugins
                        onClicked: _win.plugins.openPluginsFolder()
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
                            spacing: Style.dp(18)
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
                                    help: "What the plugin says it can do. A plugin is a program, so turn it on only if you trust it."
                                }
                                LibraryCard {
                                    objectName: "pluginCan"
                                    Layout.fillWidth: true
                                    rows: _win.picked ? _win.lines(_win.picked.can).map(l => ({ text: l })) : []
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
                                LibraryCard {
                                    objectName: "pluginReads"
                                    Layout.fillWidth: true
                                    rows: _win.picked ? _win.lines(_win.picked.reads).map(l => ({ text: l })) : []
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
                                LibraryCard {
                                    objectName: "pluginWhere"
                                    Layout.fillWidth: true
                                    rows: _win.picked ? [
                                        { text: _win.picked.folder, detail: _win.picked.shipped
                                            ? "Comes with the program" : "" },
                                        { text: _win.picked.dllFile }
                                    ] : []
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

                    // What the last Open, Turn On or Remove said when it didn't work (15 S8: a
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
                        items: !_win.picked ? [] : [
                            { id: "open", text: "Open", kind: "main",
                              enabled: _win.picked.state === "on",
                              tip: "Turn the plugin on first." },
                            { id: _win.picked.state === "on" ? "off" : "on",
                              text: _win.picked.state === "on" ? "Turn Off" : "Turn On",
                              kind: "plain",
                              enabled: _win.picked.state !== "needsUpdate",
                              tip: "This plugin needs an update before it can be turned on." },
                            { id: "remove", text: "Remove\u2026", kind: "danger" }
                        ]
                        onChosen: (id) => {
                            if (id === "open") _win.openIt(_win.picked)
                            else if (id === "on") _win.turnOn(_win.picked)
                            else if (id === "off") _win.turnOff(_win.picked)
                            else if (id === "remove") _win.removeIt(_win.picked)
                        }
                    }
                }
            }
        }
    }
}
