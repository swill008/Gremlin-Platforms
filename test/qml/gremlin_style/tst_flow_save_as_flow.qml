// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowSaveAsFlow.qml, the Save as Flow box (16 S178, S181; picture 10), over a stand-in window
// with the form the editor's saveFlowForm() gives. Name starts as the form's name, up to 40
// characters; Level is Advanced at first; the Saved to line and the note box are the form's
// words; Save is greyed while Name is blank and hands what was typed on; shown again after Cancel
// on the name question it holds what was typed.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowSaveAsFlow"
    when: windowShown
    width: 100
    height: 100

    readonly property string form: JSON.stringify({
        name: "Tempo",
        reason: "",
        level: "advanced",
        saved_to: "Action Library › Mine (export it from there to share it)",
        note: ["1 open end: where the connection into Tempo came from (Button 3's Claim).",
               "Whoever inserts the flow connects their own control there. Nothing in the profile changes."]
    })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 800
            height: 700
            visible: true
            property alias box: _box
            property var savedWith: []
            FlowSaveAsFlow {
                id: _box
                onSaved: (name, description, level) => _win.savedWith.push({ name: name, description: description, level: level })
            }
        }
    }

    property var win: null

    function init() {
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        waitForRendering(win.contentItem)
    }

    function _open(again) {
        win.box.show(form, again)
        tryVerify(function() { return win.box.opened })
    }

    function _field(name) {
        var item = findChild(win.box.contentItem, name)
        verify(item !== null, "no " + name)
        return item
    }

    function test_the_box_opens_with_the_forms_name_advanced_and_words() {
        _open(null)
        compare(_field("flowSaveName").text, "Tempo")
        compare(_field("flowSaveAdvanced").checked, true)
        compare(_field("flowSaveSimple").checked, false)
        compare(_field("flowSaveSavedTo").text, "Action Library › Mine (export it from there to share it)")
        verify(String(_field("flowSaveNote").children[0].text).indexOf("1 open end: where the connection into Tempo") === 0)
        compare(win.box.popupKind, "message")
    }

    function test_name_is_one_line_up_to_40_characters() {
        _open(null)
        compare(_field("flowSaveName").maximumLength, 40)
        _field("flowSaveName").text = ""
        keyClick(Qt.Key_A)
        _field("flowSaveName").text = new Array(60).join("x")
        compare(_field("flowSaveName").text.length, 40)
    }

    function test_save_hands_on_what_was_typed_and_closes() {
        _open(null)
        _field("flowSaveName").text = "Short toggles"
        _field("flowSaveDescription").text = "A short press toggles."
        _field("flowSaveSimple").checked = true
        verify(win.box._save())
        tryVerify(function() { return !win.box.opened })
        compare(win.savedWith.length, 1)
        compare(win.savedWith[0].name, "Short toggles")
        compare(win.savedWith[0].description, "A short press toggles.")
        compare(win.savedWith[0].level, "simple")
    }

    function test_a_blank_name_saves_nothing() {
        _open(null)
        _field("flowSaveName").text = "   "
        compare(win.box._save(), false)
        verify(win.box.opened)
        compare(win.savedWith.length, 0)
    }

    function test_after_cancel_on_the_name_question_it_shows_what_was_typed() {
        _open({ name: "Typed name", description: "Typed text", level: "simple" })
        compare(_field("flowSaveName").text, "Typed name")
        compare(_field("flowSaveDescription").text, "Typed text")
        compare(_field("flowSaveSimple").checked, true)
    }
}
