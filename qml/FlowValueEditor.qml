// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style

import "flow_values.js" as Values

// The in-place number and text field of the Binding Flow Editor (16 S83-S92, S324-S328; contract
// 3.4, 3.10; pictures C-6, C-2, C-3): a click on a value of a box opens it right over the value.
// Enter keeps it, Esc cancels, focus loss keeps it (a value that fails its check closes with
// nothing changed and its sentence is told), Tab keeps it and goes on to the box's next value.
// It is drawn in screen pixels at the program's own font size at every zoom (3.10 e): the
// canvas gives only the place (`anchor`, in this item's own pixels) and moves it with scroll and
// zoom. A note card under it says what a number's arrows do, how many boxes a shared item
// changes (C-2), or why the text is refused (a red frame, C-3). One Undo step at Enter.
//
// `editor` is the FlowEditor: valueCheck(box, key, text) answers "" or the sentence;
// valueSet(box, key, to) answers "" when done, else the sentence (R3); valueCancel(). The
// window opens it with box.value.edit's answer ({value, editor, text, shared?}) through
// `beginWith`; the window places `valueEditor` over the canvas (merge-only lines, contract 2.3).
Item {
    id: _ed

    // The FlowEditor (or a stand-in of its three invokables and `running`).
    property var editor: null
    property bool isOpen: false
    property string boxId: ""
    property string key: ""
    property string label: ""
    property string kind: "number"
    // The value's step, range and decimals (a number's, flow_values.js nudge).
    property var meta: ({})
    // {item, name, usedBy} when the value is a shared item's (C-2).
    property var shared: null
    // The sentence under the field, red: the check's or a refused Enter's.
    property string error: ""
    // The part's place in screen pixels, in this item's coordinates.
    property rect anchor: Qt.rect(0, 0, 0, 0)

    // The same pixel size at every zoom (3.10 e).
    readonly property int fontSize: Style.dp(12)
    readonly property alias field: _field
    readonly property string text: _field.text
    readonly property string note: error !== "" ? error
                                 : shared ? Values.sharedNote(shared)
                                 : kind === "number" ? Values.stepNote(meta) : ""

    // Closed with nothing changed, its sentence told (a refused focus loss, 3.10 a).
    signal refused(string sentence)
    // The value was kept (Enter, focus loss, Tab).
    signal kept(string box, string key)
    // Tab (dir 1) or Shift+Tab (dir -1) kept the value: the window opens the next one.
    signal tab(string box, string key, int dir)
    signal closed()

    visible: isOpen
    z: 10
    x: anchor.x
    y: anchor.y
    width: Math.max(anchor.width, Style.dp(90))
    height: Math.max(anchor.height, Style.dp(24))

    // Opens for box.value.edit's answer {value, editor, text, shared?}; `rect` is the part's place
    // and `facts` the value's declared step, range and decimals.
    function beginWith(j, rect, facts) {
        if (isOpen)
            _close(false)
        boxId = String(j.box || boxId)
        key = String(j.value !== undefined ? j.value : (j.key || ""))
        label = String((facts && facts.label) || j.label || "")
        kind = j.editor === "text" ? "text" : "number"
        meta = facts || {}
        shared = j.shared || null
        error = ""
        anchor = rect || Qt.rect(0, 0, 0, 0)
        _field.text = String(j.text === undefined ? "" : j.text)
        isOpen = true
        _field.forceActiveFocus()
        _field.selectAll()
    }

    // Asks the editor's own check as the text is typed: the red frame and the sentence (C-3).
    function check() {
        error = _ed.editor ? Values.refusalOf(_ed.editor.valueCheck(boxId, key, _field.text)) : ""
        return error === ""
    }

    function _to() {
        return kind === "number" ? Number(String(_field.text).replace(",", ".")) : _field.text
    }

    // Enter: keeps the value as one Undo step. True when it closed; a refusal (a bad value, the
    // profile running) keeps it open with the sentence and its text (3.10 i).
    function enter() {
        if (!isOpen)
            return false
        if (!_ed.editor)
            return false
        var sentence = Values.refusalOf(_ed.editor.valueSet(boxId, key, _to()))
        if (sentence !== "") {
            error = sentence
            return false
        }
        var b = boxId
        var k = key
        _close(false)
        kept(b, k)
        return true
    }

    // Closed from outside (an API set or cancel, the editor closing, another profile): no question,
    // nothing written, the editor's own state is the caller's (05 S26).
    function closeNow() {
        if (isOpen)
            _close(false)
    }

    // Esc: nothing changes.
    function dismiss() {
        if (!isOpen)
            return
        _close(true)
    }

    // The field lost the focus: keeps the value; one that fails closes with nothing changed and its
    // sentence told (3.10 a).
    function focusLost() {
        if (!isOpen)
            return
        if (!enter()) {
            var s = error
            _close(true)
            refused(s)
        }
    }

    // Tab and Shift+Tab: keeps the value and opens the box's next one; refused, it stays open.
    function tabKey(dir) {
        if (!isOpen)
            return
        var b = boxId
        var k = key
        if (enter())
            tab(b, k, dir)
    }

    // Up, Down, Page Up, Page Down on a number: one change by the step, ten for a page; the nudges
    // are kept at Enter as one Undo step (3.10 c).
    function nudge(dir, pages) {
        if (!isOpen || kind !== "number")
            return
        _field.text = Values.nudge(_field.text, meta, dir, pages)
        check()
    }

    function _close(cancel) {
        isOpen = false
        error = ""
        if (cancel && _ed.editor)
            _ed.editor.valueCancel()
        boxId = ""
        key = ""
        closed()
    }

    // The field's frame: the value's own place; red when its text is refused (C-3).
    Rectangle {
        id: _frame
        objectName: "flowValueFrame"
        anchors.fill: parent
        radius: height / 2
        color: Style.bgRaised
        border.width: 2
        border.color: _ed.error !== "" ? Style.danger : Style.accent

        TextField {
            id: _field
            objectName: "flowValueField"
            anchors.fill: parent
            anchors.leftMargin: Style.dp(4)
            anchors.rightMargin: Style.dp(4)
            background: null
            color: _ed.error !== "" ? Style.dangerText : Style.fgStrong
            selectionColor: Style.accent
            font.pixelSize: _ed.fontSize
            verticalAlignment: TextInput.AlignVCenter
            selectByMouse: true
            // A number takes digits, a sign and a point or comma; the editor's own check is the rule.
            inputMethodHints: _ed.kind === "number" ? Qt.ImhFormattedNumbersOnly : Qt.ImhNone
            onTextEdited: _ed.check()
            onAccepted: _ed.enter()
            onActiveFocusChanged: if (!activeFocus) _ed.focusLost()
            Keys.onEscapePressed: _ed.dismiss()
            Keys.onUpPressed: _ed.nudge(1, false)
            Keys.onDownPressed: _ed.nudge(-1, false)
            Keys.onPressed: (e) => {
                if (e.key === Qt.Key_PageUp) {
                    _ed.nudge(1, true)
                    e.accepted = true
                } else if (e.key === Qt.Key_PageDown) {
                    _ed.nudge(-1, true)
                    e.accepted = true
                } else if (e.key === Qt.Key_Tab) {
                    _ed.tabKey(1)
                    e.accepted = true
                } else if (e.key === Qt.Key_Backtab) {
                    _ed.tabKey(-1)
                    e.accepted = true
                }
            }
        }
    }

    // The note card under the field: what the arrows do, how many boxes a shared item changes, or
    // the sentence a refused text gets (C-2, C-3, C-6).
    Rectangle {
        id: _card
        objectName: "flowValueNote"
        visible: _ed.note !== ""
        y: parent.height + Style.dp(4)
        width: Math.max(parent.width, Math.min(_noteText.implicitWidth + Style.dp(16), Style.dp(320)))
        height: _noteText.implicitHeight + Style.dp(10)
        radius: Style.dp(6)
        color: Style.bgCard
        border.color: _ed.error !== "" ? Style.danger : Style.lineStrong
        Text {
            id: _noteText
            objectName: "flowValueNoteText"
            x: Style.dp(8)
            y: Style.dp(5)
            width: parent.width - Style.dp(16)
            text: _ed.note
            wrapMode: Text.WordWrap
            font.pixelSize: Style.dp(11)
            color: _ed.error !== "" ? Style.dangerText : Style.fgMuted
        }
    }
}
