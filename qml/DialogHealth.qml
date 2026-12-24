// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI
import "confirm.js" as Confirm
import "helpers.js" as Helpers
import "row_lookup.js" as RowLookup
import "search"
import "search/search_text.js" as SearchText
import "window_actions.js" as WindowActions

// Health (01 S197, D-01-HEALTH): Search's layout for the bindings with a
// problem. Left: Look in and the checks with counts; middle: the
// lines grouped profile › device with the ⚠ and the "Not plugged in" chip
// (SearchResultRow with showStatus); right: Why, the reason and what can
// be done. The Rust HealthModel (ui health_model.rs) holds the lines;
// core health.rs is the only owner of the findings. Right-click: Open,
// Change target…, Remove binding…, Copy as text; Ctrl/Shift+click pick
// several; Ctrl+Z takes the last change back until the profile is saved or
// closed. Opened by the command tools.health (toolbar Health button, menus).
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _root

    ToolWindowMemory {
        host: _root
        name: "health"
        defaultWidth: Style.fitWidth(Style.dp(1100), Screen)
        defaultHeight: Style.fitHeight(Style.dp(640), Screen)
    }

    property bool leaveTextOnEscape: false

    // The narrowest window where a line with the ⚠ and both chips still has
    // an action box of dp(120) (01 S197; user 2026-11-23: both chips).
    // Panels: margins 10+10, sidebar 220, Why 300, spacing 6+6, list border
    // 1+1 = 554. A line: Input 120 + 8, Mode 70 + 8, ⚠ 14 + 4, box 120 + 4,
    // 8, "Used twice" 73 + 8, "Not plugged in" 99, right margin 8 = 544.
    // 554 + 544 = 1098, +2 for text rounding at other scales.
    // A screen narrower than that caps it (Style.fitWidth).
    readonly property real lineRoomWidth: Style.dp(1100)
    minimumWidth: Style.fitWidth(lineRoomWidth, Screen)
    minimumHeight: Style.fitHeight(Style.dp(420), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: "Health"

    readonly property HealthModel health: _model
    // The last clicked line (the Why panel's), -1: none.
    property int current: -1
    property int whyRevision: 0

    // The Rust HealthModel (Gremlin.Backend); it lives as long as this window.
    readonly property HealthModel _model: HealthModel {}
    Connections {
        target: _root._model
        function onModelReset() { _root.current = -1; _root.whyRevision++ }
        function onEditRefused(title, why) { _root.tell(title, why) }
    }

    onClosing: { _model.close(); _actions = WindowActions.closeWindow(_actions) }
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)

    // The window's declared actions (13 S119, S124). A line is named by its input's shown
    // name (or its custom name), matched without case; without `row`, the line picked now.
    property string _actions: ""
    function _lineNames(i) {
        var r = _model.get(i) || {}
        return [String(r.inputLabel || ""), String(r.customName || ""),
                r.rowKind !== undefined && r.rowKind !== "result" ? String(r.title || "") : ""]
            .filter(n => n.length > 0)
    }
    // Each line's own key (row_lookup.js lineKeys: a heading's, or a line's binding; the
    // groupKey alone is shared by every line under one device heading).
    function _lineKeys() {
        var rows = []
        for (var i = 0; i < _list.count; i++)
            rows.push(_model.get(i) || {})
        return RowLookup.lineKeys(rows)
    }
    function _lineKey(i) {
        return _lineKeys()[i] || ""
    }
    // The line a row argument names (the shared lookup, row_lookup.js: throws
    // not_found, or bad_args when several lines are called that); no row: the line picked now.
    function _lineFor(row) {
        if (row === undefined || row === null || String(row) === "")
            return current
        var keys = _lineKeys()
        return RowLookup.find(RowLookup.indices(_list.count), row, i => keys[i], _lineNames)
    }
    // Whether the row argument names a line; for `enabled` (several lines: yes, the run says which).
    function _lineKnown(row) {
        if (row === undefined || row === null || String(row) === "")
            return current >= 0
        var keys = _lineKeys()
        return RowLookup.ask(RowLookup.indices(_list.count), row, i => keys[i], _lineNames)
    }
    function _rowArg(required) {
        return { name: "row", type: "string", required: required,
                 about: "The line's or heading's key, or its shown input name or title when only one is called that."
                     + (required ? "" : " Without it, the line picked now."),
                 choices: () => {
                     var keys = _lineKeys()
                     return RowLookup.choices(RowLookup.indices(_list.count), i => keys[i], _lineNames)
                 } }
    }
    function _declare() {
        var self = _root
        Commands.defineActions(_actions, [
            { id: "health.lookIn", text: qsTr("Look in"),
              args: [ { name: "value", type: "choice", required: true,
                        about: "Where to look.",
                        choices: () => (self._model.scopes || []).map(s => s.name) } ],
              run: (a) => { self._model.lookIn = String(a.value) } },
            { id: "health.check", text: qsTr("Checks"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The check's key or shown name.",
                        choices: () => (self._model.checks || []).map(c => c.label) },
                      { name: "checked", type: "bool", required: true,
                        about: "True to show the lines this check finds." } ],
              run: (a) => {
                  var c = RowLookup.find(self._model.checks || [], a.row, c => c.name, c => c.label)
                  self._model.setCheck(c.name, a.checked)
              } },
            { id: "health.select", text: qsTr("Pick a line"), args: [_rowArg(true)],
              enabled: (a) => self._lineKnown(a && a.row),
              reason: () => qsTr("No such line in the list."),
              run: (a) => { self.pick(self._lineFor(a.row), 0) } },
            { id: "health.open", text: "Open", args: [_rowArg(false)],
              enabled: (a) => a && a.row ? self._lineKnown(a.row) : self._model.selectedCount === 1,
              reason: () => qsTr("Pick one line first."),
              run: (a) => {
                  if (a && a.row) self.pick(self._lineFor(a.row), 0)
                  self.open(self.current)
              } },
            { id: "health.changeTarget", text: "Change target\u2026", args: [_rowArg(false)],
              enabled: () => !!_rowMenu.fixes.changeTarget && !self._isLoopLine(self.current),
              reason: () => qsTr("This line has no target to change."),
              run: (a) => {
                  if (a && a.row) self.pick(self._lineFor(a.row), 0)
                  _rowMenu.fixes = self._model.fixes()
                  self.askChangeTarget()
              } },
            { id: "health.removeBinding", text: "Remove binding\u2026", args: [_rowArg(false)],
              destructive: true, undoable: true,
              enabled: () => !!_rowMenu.fixes.remove,
              reason: () => qsTr("This line has no binding to remove."),
              run: (a) => {
                  if (a && a.row) self.pick(self._lineFor(a.row), 0)
                  _rowMenu.fixes = self._model.fixes()
                  self.askRemove()
              } },
            { id: "health.copyText", text: "Copy as text", run: () => { self._model.copyText() } },
            { id: "health.undo", text: "Undo", shortcut: "Ctrl+Z",
              enabled: () => !!self._model.canUndo,
              reason: () => qsTr("There is nothing to undo."),
              run: () => { self.undo() } },
            { id: "health.fold.toggle", text: qsTr("Fold or unfold a heading"), args: [_rowArg(true)],
              run: (a) => {
                  self._model.toggleFold(self._lineFor(a.row))
              } },
            { id: "health.link", text: "Link\u2026",
              args: [ _rowArg(false),
                      { name: "path", type: "string", required: false,
                        about: "The file the line points at, where the file chooser opens." } ],
              enabled: () => self.current >= 0,
              reason: () => qsTr("Pick a line first."),
              run: (a) => {
                  if (a && a.row) self.pick(self._lineFor(a.row), 0)
                  self.startLink(String(a && a.path ? a.path : ""))
              } },
            { id: "health.fix.follow", text: qsTr("Follow a fix link"),
              args: [ { name: "link", type: "string", required: true,
                        about: "The command id the link opens." } ],
              run: (a) => { self.follow(String(a.link)) } },
            { id: "health.plugins.dismiss", text: qsTr("Dismiss"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The notice's id.",
                        choices: () => self.pluginNotices.map(n => String(n.id)) } ],
              run: (a) => { self._pluginsModel.dismissNotice(a.row) } },
            { id: "message.ok", text: "OK",
              enabled: () => _message.visible,
              reason: () => qsTr("No message is open."),
              run: () => { _message.close() } },
            { id: "health.target.change", text: "Change",
              enabled: () => _targetBox.visible && _targetBox.vjoyId > 0,
              reason: () => qsTr("Open Change target first, and pick a target."),
              run: () => {
                  self._model.changeTarget(_targetBox.vjoyId, _targetBox.inputType,
                                           _targetBox.inputId)
                  _targetBox.close()
              } },
            { id: "health.target.cancel", text: "Cancel",
              enabled: () => _targetBox.visible,
              reason: () => qsTr("Change target is not open."),
              run: () => { _targetBox.close() } }
        ])
    }

    // The plugins' notices (Plugins part): the same list the main window's footer shows.
    readonly property PluginsModel _pluginsModel: PluginsModel {
        onNoticesChanged: _root.readNotices()
    }
    property var pluginNotices: []
    function readNotices() {
        var list = []
        try {
            list = JSON.parse(_pluginsModel.noticesJson)
        } catch (e) {
            list = []
        }
        pluginNotices = list
    }
    Component.onCompleted: {
        readNotices()
        _actions = Commands.openWindow(_root, "health")
        _declare()
    }

    function itemOf(index) {
        if (index < 0 || index >= _list.count)
            return null
        return _list.itemAtIndex(index)
    }

    // A click on a line: Ctrl adds or takes away, Shift picks a span.
    function pick(index, modifiers) {
        var mods = modifiers || 0
        _model.select(index, !!(mods & Qt.ControlModifier), !!(mods & Qt.ShiftModifier))
        current = index
        whyRevision++
    }

    // A line's fields, for Main.goToSearchRow (SearchRow names).
    function rowOf(index) {
        var roles = _model.get(index) || {}
        if (roles.rowKind !== "result")
            return null
        var row = { row: index }
        for (var name in roles)
            row[SearchText.snake(name)] = roles[name]
        return row
    }

    // A "Loop without a Wait box" line (01 S269): its check is the line's own.
    function _isLoopLine(index) {
        var roles = _model.get(index) || {}
        var checks = roles.checks || []
        for (var i = 0; i < checks.length; i++) {
            if (String(checks[i]) === "loop")
                return true
        }
        return false
    }

    // The control as the pages write it, "<input type name> <input id>" ("button 5"): the row's
    // input type is the type's number (core's InputType order, from 1), and a key's id comes as
    // [scan code, extended] where the file holds scan code + 256 when extended.
    readonly property var _typeNames: [ "", "key", "axis", "button", "hat", "mouse",
                                        "virtual-button", "invalid" ]
    function _controlText(inputType, inputId) {
        var name = _typeNames[Number(inputType)] || ""
        var id = inputId
        if (Array.isArray(id))
            id = Number(id[0]) + (id[1] ? 256 : 0)
        return name + " " + String(id)
    }

    function open(index) {
        var row = rowOf(index)
        var main = Helpers.mainWindow()
        if (!row || !main)
            return
        // Open on a loop line shows the loop in the Binding Flow Editor at that control
        // (01 S272; 16 S148); every other line opens its binding page.
        if (_isLoopLine(index)) {
            main.openBindingFlowEditor(String(row.device_guid || ""),
                                       _controlText(row.input_type, row.input_id),
                                       String(row.mode || ""))
            return
        }
        var why = String(_model.openMessage(index) || "")
        if (why.length) {
            tell("", why)
            return
        }
        main.goToSearchRow(row)
    }

    function tell(title, text) {
        _message.title = String(title || "")
        _message.text = String(text || "")
        _message.open()
    }

    function askRemove() {
        var question = String(_model.removeQuestion() || "")
        if (!question.length)
            return null
        return Confirm.ask(_root, {
            title: question,
            note: "Undo (Ctrl+Z) in this window puts it back until the profile is saved or closed.",
            action: "Remove",
            onAccept: function() { _model.removeSelected() }
        })
    }

    function askChangeTarget() {
        var start = _model.changeTargetStart() || {}
        if (start.vjoyId === undefined)
            return
        _targetBox.start = start
        _targetBox.open()
    }

    // Link… (01 S208, 05 S184): the file chooser opens where the file would be on this PC; the
    // picked file is written into the line's action in the open profile (Undo takes it back).
    function startLink(path) {
        var roles = _model.get(current) || {}
        var profile = roles.actionTag === "load-profile"
        _linkPick.kind = profile ? "profile" : "other"
        _linkPick.title = profile ? "Link a Profile" : "Link a Program"
        _linkPick.nameFilters = profile ? ["Profiles (*.xml)"]
                                        : ["Programs (*.exe *.bat *.cmd)", "All files (*)"]
        _linkPick.startIn = _linkPick._memory.linkFolder(path)
        _linkPick.open()
    }

    FilePicker {
        id: _linkPick
        objectName: "healthLinkPicker"
        mode: "open"
        onPicked: (selected) => _model.linkFile(_root.current, _linkPick.localPath(selected))
    }

    function undo() {
        return _model.undo()
    }

    // A link in the fix text: the command that opens that place.
    function follow(link) {
        if (!Commands.trigger(String(link)))
            console.warn("Health: no command " + link)
    }

    function escapePressed() {
        if (_rowMenu.visible) { _rowMenu.close(); return }
        if (_targetBox.visible) { _targetBox.close(); return }
        if (_message.visible) { _message.close(); return }
        _root.close()
    }

    Shortcut {
        sequences: [StandardKey.Cancel]
        onActivated: _root.escapePressed()
    }
    Shortcut {
        sequences: [StandardKey.Undo]
        enabled: !!_model.canUndo
        onActivated: _root.undo()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(6)

        Label {
            objectName: "healthStatus"
            text: String(_model.statusText || "")
            color: Style.fgMuted
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Style.dp(6)

            // Look in and the checks.
            Rectangle {
                objectName: "healthSidebar"
                Layout.fillHeight: true
                Layout.preferredWidth: Style.dp(220)
                color: Style.bgWell
                border.color: Style.line

                component Heading: Label {
                    color: Style.fgMuted
                    font.bold: true
                    font.pixelSize: Style.menuTextPx
                    topPadding: Style.dp(10)
                    bottomPadding: Style.dp(2)
                }

                ScrollView {
                    anchors.fill: parent
                    anchors.margins: Style.dp(8)
                    contentWidth: availableWidth
                    clip: true

                    ColumnLayout {
                        width: parent.width
                        spacing: Style.dp(2)

                        Heading { text: "Look in"; topPadding: 0 }
                        Repeater {
                            model: _model.scopes
                            delegate: RadioButton {
                                required property var modelData
                                objectName: "healthLookIn:" + modelData.name
                                actionId: "health.lookIn"
                                Layout.fillWidth: true
                                focusPolicy: Qt.NoFocus
                                text: modelData.label
                                checked: _model.lookIn === modelData.name
                                onClicked: {
                                    Commands.runOwn(_root._actions, "health.lookIn", {value: modelData.name})
                                    checked = Qt.binding(() => _model.lookIn === modelData.name)
                                }
                            }
                        }

                        Heading { text: "Checks" }
                        Repeater {
                            model: _model.checks
                            delegate: CheckBox {
                                required property var modelData
                                objectName: "healthCheck:" + modelData.name
                                actionId: "health.check"
                                Layout.fillWidth: true
                                focusPolicy: Qt.NoFocus
                                checked: !!modelData.on
                                text: modelData.label + " (" + modelData.count + ")"
                                contentItem: Label {
                                    leftPadding: parent.indicator.width + parent.spacing
                                    text: parent.text
                                    wrapMode: Text.Wrap
                                    color: Style.fg
                                    verticalAlignment: Text.AlignVCenter
                                }
                                onToggled: Commands.runOwn(_root._actions, "health.check", {row: modelData.name, checked: checked})
                            }
                        }
                    }
                }
            }

            // The lines with a problem.
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: Style.bgWell
                border.color: Style.line

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Style.dp(1)
                    spacing: 0

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: _headings.implicitHeight + Style.dp(6)
                        color: Style.bgRaised
                        visible: _list.count > 0

                        RowLayout {
                            id: _headings
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: Style.dp(38)
                            anchors.rightMargin: Style.dp(8)
                            spacing: Style.dp(8)
                            Label {
                                objectName: "healthHead:input"
                                Layout.preferredWidth: _list.inputWidth - Style.dp(38)
                                Layout.minimumWidth: _list.inputWidth - Style.dp(38)
                                text: "Input"; color: Style.fgStrong; font.bold: true
                            }
                            Label {
                                objectName: "healthHead:mode"
                                Layout.preferredWidth: _list.modeWidth
                                Layout.minimumWidth: _list.modeWidth
                                text: "Mode"; color: Style.fgStrong; font.bold: true
                            }
                            Label {
                                objectName: "healthHead:action"
                                Layout.fillWidth: true
                                text: "Action"; color: Style.fgStrong; font.bold: true
                            }
                        }
                    }

                    JGListView {
                        id: _list
                        objectName: "healthResults"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        model: _model
                        // Capped as Search's are (01 S196): a narrow list
                        // still leaves the action room.
                        readonly property real inputWidth: Math.min(Math.max(Style.dp(120), width * 0.22),
                                                                    width * 0.4)
                        readonly property real modeWidth: Math.min(Math.max(Style.dp(70), width * 0.12),
                                                                   width * 0.2)
                        delegate: SearchResultRow {
                            id: _line
                            inputWidth: _list.inputWidth
                            modeWidth: _list.modeWidth
                            current: !!model.selected
                            showStatus: true
                            notFound: !!model.notFound
                            why: String(model.why || "")
                            notPlugged: !!model.notPlugged
                            usedTwice: !!model.usedTwice

                            // Clicks with their keys (Ctrl/Shift); the row's
                            // own hover (the ⚠ reason) still shows.
                            // One area: a click runs health.select (health.fold.toggle on a heading,
                            // health.open on a double click); a right click opens the line's menu.
                            MouseArea {
                                objectName: "healthLineMouse:" + _line.index
                                property string actionId: "health.select"
                                anchors.fill: parent
                                acceptedButtons: Qt.LeftButton | Qt.RightButton
                                cursorShape: _line.heading ? Qt.ArrowCursor : Qt.PointingHandCursor
                                onClicked: (mouse) => {
                                    if (_line.heading) {
                                        _model.toggleFold(_line.index)
                                        return
                                    }
                                    if (mouse.button === Qt.RightButton) {
                                        if (!_line.model.selected)
                                            _root.pick(_line.index, 0)
                                        _rowMenu.popup()
                                        return
                                    }
                                    _root.pick(_line.index, mouse.modifiers)
                                }
                                onDoubleClicked: (mouse) => {
                                    if (!_line.heading && mouse.button === Qt.LeftButton)
                                        _root.open(_line.index)
                                }
                            }
                        }
                    }
                }

                Label {
                    objectName: "healthNone"
                    visible: _list.count === 0
                    anchors.centerIn: parent
                    width: Math.min(parent.width - Style.dp(40), Style.dp(420))
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    text: "No problems found. Bindings with a problem would be listed here."
                    color: Style.fgMuted
                }
            }

            // Why: the reason and what can be done.
            Rectangle {
                id: _why
                objectName: "healthWhy"
                Layout.fillHeight: true
                Layout.preferredWidth: Style.dp(300)
                color: Style.bgWell
                border.color: Style.line

                readonly property var info: {
                    _root.whyRevision
                    return _root.current >= 0 ? (_model.why(_root.current) || {}) : {}
                }

                ScrollView {
                    anchors.fill: parent
                    anchors.margins: Style.dp(10)
                    contentWidth: availableWidth
                    clip: true

                    ColumnLayout {
                        width: parent.width
                        spacing: Style.dp(8)

                        Label {
                            objectName: "healthWhyTitle"
                            text: "Why"
                            font.bold: true
                            color: Style.fgStrong
                        }
                        Label {
                            Layout.fillWidth: true
                            visible: !(_why.info.findings || []).length
                            wrapMode: Text.Wrap
                            text: "Pick a line to see why it's here and what you can do about it."
                            color: Style.fgMuted
                        }
                        Repeater {
                            model: _why.info.findings || []
                            delegate: ColumnLayout {
                                required property var modelData
                                required property int index
                                Layout.fillWidth: true
                                spacing: Style.dp(4)
                                Label {
                                    objectName: "healthWhyReason:" + index
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                    text: String(modelData.why)
                                    // "Not linked" is no fault (01 S208).
                                    color: modelData.canLink ? Style.fg : Style.danger
                                }
                                Label {
                                    objectName: "healthWhyDetail:" + index
                                    Layout.fillWidth: true
                                    visible: !!modelData.detail
                                    wrapMode: Text.WrapAnywhere
                                    textFormat: Text.PlainText
                                    text: String(modelData.detail || "")
                                    color: Style.fgMuted
                                }
                                Button {
                                    objectName: "healthWhyLink:" + index
                                    actionId: "health.link"
                                    visible: !!modelData.canLink
                                    text: "Link…"
                                    highlighted: true
                                    onClicked: Commands.runOwn(_root._actions, "health.link", {path: String(modelData.path || "")})
                                }
                                Label {
                                    objectName: "healthWhyFix:" + index
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                    textFormat: Text.StyledText
                                    text: String(modelData.fixHtml)
                                    color: Style.fg
                                    linkColor: Style.accent
                                    // The link is the health.fix.follow action.
                                    onLinkActivated: (link) => Commands.runOwn(_root._actions, "health.fix.follow", {link: String(link)})
                                    MouseArea {
                                        anchors.fill: parent
                                        acceptedButtons: Qt.NoButton
                                        cursorShape: parent.hoveredLink ? Qt.PointingHandCursor
                                                                        : Qt.ArrowCursor
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Plugins (15 S4, gripe list 2 item 14): the lines plugins asked the program to show,
        // kept until dismissed. Not binding problems, so they are not in the checks or the
        // red number; the part is hidden while there are none.
        Rectangle {
            objectName: "healthPlugins"
            visible: _root.pluginNotices.length > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(Style.dp(140), _pluginsColumn.implicitHeight + Style.dp(16))
            color: Style.background
            border.width: 1
            border.color: Style.line
            radius: Style.dp(4)

            ScrollView {
                anchors.fill: parent
                anchors.margins: Style.dp(8)
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    id: _pluginsColumn
                    width: parent.width
                    spacing: Style.dp(4)

                    Label {
                        text: qsTr("Plugins")
                        font.bold: true
                    }
                    Repeater {
                        model: _root.pluginNotices
                        delegate: RowLayout {
                            required property var modelData
                            objectName: "healthPluginNotice"
                            Layout.fillWidth: true
                            spacing: Style.dp(8)
                            Label {
                                Layout.fillWidth: true
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                text: modelData.plugin + ": " + modelData.text
                                color: modelData.level === "warning" ? Style.gold : Style.fg
                            }
                            Button {
                                objectName: "healthPluginDismiss"
                                actionId: "health.plugins.dismiss"
                                text: qsTr("Dismiss")
                                onClicked: Commands.runOwn(_root._actions, "health.plugins.dismiss", {row: String(modelData.id)})
                            }
                        }
                    }
                }
            }
        }

        Label {
            objectName: "healthHints"
            Layout.fillWidth: true
            text: "Ctrl+click or Shift+click to pick several · Right-click to fix · Ctrl+Z to undo · Esc to close"
            color: Style.fgMuted
            font.pixelSize: Style.menuTextPx
        }
    }

    // A line's right-click menu (Search's, for the picked lines).
    ThemedMenu {
        id: _rowMenu
        objectName: "healthRowMenu"
        property var fixes: ({})
        // Read before ThemedMenu hides what cannot be used: a handler of the
        // opening signal here can run after it, too late for the first right-click.
        beforeShow: function() { fixes = _model.fixes() }
        // Each row is one of this window's declared actions (actionId; owner: its token).
        ThemedMenuItem {
            actionId: "health.open"; owner: _root._actions
        }
        ThemedMenuItem {
            objectName: "healthChangeTarget"
            actionId: "health.changeTarget"; owner: _root._actions
        }
        ThemedMenuItem {
            objectName: "healthRemoveBinding"
            actionId: "health.removeBinding"; owner: _root._actions
        }
        ThemedMenuItem {
            actionId: "health.copyText"; owner: _root._actions
        }
        ThemedMenuItem {
            objectName: "healthUndo"
            actionId: "health.undo"; owner: _root._actions
        }
    }

    // Open on a device with no page (not plugged in, no module), a refused edit.
    Popup {
        id: _message
        objectName: "healthMessage"
        property string popupKind: "message"
        property alias text: _messageText.text
        property alias title: _messageTitle.text
        modal: true
        anchors.centerIn: Overlay.overlay
        width: Math.min(_root.width - Style.dp(40), Style.dp(460))
        padding: Style.dp(16)
        background: Rectangle { color: Style.background; border.color: Style.line; radius: Style.dp(4) }
        contentItem: ColumnLayout {
            spacing: Style.dp(12)
            Label {
                id: _messageTitle
                objectName: "healthMessageTitle"
                Layout.fillWidth: true
                visible: text.length > 0
                wrapMode: Text.Wrap
                font.bold: true
                color: Style.fg
            }
            Label {
                id: _messageText
                objectName: "healthMessageText"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Style.fg
            }
            Button {
                actionId: "message.ok"
                Layout.alignment: Qt.AlignRight
                text: "OK"
                onClicked: Commands.runOwn(_root._actions, "message.ok")
            }
        }
    }

    // Change target…: the vJoy pickers (only what can be sent).
    Popup {
        id: _targetBox
        objectName: "healthTargetBox"
        property var start: ({})
        property int vjoyId: 0
        property string inputType: ""
        property int inputId: 0
        modal: true
        anchors.centerIn: Overlay.overlay
        width: Math.min(_root.width - Style.dp(40), Style.dp(460))
        padding: Style.dp(16)
        onOpened: {
            vjoyId = Number(start.vjoyId || 0)
            inputType = String(start.inputType || "")
            inputId = Number(start.inputId || 0)
            _targetPicker.active = false
            _targetPicker.active = true
        }
        onClosed: _targetPicker.active = false
        background: Rectangle { color: Style.background; border.color: Style.line; radius: Style.dp(4) }
        contentItem: ColumnLayout {
            spacing: Style.dp(12)
            Label {
                Layout.fillWidth: true
                text: "Change target"
                font.bold: true
                color: Style.fg
            }
            Loader {
                id: _targetPicker
                active: false
                Layout.fillWidth: true
                Layout.minimumWidth: Style.dp(220)
                sourceComponent: VJoySelector {
                    validTypes: [String(_targetBox.start.inputType || "button")]
                    onSelectionChanged: (vjoyId, inputType, inputId) => {
                        _targetBox.vjoyId = vjoyId
                        _targetBox.inputType = inputType
                        _targetBox.inputId = inputId
                    }
                    Component.onCompleted: initialize(Number(_targetBox.start.vjoyId || 0),
                                                      String(_targetBox.start.inputType || ""),
                                                      Number(_targetBox.start.inputId || 0))
                }
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: Style.dp(8)
                Button {
                    objectName: "healthTargetOk"
                    actionId: "health.target.change"
                    text: "Change"
                    enabled: _targetBox.vjoyId > 0
                    onClicked: Commands.runOwn(_root._actions, "health.target.change")
                }
                Button {
                    actionId: "health.target.cancel"
                    text: "Cancel"
                    onClicked: Commands.runOwn(_root._actions, "health.target.cancel")
                }
            }
        }
    }
}
