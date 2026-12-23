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
import "search"
import "row_lookup.js" as RowLookup
import "search/search_text.js" as SearchText
import "window_actions.js" as WindowActions

// Search (D-01-SEARCH-INDEX): type to find keys, actions, names and outputs
// in every profile, the open one and the Device Library, as you type. The Rust
// SearchModel (native/crates/ui search_model.rs) does the searching; this window
// shows it (01 S196): Listen, the shared search box with its Tag checkbox and
// Aa / ab / .*, the Suggestion list checkbox with the status line, recent searches in the drop-down under the
// empty box, Look in / Show on the left, results grouped profile › device in
// the middle, the picked result on the right. Search shows no health marks
// (those are Health's, 01 S197). A result opens through
// Main.goToSearchRow(row) (another profile or the Device Library included).
// Opened by Main.openSearch(text) from the toolbar, Tools › Mapping ›
// Search…, Ctrl+Shift+F and Find uses… menus.
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _root

    ToolWindowMemory {
        host: _root
        name: "search"
        defaultWidth: Style.fitWidth(Style.dp(1100), Screen)
        defaultHeight: Style.fitHeight(Style.dp(700), Screen)
    }

    // Esc is this window's own (clear, then close; stops Listen), in the
    // box too (the leave-text filter, window_plumbing.cpp).
    property bool leaveTextOnEscape: false

    // The narrowest window where the sidebar, the results and (when open) the
    // picked result's pane all fit (GC-TOOLS-7): window margins 10+10, spacing
    // 6 between panes, list border 1+1; a result line is the heading's left
    // margin 38, Input 160 + 8, Mode 80 + 8, an action room of 120 (as Health,
    // 01 S197) + 8, "Fold all" + 8. A screen narrower than that caps it.
    readonly property real resultsRoom: Style.dp(38 + 160 + 8 + 80 + 8 + 120 + 8 + 8 + 2)
        + _foldAll.implicitWidth
    readonly property real contentWidth: Style.dp(20 + 6) + _sidebar.implicitWidth + resultsRoom
        + (detailOpen ? Style.dp(6) + _detail.implicitWidth : 0)
    minimumWidth: Style.fitWidth(contentWidth, Screen)
    minimumHeight: Style.fitHeight(Style.dp(420), Screen)
    color: Style.background
    U.Universal.theme: Style.theme
    title: "Search"

    readonly property SearchModel search: _model
    // The picked result's row in the model (-1: none).
    property int current: -1
    property string sortColumn: ""
    property int sortOrder: Qt.AscendingOrder
    property bool allFolded: false
    // The detail pane, remembered by the model when it can.
    property bool _detailLocal: true
    readonly property bool detailOpen: _model.detailOpen === undefined
                                       ? _detailLocal : !!_model.detailOpen
    // Bumped to read the picked result's detail again.
    property int detailRevision: 0

    readonly property bool listening: !!_model.listening
    readonly property bool typed: String(_model.text || "").trim().length > 0
    readonly property bool nothingFound: typed && !listening && _model.resultCount === 0

    // The Rust SearchModel (Gremlin.Backend); it lives as long as this window.
    readonly property SearchModel _model: SearchModel {}
    Connections {
        target: _root._model
        function onModelReset() { _root.current = -1; _root.detailRevision++ }
        // An edit or undo that can't be made says why (01 S195).
        function onEditRefused(title, why) { _root.tell(title, why) }
    }

    Connections {
        target: _model
        function onTextChanged() {
            if (_box.query !== _model.text)
                _box.load(_model.text)
        }
    }

    // Fills the box (Main.openSearch: text, or {text}) and searches.
    function fill(textOrQuery) {
        var t = textOrQuery
        if (t !== null && typeof t === "object")
            t = t.text
        if (t !== undefined && t !== null)
            _model.text = String(t)
        focusBox()
    }

    // Main.openSearch: fills the box and searches now.
    function searchFor(text) {
        _model.searchFor(String(text))
        focusBox()
    }

    function focusBox() {
        _box.focusField()
    }

    function setDetailOpen(on) {
        if (_model.detailOpen === undefined)
            _detailLocal = on
        else
            _model.detailOpen = on
    }

    function itemOf(index) {
        if (index < 0 || index >= _list.count)
            return null
        _list.positionViewAtIndex(index, ListView.Contain)
        return _list.itemAtIndex(index)
    }

    function isResult(index) {
        var item = itemOf(index)
        return !!item && item.kind === "result"
    }

    // Moves the pick to the next result up (-1) or down (+1).
    function move(step) {
        var i = current < 0 ? (step > 0 ? -1 : _list.count) : current
        for (i += step; i >= 0 && i < _list.count; i += step) {
            if (isResult(i)) {
                pick(i)
                return
            }
        }
    }

    function pick(index) {
        current = index
        detailRevision++
        if (index >= 0)
            _list.positionViewAtIndex(index, ListView.Contain)
    }

    // A result's fields, for Main.goToSearchRow.
    function rowOf(index) {
        var item = itemOf(index)
        if (!item || item.kind !== "result")
            return null
        // Main.goToSearchRow reads the SearchRow field names (snake_case).
        var roles = _model.get(index) || {}
        var row = { row: index }
        for (var name in roles)
            row[SearchText.snake(name)] = roles[name]
        return row
    }

    function open(index) {
        if (index < 0)
            index = firstResult()
        var row = rowOf(index)
        var main = Helpers.mainWindow()
        if (!row || !main)
            return
        pick(index)
        // A device that isn't plugged in and has no module has no page (01 S195): say so.
        var why = String(_model.openMessage(index) || "")
        if (why.length) {
            _root.tell("", why)
            return
        }
        main.goToSearchRow(row)
    }

    // The window's notice box (one OK): Open's message, a refused edit.
    function tell(title, text) {
        _openMessage.title = String(title || "")
        _openMessage.text = String(text || "")
        _openMessage.open()
    }

    // What the picked row's menu and side panel offer (01 S195).
    function fixesOf(index) {
        return index >= 0 ? (_model.fixes(index) || {}) : {}
    }

    // Remove binding…: asks, then removes.
    function askRemove(index) {
        var question = String(_model.removeQuestion(index) || "")
        if (!question.length)
            return null
        return Confirm.ask(_root, {
            title: question,
            note: "Undo (Ctrl+Z) in this window puts it back until the profile is saved or closed.",
            action: "Remove",
            onAccept: function() { _model.removeBinding(index) }
        })
    }

    // Change target…: the vJoy pickers the action editor uses.
    function askChangeTarget(index) {
        var start = _model.changeTargetOf(index) || {}
        if (start.vjoyId === undefined)
            return
        _targetBox.row = index
        _targetBox.start = start
        _targetBox.open()
    }

    function undo() {
        return _model.undo()
    }

    function firstResult() {
        for (var i = 0; i < _list.count; i++)
            if (isResult(i))
                return i
        return -1
    }

    function openInMappingEditor(index) {
        var row = rowOf(index)
        var main = Helpers.mainWindow()
        if (row && main && String(row.device_name || "").length)
            main.openDeviceMappingEditorForCard({ name: row.device_name, guid: row.device_guid })
    }

    function searchForTarget(index) {
        var row = rowOf(index)
        if (!row)
            return
        if (typeof _model.searchForTarget === "function") {
            _model.searchForTarget(index)
            return
        }
        var targets = row.targets || []
        if (targets.length)
            _model.searchFor("\"" + String(targets[0]) + "\"")
    }

    function copyRow(index) {
        if (index >= 0)
            _model.copyText(index)
    }

    // Enter takes the picked drop-down line first (a suggestion, a recent
    // search or Clear recent searches); false when none is picked: the box
    // then makes a tag or opens the picked (or first) result.
    function enterDropDown() {
        if (!_suggest.visible || _suggestAt < 0)
            return false
        if (showingRecent && _suggestAt >= dropList.length)
            clearRecent()
        else
            takeSuggestion(dropList[_suggestAt])
        return true
    }

    function clearRecent() {
        _model.clearRecent()
        _suggestAt = -1
    }

    function toggleListen() {
        if (listening)
            _model.stopListen()
        else
            _model.listen()
    }

    function setSort(column) {
        if (sortColumn === column)
            sortOrder = sortOrder === Qt.AscendingOrder ? Qt.DescendingOrder : Qt.AscendingOrder
        else {
            sortColumn = column
            sortOrder = Qt.AscendingOrder
        }
        _model.setSort(column, sortOrder)
    }

    // The "?" list: the mark's own click toggles it (HelpMark._activate); the action sets it.
    function showHelp(on) {
        if (on && !_helpButton.popupOpen)
            _helpButton._activate()
        else if (!on && _helpButton.popupOpen)
            _helpButton.closePopup()
    }

    // Esc: a menu or popup closes, then Listen stops, then the box clears
    // (its text and tags), then the window closes.
    function escapePressed() {
        if (_rowMenu.visible) { _rowMenu.close(); return }
        if (_targetBox.visible) { _targetBox.close(); return }
        if (_openMessage.visible) { _openMessage.close(); return }
        if (_helpButton.popupOpen) { _helpButton.closePopup(); return }
        if (_unreadablePopup.visible) { _unreadablePopup.close(); return }
        if (_suggest.visible) { _suggest.close(); _suggestDismissed = true; return }
        if (listening) { _model.stopListen(); return }
        if (_box.query.length) {
            _box.clear()
            // Esc again closes: the recent list stays shut until asked for.
            _suggestDismissed = true
            focusBox()
            return
        }
        _root.close()
    }

    // The drop-down under the box: recent searches while the box is empty
    // (with Clear recent searches at the end), suggestions while typing
    // (only when the setting is on).
    property bool _suggestDismissed: false
    property int _suggestAt: -1
    readonly property var suggestionList: _model.suggestionsOn ? (_model.suggestions || []) : []
    readonly property var recentList: _model.recent || []
    readonly property bool showingRecent: _box.query.length === 0
    readonly property var dropList: showingRecent ? recentList : suggestionList
    // The lines arrow keys move through (Clear recent searches included).
    readonly property int dropCount: dropList.length + (showingRecent && dropList.length > 0 ? 1 : 0)
    onShowingRecentChanged: _suggestAt = -1

    // A recent search comes back whole, with its tags; a suggestion takes the
    // place of the typed text.
    function takeSuggestion(text) {
        if (showingRecent)
            _box.load(String(text))
        else
            _box.text = String(text)
        _suggest.close()
        _suggestDismissed = true
        focusBox()
        _box.field.deselect()
        _box.field.cursorPosition = _box.text.length
    }

    // A recent search as the list shows it: "Gladiator, Button 5".
    function shownSearch(query) {
        return String(query).split("\u0001").filter((t) => t.trim() !== "").join(", ")
    }

    Shortcut {
        sequences: [StandardKey.Cancel]
        onActivated: _root.escapePressed()
    }
    Shortcut {
        sequences: ["Ctrl+F"]
        onActivated: _root.focusBox()
    }
    // Undo of this window's binding edits (01 S195).
    Shortcut {
        sequences: [StandardKey.Undo]
        enabled: !!_model.canUndo && !_box.field.activeFocus
        onActivated: _root.undo()
    }

    // The box's keys that are this window's.
    Item {
        id: _boxKeys
        Keys.onUpPressed: (event) => {
            if (_suggest.visible && _root._suggestAt > 0)
                _root._suggestAt--
            else
                _root.move(-1)
        }
        Keys.onDownPressed: (event) => {
            if (_suggest.visible)
                _root._suggestAt = Math.min(_root.dropCount - 1,
                                            _root._suggestAt + 1)
            else
                _root.move(1)
        }
        Keys.onReturnPressed: (event) => { event.accepted = _root.enterDropDown() }
        Keys.onEnterPressed: (event) => { event.accepted = _root.enterDropDown() }
        // Ctrl+Z: the box's own typing first, then Search's edits.
        Keys.onPressed: (event) => {
            if (event.matches(StandardKey.Undo) && !_box.field.canUndo && !!_model.canUndo) {
                _root.undo()
                event.accepted = true
            }
        }
    }

    Component.onCompleted: {
        _actions = Commands.openWindow(_root, "search")
        _declare()
        _box.load(_model.text || "")
        Qt.callLater(focusBox)
    }
    onClosing: { _model.close(); _actions = WindowActions.closeWindow(_actions) }
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)

    // The window's declared actions (13 S119, S124). A result is named by its input's shown
    // name (or custom name), a heading by its title, matched without case; without `row`, the
    // result picked now.
    property string _actions: ""
    function _lineNames(i) {
        var r = _model.get(i) || {}
        return [String(r.inputLabel || ""), String(r.customName || ""), String(r.title || "")]
            .filter(n => n.length > 0)
    }
    // Each line's own key (row_lookup.js lineKeys: a heading's, or a result's binding; the
    // groupKey alone is shared by every line under one device heading).
    function _lineKeys() {
        var rows = []
        for (var i = 0; i < _list.count; i++)
            rows.push(_model.get(i) || {})
        return RowLookup.lineKeys(rows)
    }
    // The key of line i: what every click of this window passes, never a shown name (two
    // results may be called the same, and the lookup refuses a name that fits several).
    function _lineKey(i) {
        return _lineKeys()[i] || ""
    }
    // The line a row argument names (the shared lookup, row_lookup.js: throws
    // not_found, or bad_args when several lines are called that); no row: the result picked now.
    function _lineFor(row) {
        if (row === undefined || row === null || String(row) === "")
            return current
        var keys = _lineKeys()
        return RowLookup.find(RowLookup.indices(_list.count), row, i => keys[i], _lineNames)
    }
    // Whether the row argument names a line (several lines: yes, the run says which); for `enabled`.
    function _lineKnown(row) {
        if (row === undefined || row === null || String(row) === "")
            return current >= 0
        var keys = _lineKeys()
        return RowLookup.ask(RowLookup.indices(_list.count), row, i => keys[i], _lineNames)
    }
    function _rowArg(required) {
        return { name: "row", type: "string", required: required,
                 about: "The result's or heading's key, or its shown input name or title when only one is called that."
                     + (required ? "" : " Without it, the result picked now."),
                 choices: () => {
                     var keys = _lineKeys()
                     return RowLookup.choices(RowLookup.indices(_list.count), i => keys[i], _lineNames)
                 } }
    }
    function _toggle(id, text, prop, about) {
        return { id: id, text: text,
                 args: [ { name: "checked", type: "bool", required: true, about: about } ],
                 checked: () => !!_model[prop],
                 run: (a) => { _model[prop] = a.checked } }
    }
    function _declare() {
        var self = _root
        var onRow = (a) => { if (a && a.row) self.pick(self._lineFor(a.row)) }
        Commands.defineActions(_actions, [
            { id: "search.listen", text: qsTr("Listen"),
              checked: () => self.listening,
              run: () => { self.toggleListen() } },
            _toggle("search.matchCase", "Match case", "matchCase", "True to match case."),
            _toggle("search.wholeWord", "Whole word", "wholeWord", "True to match whole words."),
            _toggle("search.regex", "Regular expression", "regex", "True to read the text as a regular expression."),
            _toggle("search.suggestions", "Suggestion list while typing", "suggestionsOn",
                    "True to show the suggestion list."),
            { id: "search.lookIn", text: qsTr("Look in"),
              args: [ { name: "value", type: "choice", required: true, about: "Where to look.",
                        choices: () => _sidebar.scopes.map(s => s.name) } ],
              run: (a) => { _model.lookIn = String(a.value) } },
            { id: "search.filter", text: qsTr("Show"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The filter's key or shown name.",
                        choices: () => _sidebar.filtersOf("show").map(f => f.label) },
                      { name: "checked", type: "bool", required: true,
                        about: "True to show those results." } ],
              run: (a) => {
                  var f = RowLookup.find(_sidebar.filtersOf("show"), a.row, f => f.name, f => f.label)
                  _model.setFilter(f.name, a.checked)
              } },
            { id: "search.sort", text: qsTr("Sort"),
              args: [ { name: "value", type: "choice", required: true,
                        about: "The column to sort by; again reverses.",
                        choices: () => ["input", "mode", "action"] } ],
              run: (a) => { self.setSort(String(a.value)) } },
            { id: "search.help", text: qsTr("How to search"),
              args: [ { name: "checked", type: "bool", required: false,
                        about: "True to show the how-to-search list, false to close it; without it the list toggles." } ],
              checked: () => _helpButton.popupOpen,
              run: (a) => { self.showHelp(a && a.checked !== undefined ? a.checked : !_helpButton.popupOpen) } },
            { id: "search.foldAll", text: qsTr("Fold all"),
              run: () => { self.allFolded = !self.allFolded; _model.foldAll(self.allFolded) } },
            { id: "search.select", text: qsTr("Pick a result"), args: [_rowArg(true)],
              enabled: (a) => self._lineKnown(a && a.row),
              reason: () => qsTr("No such result in the list."),
              run: (a) => { self.pick(self._lineFor(a.row)) } },
            { id: "search.fold.toggle", text: qsTr("Fold or unfold a heading"), args: [_rowArg(true)],
              enabled: (a) => self._lineKnown(a && a.row),
              reason: () => qsTr("No such heading in the list."),
              run: (a) => { _model.toggleFold(self._lineFor(a.row)) } },
            { id: "search.open", text: "Open", args: [_rowArg(false)],
              enabled: (a) => self._lineKnown(a && a.row),
              reason: () => qsTr("Pick a result first."),
              run: (a) => { onRow(a); self.open(a && a.row ? self._lineFor(a.row) : self.current) } },
            { id: "search.openInMappingEditor", text: "Open in Device Mapping Editor",
              args: [_rowArg(false)],
              enabled: (a) => self._lineKnown(a && a.row),
              reason: () => qsTr("Pick a result first."),
              run: (a) => { onRow(a); self.openInMappingEditor(a && a.row ? self._lineFor(a.row) : self.current) } },
            { id: "search.copyText", text: "Copy as text", args: [_rowArg(false)],
              enabled: (a) => self._lineKnown(a && a.row),
              reason: () => qsTr("Pick a result first."),
              run: (a) => { onRow(a); self.copyRow(a && a.row ? self._lineFor(a.row) : self.current) } },
            { id: "search.searchForTarget", text: "Search for this target", args: [_rowArg(false)],
              enabled: (a) => self._lineKnown(a && a.row),
              reason: () => qsTr("Pick a result first."),
              run: (a) => { onRow(a); self.searchForTarget(a && a.row ? self._lineFor(a.row) : self.current) } },
            { id: "search.removeBinding", text: "Remove binding\u2026", args: [_rowArg(false)],
              destructive: true, undoable: true,
              enabled: (a) => self._lineKnown(a && a.row) && !!self.fixesOf(self._lineFor(a && a.row)).remove,
              reason: () => qsTr("This result has no binding to remove."),
              run: (a) => { onRow(a); self.askRemove(a && a.row ? self._lineFor(a.row) : self.current) } },
            { id: "search.changeTarget", text: "Change target\u2026", args: [_rowArg(false)],
              enabled: (a) => self._lineKnown(a && a.row) && !!self.fixesOf(self._lineFor(a && a.row)).changeTarget,
              reason: () => qsTr("This result has no target to change."),
              run: (a) => { onRow(a); self.askChangeTarget(a && a.row ? self._lineFor(a.row) : self.current) } },
            { id: "search.undo", text: "Undo", shortcut: "Ctrl+Z",
              enabled: () => !!_model.canUndo,
              reason: () => qsTr("There is nothing to undo."),
              run: () => { self.undo() } },
            { id: "search.detail.show", text: qsTr("Show the details"),
              enabled: () => !self.detailOpen, reason: () => qsTr("The details are shown."),
              run: () => { self.setDetailOpen(true) } },
            { id: "search.detail.close", text: qsTr("Hide the details"),
              enabled: () => self.detailOpen, reason: () => qsTr("The details are hidden."),
              run: () => { self.setDetailOpen(false) } },
            { id: "search.example", text: qsTr("Try an example"),
              args: [ { name: "row", type: "string", required: true, about: "The example text.",
                        choices: () => ["F5", "key:F5", "vjoy:", "xbox:A", "osc:", "mode:Default", "gr tog"] } ],
              run: (a) => { _model.text = String(a.row); self.focusBox() } },
            { id: "search.hint.apply", text: qsTr("Apply a fix hint"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The hint's action, or its shown text when only one is called that.",
                        choices: () => RowLookup.choices(_model.nothingFoundHints || [], h => String(h.action), h => String(h.text)) } ],
              run: (a) => {
                  var h = RowLookup.find(_model.nothingFoundHints || [], a.row, x => String(x.action), x => String(x.text))
                  _model.applyHint(h.action)
                  self.focusBox()
              } },
            { id: "search.didYouMean", text: qsTr("Use the suggested spelling"),
              enabled: () => String(_model.didYouMean || "").length > 0,
              reason: () => qsTr("There is no suggested spelling."),
              run: () => { _model.applyHint("text:" + _model.didYouMean); self.focusBox() } },
            { id: "search.suggestion.take", text: qsTr("Take a suggestion"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The suggestion or recent search, as shown.",
                        choices: () => self.dropList } ],
              run: (a) => { self.takeSuggestion(String(a.row)) } },
            { id: "search.clearRecent", text: qsTr("Clear recent searches"),
              run: () => { self.clearRecent() } },
            { id: "search.unreadable.show", text: qsTr("Show unreadable profiles"),
              enabled: () => _unreadableLink.visible,
              reason: () => qsTr("Every profile could be read."),
              run: () => { _unreadablePopup.open() } },
            { id: "message.ok", text: "OK",
              enabled: () => _openMessage.visible,
              reason: () => qsTr("No message is open."),
              run: () => { _openMessage.close() } },
            { id: "search.target.change", text: "Change",
              enabled: () => _targetBox.visible && _targetBox.vjoyId > 0,
              reason: () => qsTr("Open Change target first, and pick a target."),
              run: () => {
                  _model.changeTarget(_targetBox.row, _targetBox.vjoyId,
                                           _targetBox.inputType, _targetBox.inputId)
                  _targetBox.close()
              } },
            { id: "search.target.cancel", text: "Cancel",
              enabled: () => _targetBox.visible,
              reason: () => qsTr("Change target is not open."),
              run: () => { _targetBox.close() } }
        ])
    }
    // Left for another window, and back: profiles copied into the folder
    // meanwhile are found (the model looked already when it was made).
    property bool _left: false
    onActiveChanged: {
        if (!active) {
            _left = true
            return
        }
        if (_left)
            _model.lookAgain()
        _left = false
        if (!_box.field.activeFocus && current < 0)
            focusBox()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(6)

        // Listen, the box with its Tag checkbox, the match toggles and ?.
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(4)

            Button {
                objectName: "searchListenButton"
                actionId: "search.listen"
                text: _root.listening ? "Stop" : "Listen"
                highlighted: _root.listening
                focusPolicy: Qt.NoFocus
                ToolTip.visible: hovered
                ToolTip.text: "Press a control, a key or an OSC button to search for it"
                onClicked: Commands.runOwn(_root._actions, "search.listen")
            }
            SearchBox {
                id: _box
                objectName: "searchBox"
                Layout.fillWidth: true
                Layout.leftMargin: Style.dp(8)
                tagWindow: "search"
                placeholder: "Search keys, actions, names and outputs…"
                boxHeight: _helpButton.implicitHeight
                // focusBox's Ctrl+F is the window's.
                findShortcut: false
                keyTarget: _boxKeys
                onQueryChanged: {
                    if (_model.text === query)
                        return
                    _root._suggestDismissed = false
                    _root._suggestAt = -1
                    _model.text = query
                }
                onAccepted: _root.open(_root.current)
                Connections {
                    target: _box.field
                    function onPressed() { _root._suggestDismissed = false }
                }
            }

            component Toggle: Button {
                checkable: true
                focusPolicy: Qt.NoFocus
                font.family: Style.monoFont
                implicitWidth: Style.dp(38)
                ToolTip.visible: hovered
            }
            Toggle {
                objectName: "searchMatchCase"
                actionId: "search.matchCase"
                text: "Aa"
                checked: !!_model.matchCase
                onToggled: { Commands.runOwn(_root._actions, "search.matchCase", {checked: checked}); checked = Qt.binding(() => !!_model.matchCase) }
                ToolTip.text: "Match case"
            }
            Toggle {
                objectName: "searchWholeWord"
                actionId: "search.wholeWord"
                text: "ab"
                font.underline: true
                checked: !!_model.wholeWord
                onToggled: { Commands.runOwn(_root._actions, "search.wholeWord", {checked: checked}); checked = Qt.binding(() => !!_model.wholeWord) }
                ToolTip.text: "Whole word"
            }
            Toggle {
                objectName: "searchRegex"
                actionId: "search.regex"
                text: ".*"
                checked: !!_model.regex
                onToggled: { Commands.runOwn(_root._actions, "search.regex", {checked: checked}); checked = Qt.binding(() => !!_model.regex) }
                ToolTip.text: "Regular expression"
            }
            HelpMark {
                id: _helpButton
                objectName: "searchHelp"
                property string actionId: "search.help"
                text: "How to search"
                richContent: _helpContent
            }
        }

        // The Suggestion list checkbox, then the status line: the index, the counts,
        // profiles that could not be read.
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(10)
            CheckBox {
                objectName: "searchSuggestionsOn"
                actionId: "search.suggestions"
                focusPolicy: Qt.NoFocus
                leftPadding: 0
                text: "Suggestion list while typing"
                checked: !!_model.suggestionsOn
                onToggled: {
                    Commands.runOwn(_root._actions, "search.suggestions", {checked: checked})
                    checked = Qt.binding(() => !!_model.suggestionsOn)
                }
                ToolTip.visible: hovered
                ToolTip.text: "Show a list of matching names under the search box as you type"
            }
            Label {
                objectName: "searchStatus"
                text: String(_model.statusText || "")
                visible: text.length > 0
                color: Style.fgMuted
            }
            Label {
                objectName: "searchUseCount"
                // The status line already gives the counts when it has text.
                visible: _root.typed && String(_model.statusText || "").length === 0
                text: {
                    var n = Number(_model.resultCount || 0)
                    var p = Number(_model.profileCount || 0)
                    return (n === 1 ? "1 use" : n + " uses") + " in "
                        + (p === 1 ? "1 profile" : p + " profiles")
                }
                color: Style.fgMuted
            }
            Label {
                id: _unreadableLink
                objectName: "searchUnreadable"
                readonly property var list: _model.unreadable || []
                visible: list.length > 0
                text: list.length === 1 ? "1 profile couldn't be read"
                                        : list.length + " profiles couldn't be read"
                color: Style.warn
                font.underline: true
                MouseArea {
                    property string actionId: "search.unreadable.show"
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Commands.runOwn(_root._actions, "search.unreadable.show")
                }
            }
            Item { Layout.fillWidth: true }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Style.dp(6)

            SearchSidebar {
                id: _sidebar
                objectName: "searchSidebar"
                runAction: (id, args) => Commands.runOwn(_root._actions, id, args)
                Layout.fillHeight: true
                Layout.preferredWidth: implicitWidth
                search: _model
            }

            // The results: column headings, the grouped rows, the states.
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: Style.bgWell
                border.color: Style.line
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Style.dp(1)
                    spacing: 0

                    // Sortable column headings and Fold all.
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

                            Repeater {
                                model: [{ column: "input", label: "Input" },
                                        { column: "mode", label: "Mode" },
                                        { column: "action", label: "Action" }]
                                delegate: Label {
                                    required property var modelData
                                    readonly property string column: modelData.column
                                    objectName: "searchSort:" + column
                                    readonly property real fixedWidth: column === "input"
                                        ? _list.inputWidth - Style.dp(38)
                                        : (column === "mode" ? _list.modeWidth : -1)
                                    Layout.preferredWidth: fixedWidth
                                    Layout.minimumWidth: fixedWidth < 0 ? 0 : fixedWidth
                                    Layout.maximumWidth: fixedWidth < 0 ? Number.POSITIVE_INFINITY : fixedWidth
                                    Layout.fillWidth: column === "action"
                                    text: modelData.label + (_root.sortColumn !== column ? ""
                                          : (_root.sortOrder === Qt.AscendingOrder ? " ▲" : " ▼"))
                                    color: Style.fgStrong
                                    font.bold: true
                                    elide: Text.ElideRight
                                    MouseArea {
                                        property string actionId: "search.sort"
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: Commands.runOwn(_root._actions, "search.sort", {value: parent.column})
                                    }
                                }
                            }
                            Label {
                                id: _foldAll
                                objectName: "searchFoldAll"
                                text: _root.allFolded ? "Unfold all" : "Fold all"
                                color: Style.fgMuted
                                font.underline: true
                                MouseArea {
                                    property string actionId: "search.foldAll"
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Commands.runOwn(_root._actions, "search.foldAll")
                                }
                            }
                        }
                    }

                    JGListView {
                        id: _list
                        objectName: "searchResults"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        visible: !_root.listening
                        model: _model
                        // One width for every row and the headings (01 S196);
                        // a narrow list still leaves the action room.
                        readonly property real inputWidth: Math.min(Math.max(Style.dp(160), width * 0.32),
                                                                    width * 0.4)
                        readonly property real modeWidth: Math.min(Math.max(Style.dp(80), width * 0.14),
                                                                   width * 0.2)
                        delegate: SearchResultRow {
                            inputWidth: _list.inputWidth
                            modeWidth: _list.modeWidth
                            current: index === _root.current
                            onPicked: (i) => Commands.runOwn(_root._actions, "search.select", {row: _root._lineKey(i)})
                            onOpened: (i) => Commands.runOwn(_root._actions, "search.open", {row: _root._lineKey(i)})
                            onFoldClicked: (i) => Commands.runOwn(_root._actions, "search.fold.toggle", {row: _root._lineKey(i)})
                            onMenuAsked: (i, x, y) => _rowMenu.popup()
                        }
                    }
                }

                // First open: what Search does and examples, only while
                // nothing is typed and no results show (01 S196).
                ColumnLayout {
                    objectName: "searchFirstOpen"
                    visible: !_root.typed && !_root.listening && _list.count === 0
                    anchors.centerIn: parent
                    width: Math.min(parent.width - Style.dp(40), Style.dp(520))
                    spacing: Style.dp(8)

                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fg
                        text: "Type to find a key, an action, a name or an output in your "
                            + "profiles and the Device Library. Each result "
                            + "shows its profile, device and mode. Press Enter or "
                            + "double-click to open it, or use Listen to find what you press."
                    }
                    Label { text: "Try:"; color: Style.fgMuted }
                    Flow {
                        Layout.fillWidth: true
                        spacing: Style.dp(6)
                        Repeater {
                            model: ["F5", "key:F5", "vjoy:", "xbox:A", "osc:", "mode:Default",
                                    "gr tog"]
                            delegate: Button {
                                required property string modelData
                                objectName: "searchExample:" + modelData
                                actionId: "search.example"
                                text: modelData
                                font.family: Style.monoFont
                                focusPolicy: Qt.NoFocus
                                onClicked: Commands.runOwn(_root._actions, "search.example", {row: modelData})
                            }
                        }
                    }
                }

                // Listening: what was heard; Esc stops.
                ColumnLayout {
                    objectName: "searchListening"
                    visible: _root.listening
                    anchors.centerIn: parent
                    width: Math.min(parent.width - Style.dp(40), Style.dp(480))
                    spacing: Style.dp(8)
                    Label {
                        Layout.alignment: Qt.AlignHCenter
                        text: "Press a control, a key or an OSC button…"
                        color: Style.fgStrong
                        font.bold: true
                    }
                    Label {
                        objectName: "searchHeard"
                        Layout.alignment: Qt.AlignHCenter
                        visible: text.length > 0
                        text: String(_model.heardText || "")
                        color: Style.fg
                    }
                    Label {
                        objectName: "searchListenError"
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        visible: text.length > 0
                        text: String(_model.listenError || "")
                        color: Style.warn
                    }
                    Label {
                        Layout.alignment: Qt.AlignHCenter
                        text: "Esc stops listening."
                        color: Style.fgMuted
                    }
                }

                // Nothing found: what and where, Did you mean, one-click fixes.
                ColumnLayout {
                    id: _nothing
                    objectName: "searchNothingFound"
                    visible: _root.nothingFound
                    anchors.centerIn: parent
                    width: Math.min(parent.width - Style.dp(40), Style.dp(520))
                    spacing: Style.dp(8)

                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgStrong
                        text: String(_model.nothingFoundText || "")
                    }
                    Label {
                        objectName: "searchNothingFoundTip"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        text: "Try other words, or change Look in."
                    }
                    Label {
                        objectName: "searchDidYouMean"
                        visible: String(_model.didYouMean || "").length > 0
                        text: "Did you mean <a href=\"x\">" + SearchText.escape(_model.didYouMean)
                            + "</a>?"
                        textFormat: Text.StyledText
                        color: Style.fg
                        linkColor: Style.accent
                        // The link is the search.didYouMean action.
                        onLinkActivated: Commands.runOwn(_root._actions, "search.didYouMean")
                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.NoButton
                            cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: Style.dp(6)
                        Repeater {
                            model: _model.nothingFoundHints || []
                            delegate: Button {
                                required property var modelData
                                objectName: "searchFix:" + modelData.action
                                actionId: "search.hint.apply"
                                text: modelData.text
                                focusPolicy: Qt.NoFocus
                                onClicked: Commands.runOwn(_root._actions, "search.hint.apply", {row: String(modelData.action)})
                            }
                        }
                    }
                }
            }

            // The picked result; closable, remembered.
            SearchDetail {
                id: _detail
                objectName: "searchDetail"
                visible: _root.detailOpen
                Layout.fillHeight: true
                Layout.preferredWidth: implicitWidth
                row: {
                    _root.detailRevision
                    var item = _root.current >= 0 ? _list.itemAtIndex(_root.current) : null
                    return item && item.kind === "result" ? item.model : null
                }
                info: {
                    _root.detailRevision
                    return _root.current >= 0 && row ? (_model.detail(_root.current) || {}) : {}
                }
                onOpenClicked: Commands.runOwn(_root._actions, "search.open")
                onMappingEditorClicked: Commands.runOwn(_root._actions, "search.openInMappingEditor")
                onSearchTargetClicked: Commands.runOwn(_root._actions, "search.searchForTarget")
                fixes: { _root.detailRevision; return _root.fixesOf(_root.current) }
                canUndo: !!_model.canUndo
                onRemoveClicked: Commands.runOwn(_root._actions, "search.removeBinding")
                onChangeTargetClicked: Commands.runOwn(_root._actions, "search.changeTarget")
                onUndoClicked: Commands.runOwn(_root._actions, "search.undo")
                onCloseClicked: Commands.runOwn(_root._actions, "search.detail.close")
            }
            Button {
                objectName: "searchDetailShow"
                actionId: "search.detail.show"
                visible: !_root.detailOpen
                Layout.alignment: Qt.AlignTop
                text: "‹"
                focusPolicy: Qt.NoFocus
                implicitWidth: Style.dp(24)
                ToolTip.visible: hovered
                ToolTip.text: "Show the details"
                onClicked: Commands.runOwn(_root._actions, "search.detail.show")
            }
        }

        Label {
            objectName: "searchHints"
            Layout.fillWidth: true
            text: "↑↓ move · Enter open · Esc clear · Esc again close"
            color: Style.fgMuted
            font.pixelSize: Style.menuTextPx
        }
    }

    // The drop-down under the box: recent searches (box empty) or the
    // suggestion list (setting, off by default) while typing.
    Popup {
        id: _suggest
        objectName: "searchSuggestions"
        parent: _box.field
        y: _box.field.height
        width: _box.field.width
        padding: Style.dp(2)
        focus: false
        closePolicy: Popup.CloseOnPressOutsideParent
        visible: _box.field.activeFocus && !_root._suggestDismissed && !_root.listening
                 && _root.dropList.length > 0
        background: Rectangle { color: Style.menuBg; border.color: Style.menuLine }
        contentItem: ColumnLayout {
            spacing: 0
            Repeater {
                model: _root.dropList
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    implicitHeight: _suggestText.implicitHeight + Style.dp(6)
                    color: index === _root._suggestAt || _suggestMouse.containsMouse
                           ? Style.menuHover : Style.clear
                    Label {
                        id: _suggestText
                        anchors.verticalCenter: parent.verticalCenter
                        x: Style.dp(8)
                        text: _root.shownSearch(modelData)
                        color: Style.menuText
                    }
                    MouseArea {
                        id: _suggestMouse
                        property string actionId: "search.suggestion.take"
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: Commands.runOwn(_root._actions, "search.suggestion.take", {row: String(parent.modelData)})
                    }
                }
            }
            Rectangle {
                objectName: "searchClearRecent"
                visible: _root.showingRecent
                Layout.fillWidth: true
                implicitHeight: _clearText.implicitHeight + Style.dp(6)
                readonly property bool lit: _root._suggestAt === _root.dropList.length
                                            || _clearMouse.containsMouse
                color: lit ? Style.menuHover : Style.clear
                Rectangle {
                    anchors.top: parent.top
                    width: parent.width
                    height: Style.dp(1)
                    color: Style.menuLine
                }
                Label {
                    id: _clearText
                    anchors.verticalCenter: parent.verticalCenter
                    x: Style.dp(8)
                    text: "Clear recent searches"
                    color: Style.menuTextSoft
                }
                MouseArea {
                    id: _clearMouse
                    property string actionId: "search.clearRecent"
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: Commands.runOwn(_root._actions, "search.clearRecent")
                }
            }
        }
    }

    // ? : prefixes, toggles and keys (the content of the "?" mark's popup).
    Component {
        id: _helpContent
        ColumnLayout {
            spacing: Style.dp(6)
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Style.menuText
                text: "Type any part of a name. Letters in order find it (gr tog finds "
                    + "Gear toggle), and whole words and word starts come first."
            }
            Label { text: "Look for one thing only:"; color: Style.menuTextStrong; font.bold: true }
            Repeater {
                model: _model.prefixes || []
                delegate: Label {
                    required property var modelData
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    textFormat: Text.StyledText
                    color: Style.menuText
                    text: "<b>" + SearchText.escape(SearchText.field(modelData, "name", modelData))
                        + ":</b> " + SearchText.escape(SearchText.field(modelData, "description", ""))
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Style.menuText
                text: "Aa matches case, ab matches whole words and .* uses a regular "
                    + "expression. Put a name with spaces in quotes, like device:\"T.16000M\"."
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Style.menuTextSoft
                text: "↑↓ move · Enter open · Esc clear · Esc again close"
            }
        }
    }

    // Profiles the index could not read, with the reason.
    Popup {
        id: _unreadablePopup
        objectName: "searchUnreadablePopup"
        parent: _unreadableLink
        y: _unreadableLink.height + Style.dp(4)
        width: Style.dp(480)
        padding: Style.dp(10)
        background: Rectangle { color: Style.menuBg; border.color: Style.menuLine; radius: Style.dp(4) }
        contentItem: ColumnLayout {
            spacing: Style.dp(4)
            Repeater {
                model: _unreadableLink.list
                delegate: Label {
                    required property var modelData
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.menuText
                    text: {
                        var path = modelData.length !== undefined && typeof modelData !== "string"
                                   ? modelData[0] : SearchText.field(modelData, "path", modelData)
                        var why = modelData.length !== undefined && typeof modelData !== "string"
                                  ? modelData[1] : SearchText.field(modelData, "reason", "")
                        var file = String(path).split(/[\/]/).pop()
                        return "Could not read " + file + (String(why).length ? ": " + why : "")
                    }
                }
            }
        }
    }

    // A result's right-click menu.
    ThemedMenu {
        id: _rowMenu
        objectName: "searchRowMenu"
        property var fixes: ({})
        // Read before ThemedMenu hides what cannot be used: a handler of the
        // opening signal here can run after it, too late for the first right-click.
        beforeShow: function() { fixes = _root.fixesOf(_root.current) }
        // Each row is one of this window's declared actions (actionId; owner: its token).
        ThemedMenuItem { actionId: "search.open"; owner: _root._actions }
        ThemedMenuItem { actionId: "search.openInMappingEditor"; owner: _root._actions }
        ThemedMenuItem { actionId: "search.copyText"; owner: _root._actions }
        ThemedMenuItem { actionId: "search.searchForTarget"; owner: _root._actions }
        ThemedMenuItem {
            objectName: "searchRemoveBinding"
            actionId: "search.removeBinding"; owner: _root._actions
        }
        ThemedMenuItem {
            objectName: "searchChangeTarget"
            actionId: "search.changeTarget"; owner: _root._actions
        }
        ThemedMenuItem {
            objectName: "searchUndo"
            actionId: "search.undo"; owner: _root._actions
        }
    }

    // Open on a device with no page (not plugged in, no module), a refused edit (01 S195).
    Popup {
        id: _openMessage
        objectName: "searchOpenMessage"
        property string popupKind: "message"
        property alias text: _openMessageText.text
        property alias title: _openMessageTitle.text
        modal: true
        anchors.centerIn: Overlay.overlay
        width: Math.min(_root.width - Style.dp(40), Style.dp(460))
        padding: Style.dp(16)
        background: Rectangle { color: Style.background; border.color: Style.line; radius: Style.dp(4) }
        contentItem: ColumnLayout {
            spacing: Style.dp(12)
            Label {
                id: _openMessageTitle
                objectName: "searchOpenMessageTitle"
                Layout.fillWidth: true
                visible: text.length > 0
                wrapMode: Text.Wrap
                font.bold: true
                color: Style.fg
            }
            Label {
                id: _openMessageText
                objectName: "searchOpenMessageText"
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

    // Change target…: a Map to vJoy action's vJoy device and input, only
    // what can be sent (01 S195).
    Popup {
        id: _targetBox
        objectName: "searchTargetBox"
        property int row: -1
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
                    objectName: "searchTargetOk"
                    actionId: "search.target.change"
                    text: "Change"
                    enabled: _targetBox.vjoyId > 0
                    onClicked: Commands.runOwn(_root._actions, "search.target.change")
                }
                Button {
                    objectName: "searchTargetCancel"
                    actionId: "search.target.cancel"
                    text: "Cancel"
                    onClicked: Commands.runOwn(_root._actions, "search.target.cancel")
                }
            }
        }
    }
}
