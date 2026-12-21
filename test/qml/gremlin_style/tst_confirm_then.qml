// SPDX-License-Identifier: GPL-3.0-only
//
// qml/DismissibleDialog.qml confirmThen(): its follow-up functions are stored before
// the question opens or is answered, so an answer armed by the control API
// (Confirm.autoYes, 13 S123) runs onYes once and leaves nothing stored; a normal
// open then confirmed() runs onYes once too. (Failed before: the callbacks were stored
// after the armed answer had already been given, so onYes never ran and stayed stored
// for a later, unrelated answer.)
import QtQuick
import QtQuick.Controls
import QtTest
import "../../../qml"
import "../../../qml/confirm.js" as Confirm

TestCase {
    id: testCase
    name: "ConfirmThen"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 400
            height: 300
            visible: true
            property int yes: 0
            property int no: 0
            property alias dlg: _dlg
            DismissibleDialog { id: _dlg }
        }
    }

    function make() {
        var w = createTemporaryObject(harness, testCase)
        verify(w !== null)
        return w
    }

    function ask(w) {
        w.dlg.confirmThen("Undo?", "text", "Undo",
                          function() { w.yes++ }, function() { w.no++ }, true)
    }

    function cleanup() {
        Confirm.clearAutoYes()
    }

    function test_armed_answer_runs_on_yes_once_and_stores_nothing() {
        var w = make()
        Confirm.autoYes(w, "yes")
        ask(w)
        compare(w.yes, 1)
        compare(w.no, 0)
        compare(w.dlg._onYes, null)
        compare(w.dlg._onNo, null)
        compare(w.dlg.opened, false)
        // A later, unrelated answer runs nothing.
        w.dlg.confirmed()
        compare(w.yes, 1)
    }

    function test_open_then_confirmed_runs_on_yes_once() {
        var w = make()
        ask(w)
        compare(w.yes, 0)
        compare(w.dlg.destructive, true)
        w.dlg.confirmed()
        compare(w.yes, 1)
        w.dlg.confirmed()
        compare(w.yes, 1)
        compare(w.no, 0)
    }
}
