// SPDX-License-Identifier: GPL-3.0-only
//
// qml/DismissibleDialog.qml ask(message, discardLabel) (16 S395): the program's Save / Discard /
// Cancel question. The Binding Flow Editor's close gives the middle button another word,
// "Don't Save", because closing keeps the changes in the open profile; with no word given the
// button still says "Discard". The middle button answers as Discard either way: discardChosen.
// Fails on bf14f5904: ask() takes no second word, so the button says "Discard".
import QtQuick
import QtQuick.Controls
import QtTest
import "../../../qml"
import "../../../qml/confirm.js" as Confirm

TestCase {
    id: testCase
    name: "AskDiscardLabel"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 400
            height: 300
            visible: true
            property int chosen: 0
            property alias dlg: _dlg
            DismissibleDialog {
                id: _dlg
                onDiscardChosen: chosen++
            }
        }
    }

    function make() {
        var w = createTemporaryObject(harness, testCase)
        verify(w !== null)
        return w
    }

    function cleanup() {
        Confirm.clearAutoYes()
    }

    function test_the_middle_button_keeps_discard_with_no_word() {
        var w = make()
        w.dlg.ask("Unsaved.")
        compare(w.dlg.titleText, "Unsaved Changes")
        compare(w.dlg.confirmText, "Save")
        compare(w.dlg.discardText, "Discard")
        compare(w.dlg.cancelText, "Cancel")
        w.dlg.close()
    }

    function test_the_middle_button_takes_the_given_word_and_still_answers_as_discard() {
        var w = make()
        w.dlg.ask("Unsaved.", "Don't Save")
        compare(w.dlg.discardText, "Don't Save")
        compare(w.dlg.confirmText, "Save")
        w.dlg._pickMiddle()
        tryCompare(w, "chosen", 1)
    }

    function test_an_asked_question_asked_again_with_no_word_is_back_to_discard() {
        var w = make()
        w.dlg.ask("Unsaved.", "Don't Save")
        w.dlg.close()
        w.dlg.ask("Unsaved.")
        compare(w.dlg.discardText, "Discard")
        w.dlg.close()
    }
}
