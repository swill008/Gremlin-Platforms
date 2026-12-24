// SPDX-License-Identifier: GPL-3.0-only
//
// qml/OscFeedbackEditor.qml, a Feedback row that names several copies of a box (16 S311):
// the "(+n copies)" label follows the draft's int `copies` and shows only for an action
// state row; picking the box already shown writes nothing (the list stays), picking another
// writes it. DEPENDS ON ROWS-RUST: the draft's `copies` is the int that its `editor_json`
// gives (`action_ids(src).len().saturating_sub(1)`), faked here as the layout's draft.
// (Failed before: no label; and the picker wrote the shown id back, collapsing the list.)
import QtQuick
import QtQuick.Controls
import QtTest
import "../../../qml"

TestCase {
    id: testCase
    name: "OscFeedbackCopies"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 600
            height: 800
            visible: true
            property alias editor: _editor
            property var draft: ({})
            property var written: []
            QtObject {
                id: _layout
                property var feedbackEditor: _win.draft
                function setFeedbackField(name, value) { _win.written.push([name, value]) }
            }
            id: _win
            OscFeedbackEditor { id: _editor; layout: _layout; width: 580 }
        }
    }

    function make(kind, copies) {
        var w = createTemporaryObject(harness, testCase)
        verify(w !== null)
        w.draft = {
            kind: kind, action: "a", copies: copies, enabled: true,
            choices: { actions: [ { value: "a", text: "A" }, { value: "b", text: "B" } ] }
        }
        return w
    }

    function label(w) {
        var l = findChild(w.editor, "oscFeedbackCopies")
        verify(l !== null)
        return l
    }

    function test_the_label_counts_the_extra_copies() {
        var w = make("action_state", 2)
        compare(label(w).visible, true)
        compare(label(w).text, "(+2 copies)")
        w.draft = { kind: "action_state", action: "a", copies: 1, choices: w.draft.choices }
        compare(label(w).text, "(+1 copy)")
        w.draft = { kind: "action_state", action: "a", copies: 0, choices: w.draft.choices }
        compare(label(w).visible, false)
    }

    function test_the_label_shows_only_for_an_action_state_row() {
        var w = make("paused", 2)
        compare(label(w).visible, false)
    }

    function test_picking_the_shown_box_keeps_the_list_and_another_replaces_it() {
        var w = make("action_state", 2)
        var picker = findChild(w.editor, "oscFeedbackAction")
        verify(picker !== null)
        compare(picker.currentValue, "a")
        picker.activated(picker.currentIndex)
        compare(w.written.length, 0)
        picker.currentIndex = picker.indexOfValue("b")
        picker.activated(picker.currentIndex)
        compare(w.written.length, 1)
        compare(w.written[0][0], "action")
        compare(w.written[0][1], "b")
    }
}
