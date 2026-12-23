// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The shared search box (01 S141, D-01-SEARCH-BOX, D-GG3-SEARCH-STANDARD):
// Ctrl+F in its window goes to it; ×, a double-click in the box and Esc clear
// everything, and Esc then leaves the box (01 S134; the leaving is done by
// the leave-text filter, window_plumbing.cpp); a line under it says "N found"
// or "Nothing matches". With tagWindow set it has the Tag checkbox: on, Enter
// turns the typed text into a tag with its own ×, a click on a tag turns it
// back into text, and turning the checkbox off turns them all back.
//
// The caller does the searching: it reads `query` (the tags and the typed
// text in one text; gremlin_core::search_tags takes it apart and matches)
// and sets count (or countText for its own wording).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style

Item {
    id: _box

    // What is being typed, without the tags.
    property alias text: _field.text
    readonly property alias tags: _state.tags
    // What to search for: each tag and an end mark, then the typed text. With
    // no tags it is the typed text. Follow this one, not text.
    readonly property alias query: _state.query
    property string placeholder: "Search…"
    // The typed-text field's objectName is "searchField" unless the window has more
    // than one box, then each gives its own (a value box's name is unique in its
    // window, 13 S129).
    property string fieldName: "searchField"
    // -1: no line; 0 or more: "N found" / "Nothing matches" while searching.
    property int count: -1
    // Replaces the line's words when set (shown while searching).
    property string countText: ""
    // Ctrl+F anywhere in the window goes to the box. Turn it off where the
    // window has its own Ctrl+F or more than one search box.
    property bool findShortcut: true
    // The window the Tag checkbox is remembered for; "" = no checkbox and no tags.
    property string tagWindow: ""
    readonly property alias tagging: _tick.checked
    // The room the checkbox takes before the box, for a caller's smallest width.
    readonly property real tickRoom: tagWindow !== "" ? _tick.implicitWidth + _bar.spacing : 0
    property real boxHeight: Style.dp(28)
    // Gets the box's keys first (arrows, Enter on a list of its own).
    property Item keyTarget: _noKeys
    // The text field itself, for a caller's font or popup.
    readonly property alias field: _field

    // Enter that made no tag.
    signal accepted()
    signal cleared()

    readonly property string _tagEnd: "\u0001"

    function focusField() {
        _field.forceActiveFocus(Qt.ShortcutFocusReason)
        _field.selectAll()
    }

    function clear() {
        if (_state.query === "")
            return
        _set([], "")
        _box.cleared()
    }

    // Shows a query (a remembered or recent search); without the Tag checkbox its
    // tags are plain text.
    function load(query) {
        // The caller may be ready before this box is.
        _readTick()
        var parts = String(query).split(_tagEnd)
        var typed = parts.pop()
        if (tagging)
            _set(parts, typed)
        else
            _set([], _plain(parts, typed))
    }

    function removeTag(index) {
        _set(_state.tags.filter((t, i) => i !== index), _field.text)
    }

    // The tag becomes typed text again, before what is typed already.
    function editTag(index) {
        var tag = _state.tags[index]
        _set(_state.tags.filter((t, i) => i !== index), _plain([tag], _field.text))
        _field.forceActiveFocus()
        _field.cursorPosition = _field.text.length
    }

    function _plain(tags, typed) {
        return tags.concat(typed.trim() === "" ? [] : [typed]).join(" ")
    }

    // Tags and text change together: one new query.
    function _set(tags, typed) {
        _state.busy = true
        _state.list = tags
        _field.text = typed
        _state.busy = false
        _state.update()
    }

    function _enter() {
        var typed = _field.text.trim()
        if (!tagging || typed === "") {
            _box.accepted()
            return
        }
        _set(_state.tags.indexOf(typed) < 0 ? _state.tags.concat([typed]) : _state.tags, "")
    }

    function _ticks() {
        try {
            return JSON.parse(_place.toolRowState("searchTag")) || {}
        } catch (e) {
            return {}
        }
    }

    // The window's checkbox as it is remembered now (another box of the same
    // window may have changed it).
    function _readTick() {
        if (tagWindow !== "")
            _setTagging(_ticks()[tagWindow] === true)
    }

    function _setTagging(on) {
        _tick.checked = on
        if (!on && _state.tags.length)
            _set([], _plain(_state.tags, _field.text))
    }

    Component.onCompleted: _readTick()
    onVisibleChanged: if (visible) _readTick()

    readonly property bool _lineShown: (_state.tags.length > 0 || _field.text.trim() !== "")
        && (_box.countText !== "" || _box.count >= 0)

    implicitHeight: _column.implicitHeight
    implicitWidth: _column.implicitWidth

    WindowPlacement { id: _place }

    QtObject {
        id: _state
        // No [] here: an array literal is a binding, and _set() assigns it
        // (qt.qml.binding.removal).
        property var list: null
        readonly property var tags: list || []
        property string query: ""
        property bool busy: false
        function update() {
            if (!busy)
                query = tags.map((t) => t + _box._tagEnd).join("") + _field.text
        }
    }

    Item { id: _noKeys }

    Shortcut {
        sequences: [StandardKey.Find]
        context: Qt.WindowShortcut
        enabled: _box.findShortcut && _box.visible && _box.enabled
        onActivated: _box.focusField()
    }

    ColumnLayout {
        id: _column
        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(4)

        RowLayout {
            id: _bar
            Layout.fillWidth: true
            spacing: Style.dp(6)

            CheckBox {
                id: _tick
                objectName: "searchTagSelect"
                noAction: "Only adds or takes out the tag filter, a value."
                visible: _box.tagWindow !== ""
                Layout.preferredHeight: _box.boxHeight
                topPadding: 0
                bottomPadding: 0
                leftPadding: 0
                focusPolicy: Qt.NoFocus
                text: "Tag"
                onToggled: {
                    var ticks = _box._ticks()
                    ticks[_box.tagWindow] = checked
                    _place.saveToolRowState("searchTag", JSON.stringify(ticks))
                    _box._setTagging(checked)
                }
            }

            JGTextField {
                id: _field
                objectName: _box.fieldName
                Layout.fillWidth: true
                Layout.preferredHeight: _box.boxHeight
                placeholderText: _state.tags.length ? "" : _box.placeholder
                // The focused style's own is a dark one, lost on the black box.
                placeholderTextColor: Style.fgMuted
                selectByMouse: true
                leftPadding: Style.dp(6) + (_chips.visible ? _chips.width + Style.dp(4) : 0)
                rightPadding: Style.dp(24)
                topPadding: 0
                bottomPadding: 0
                verticalAlignment: TextInput.AlignVCenter

                onTextChanged: _state.update()
                onAccepted: _box._enter()
                Keys.forwardTo: [_box.keyTarget]
                // Esc clears the search; the program then leaves the box (01 S134).
                Keys.onEscapePressed: (event) => {
                    _box.clear()
                    event.accepted = true
                }

                // A double-click clears: the second press near the first, within
                // the system's double-click time (the field has no signal for it).
                property var firstPress: null
                onPressed: (event) => {
                    if (event.button !== Qt.LeftButton)
                        return
                    var hints = Application.styleHints
                    var now = { at: Date.now(), x: event.x, y: event.y }
                    var before = firstPress
                    if (before !== null && now.at - before.at < hints.mouseDoubleClickInterval
                            && Math.abs(now.x - before.x) < hints.startDragDistance
                            && Math.abs(now.y - before.y) < hints.startDragDistance) {
                        firstPress = null
                        _box.clear()
                    } else {
                        firstPress = now
                    }
                }

                // The tags, before the typed text; many of them scroll, the
                // newest in view.
                Flickable {
                    id: _chips
                    objectName: "searchTags"
                    visible: _state.tags.length > 0
                    anchors.left: parent.left
                    anchors.leftMargin: Style.dp(4)
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(_chipRow.implicitWidth, parent.width * 0.6)
                    height: _chipRow.implicitHeight
                    contentWidth: _chipRow.implicitWidth
                    contentHeight: height
                    flickableDirection: Flickable.HorizontalFlick
                    boundsBehavior: Flickable.StopAtBounds
                    clip: true
                    ScrollBar.horizontal: ScrollBar {}
                    onContentWidthChanged: contentX = Math.max(0, contentWidth - width)
                    onWidthChanged: contentX = Math.max(0, contentWidth - width)

                    Row {
                        id: _chipRow
                        spacing: Style.dp(4)
                        Repeater {
                            model: _state.tags
                            delegate: Rectangle {
                                id: _chip
                                required property string modelData
                                required property int index
                                objectName: "searchTag:" + index
                                implicitWidth: _chipText.implicitWidth + _chipX.width + Style.dp(8)
                                implicitHeight: _box.boxHeight - Style.dp(6)
                                radius: Style.dp(4)
                                color: Style.alpha(Style.accent, 0.35)
                                border.color: Style.accent
                                border.width: Style.dp(1)
                                // A click on the words: back into text.
                                MouseArea {
                                    property string noAction: "Only puts a tag back into the search text to edit."
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: _box.editTag(_chip.index)
                                }
                                Label {
                                    id: _chipText
                                    x: Style.dp(6)
                                    anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.PlainText
                                    text: _chip.modelData
                                    font: _field.font
                                    color: Style.fgStrong
                                }
                                Item {
                                    id: _chipX
                                    objectName: "searchTagRemove:" + _chip.index
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.bottom: parent.bottom
                                    width: Style.dp(18)
                                    Label {
                                        anchors.centerIn: parent
                                        text: "×"
                                        font.pixelSize: Style.dp(14)
                                        color: _chipArea.containsMouse ? Style.fgStrong : Style.fgMuted
                                    }
                                    MouseArea {
                                        property string noAction: "Only takes a tag out of the search text."
                                        id: _chipArea
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.ArrowCursor
                                        onClicked: _box.removeTag(_chip.index)
                                    }
                                }
                            }
                        }
                    }
                }

                Label {
                    objectName: "searchClear"
                    anchors.right: parent.right
                    anchors.rightMargin: Style.dp(6)
                    anchors.verticalCenter: parent.verticalCenter
                    visible: _state.query !== ""
                    text: "×"
                    font.pixelSize: Style.dp(16)
                    color: _clearArea.containsMouse ? Style.fgStrong : Style.fgMuted
                    ToolTip.visible: _clearArea.containsMouse
                    ToolTip.text: "Clear the search (Esc)"
                    MouseArea {
                        property string noAction: "Only empties the search text, a value."
                        id: _clearArea
                        anchors.fill: parent
                        anchors.margins: -Style.dp(4)
                        hoverEnabled: true
                        cursorShape: Qt.ArrowCursor
                        onClicked: _box.clear()
                    }
                }
            }
        }

        Label {
            objectName: "searchCount"
            Layout.fillWidth: true
            elide: Text.ElideRight
            visible: _box._lineShown
            color: _box.countText === "" && _box.count === 0 ? Style.fgMuted : Style.fgSoft
            text: _box.countText !== "" ? _box.countText
                : _box.count === 0 ? "Nothing matches"
                : _box.count + " found"
        }
    }
}
