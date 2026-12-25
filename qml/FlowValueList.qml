// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style

import "confirm.js" as Confirm
import "flow_values.js" as Values
import "treat_as.js" as TreatAs

// The in-place list of the Binding Flow Editor (16 S83-S92, S324-S328; contract 3.4, 3.6, 3.10 b;
// pictures C-5b, C-5c, C-7): a click on a value that is a pick from a list opens the list right
// under it. A click on a row picks it (that is the Enter, one Undo step); arrow keys move, Enter
// picks, Esc closes; a list of more than 12 rows has a find line at its top.
//
// A row has a state (box.value.choices, 3.6): Normal, Used (the name in grey then small grey
// words "used by Test Stick · Button 3", still choosable, with its tooltip), NotClaimed (the name
// dimmed then "(not claimed)" in red, not choosable, no hover shade, with its tooltip), or New
// (Change Mode's "New Mode...": a click turns it into a name field; Enter makes the mode and picks
// it; a taken or empty name is refused under the field). The picked row keeps only its tick.
// Tooltips are drawn under the pointer, not above the row, so they never cover the box's value.
// New Mode... depends on question 4 a (contract section 9): the owner makes the mode at the top level
// and refuses a taken name with "That name is taken."; this list only shows the sentence it is given.
//
// `editor` is the FlowEditor: valueSet(box, key, to, confirm) answers "" when done, else the
// sentence (R3); valueCancel(). A control box's Treat as that would remove connections is refused
// with the 05 S46 question's text: this asks it (treat_as.js, the window's words) and sends the
// pick again with `confirm` true on Change and Remove. The window opens it with box.value.edit's
// answer and box.value.choices' rows through `beginWith`.
FocusScope {
    id: _list

    property var editor: null
    property bool isOpen: false
    property string boxId: ""
    property string key: ""
    // box.value.choices' rows: {value, text, note, state, tip, selected}.
    property var choices: []
    // The part's place in screen pixels, in this item's coordinates.
    property rect anchor: Qt.rect(0, 0, 0, 0)
    // The sentence under the list: a refused pick or New Mode...'s refusal.
    property string error: ""
    property string findText: ""
    // The row the arrow keys are on (an index in `shown`), -1 for none.
    property int current: -1
    // The name field of New Mode... is open.
    property bool naming: false

    readonly property var shown: Values.matching(choices, findText)
    readonly property bool hasFind: choices.length >= Values.FIND_FROM
    readonly property int rowHeight: Style.dp(24)
    readonly property alias nameField: _name
    readonly property alias rowsView: _rows
    readonly property alias findField: _find
    // The tooltip under the pointer now ("" for none).
    readonly property string tip: _tipText

    property string _tipText: ""
    property real _tipX: 0
    property real _tipY: 0

    signal kept(string box, string key)
    signal closed()

    visible: isOpen
    z: 10
    x: anchor.x
    y: anchor.y + anchor.height + Style.dp(2)
    width: Math.max(anchor.width, Style.dp(220))
    height: _frame.height

    function beginWith(j, rows, rect) {
        if (isOpen)
            _close(false)
        boxId = String(j.box || boxId)
        key = String(j.value !== undefined ? j.value : (j.key || ""))
        choices = rows || []
        anchor = rect || Qt.rect(0, 0, 0, 0)
        error = ""
        findText = ""
        naming = false
        _tipText = ""
        // The arrow keys start on the selected row.
        current = -1
        for (var i = 0; i < choices.length; i++) {
            if (choices[i].selected) {
                current = i
                break
            }
        }
        isOpen = true
        forceActiveFocus()
        if (hasFind)
            _find.forceActiveFocus()
    }

    // A click or Enter on row `index` of `shown`. A row that can't be picked does nothing (its
    // tooltip says why); New Mode... opens the name field. True when the list closed.
    function pick(index) {
        if (!isOpen || index < 0 || index >= shown.length)
            return false
        var c = shown[index]
        if (!Values.pickable(c))
            return false
        if (c.state === "new") {
            naming = true
            error = ""
            _name.text = ""
            _name.forceActiveFocus()
            return false
        }
        return _set(c.value, false)
    }

    // Enter in New Mode...'s name field: the mode is made and picked as one step; a taken or empty
    // name is refused with the owner's sentence and the field stays (C-7).
    function makeNew() {
        return _set({ "new": _name.text }, false)
    }

    function _set(to, confirmed) {
        if (!editor)
            return false
        var r = editor.valueSet(boxId, key, JSON.stringify(to), !!confirmed)
        var sentence = Values.refusalOf(r)
        if (sentence === "") {
            var b = boxId
            var k = key
            _close(false)
            kept(b, k)
            return true
        }
        if (!confirmed && TreatAs.isQuestion(sentence)) {
            // 05 S46: a control's Treat as that removes connections asks first.
            var kind = String(to)
            var q = TreatAs.question(kind, TreatAs.countIn(sentence), true)
            q.onAccept = function() { _list._set(to, true) }
            Confirm.ask(_list, q)
            return false
        }
        error = sentence
        return false
    }

    function move(dir) {
        current = Values.moveRow(shown, current, dir)
    }

    function enter() {
        if (naming)
            return makeNew()
        return pick(current)
    }

    // Closed from outside, as FlowValueEditor.closeNow.
    function closeNow() {
        if (isOpen)
            _close(false)
    }

    function dismiss() {
        if (isOpen)
            _close(true)
    }

    function focusLost() {
        dismiss()
    }

    function _close(cancel) {
        isOpen = false
        naming = false
        error = ""
        _tipText = ""
        if (cancel && editor)
            editor.valueCancel()
        boxId = ""
        key = ""
        closed()
    }

    onActiveFocusChanged: if (!activeFocus && isOpen && !Confirm.isOpen(_list)) focusLost()

    Keys.onPressed: (e) => {
        if (e.key === Qt.Key_Down) {
            move(1)
            e.accepted = true
        } else if (e.key === Qt.Key_Up) {
            move(-1)
            e.accepted = true
        } else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
            enter()
            e.accepted = true
        } else if (e.key === Qt.Key_Escape) {
            dismiss()
            e.accepted = true
        }
    }

    Rectangle {
        id: _frame
        objectName: "flowListFrame"
        width: parent.width
        height: _column.implicitHeight + Style.dp(8)
        radius: Style.dp(8)
        color: Style.bgCard
        border.color: Style.lineStrong

        Column {
            id: _column
            x: Style.dp(4)
            y: Style.dp(4)
            width: parent.width - Style.dp(8)
            spacing: 0

            // The find line of a long list (3.10 b): typing narrows it.
            TextField {
                id: _find
                objectName: "flowListFind"
                visible: _list.hasFind
                width: parent.width
                height: visible ? _list.rowHeight : 0
                placeholderText: "Find"
                font.pixelSize: Style.dp(12)
                selectByMouse: true
                onTextEdited: {
                    _list.findText = text
                    _list.current = Values.moveRow(_list.shown, -1, 1)
                }
                Keys.onDownPressed: _list.move(1)
                Keys.onUpPressed: _list.move(-1)
                Keys.onReturnPressed: _list.enter()
                Keys.onEnterPressed: _list.enter()
                Keys.onEscapePressed: _list.dismiss()
            }

            // At most 12 rows show; a longer list scrolls.
            ListView {
                id: _rows
                objectName: "flowListRows"
                width: parent.width
                height: Math.min(count, Values.FIND_FROM - 1) * _list.rowHeight
                clip: true
                interactive: count > Values.FIND_FROM - 1
                model: _list.shown
                currentIndex: _list.current
                ScrollBar.vertical: ScrollBar {}
                onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
                delegate: Rectangle {
                    id: _row
                    required property var modelData
                    required property int index
                    readonly property bool pickable: Values.pickable(modelData)
                    // The colours the row is drawn in (3.6): a not-claimed row dimmed, a used one grey.
                    readonly property color nameColor: modelData.state === "notClaimed" ? Style.fgDisabled
                                                     : modelData.state === "used" ? Style.fgMuted : Style.fg
                    readonly property color wordsColor: modelData.state === "notClaimed" ? Style.danger : Style.fgMuted
                    readonly property string words: modelData.state === "notClaimed"
                        ? (modelData.note || "(not claimed)") : (modelData.note || "")
                    objectName: "flowListRow:" + index
                    width: _rows.width
                    height: _list.rowHeight
                    radius: Style.dp(4)
                    // The pointer's row has the hover shade; a row that can't be picked never lights
                    // (C-5c); the arrow keys' row lights the same way.
                    color: pickable && (_area.containsMouse || index === _list.current)
                           ? Style.menuHover : "transparent"

                    Text {
                        objectName: "flowListTick"
                        x: Style.dp(6)
                        anchors.verticalCenter: parent.verticalCenter
                        visible: _row.modelData.selected
                        text: "✓"
                        font.family: Style.symbolFont
                        font.pixelSize: Style.dp(12)
                        color: Style.fg
                    }
                    Text {
                        id: _label
                        objectName: "flowListName"
                        x: Style.dp(24)
                        anchors.verticalCenter: parent.verticalCenter
                        text: _row.modelData.text
                        font.pixelSize: Style.dp(12)
                        color: _row.nameColor
                    }
                    // The small grey words after a used row; "(not claimed)" in red after a row the
                    // output module doesn't claim (the program's can't send colour).
                    Text {
                        objectName: _row.modelData.state === "notClaimed" ? "flowListNotClaimed" : "flowListNote"
                        visible: _row.words !== ""
                        x: _label.x + _label.implicitWidth + Style.dp(8)
                        width: Math.max(0, parent.width - x - Style.dp(6))
                        anchors.verticalCenter: parent.verticalCenter
                        text: _row.words
                        elide: Text.ElideRight
                        font.pixelSize: Style.dp(10)
                        color: _row.wordsColor
                    }

                    MouseArea {
                        id: _area
                        property string actionId: "flowEditor.box.value.set"
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: _row.pickable ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: _list.pick(_row.index)
                        onPositionChanged: (m) => {
                            _list._tipText = _row.modelData.tip || ""
                            var p = mapToItem(_list, m.x, m.y)
                            _list._tipX = p.x
                            _list._tipY = p.y
                        }
                        onEntered: _list._tipText = _row.modelData.tip || ""
                        onExited: _list._tipText = ""
                    }
                }
            }

            // New Mode...'s name field (C-7).
            TextField {
                id: _name
                objectName: "flowListNewName"
                visible: _list.naming
                width: parent.width
                height: visible ? _list.rowHeight : 0
                placeholderText: "Mode name"
                font.pixelSize: Style.dp(12)
                selectByMouse: true
                onAccepted: _list.makeNew()
                Keys.onEscapePressed: _list.dismiss()
            }

            Text {
                objectName: "flowListError"
                visible: _list.error !== ""
                width: parent.width
                leftPadding: Style.dp(6)
                topPadding: Style.dp(2)
                text: _list.error
                wrapMode: Text.WordWrap
                font.pixelSize: Style.dp(11)
                color: Style.dangerText
            }
        }
    }

    // The tooltip, drawn under the pointer (README-C's second detail).
    Rectangle {
        objectName: "flowListTip"
        visible: _list._tipText !== ""
        x: _list._tipX + Style.dp(8)
        y: _list._tipY + Style.dp(18)
        z: 2
        width: Math.min(_tipLabel.implicitWidth + Style.dp(12), Style.dp(320))
        height: _tipLabel.implicitHeight + Style.dp(8)
        radius: Style.dp(4)
        color: Style.bgRaised
        border.color: Style.lineStrong
        Text {
            id: _tipLabel
            x: Style.dp(6)
            y: Style.dp(4)
            width: parent.width - Style.dp(12)
            text: _list._tipText
            wrapMode: Text.WordWrap
            font.pixelSize: Style.dp(11)
            color: Style.fg
        }
    }
}
