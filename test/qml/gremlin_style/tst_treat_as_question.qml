// SPDX-License-Identifier: GPL-3.0-only
//
// qml/InputBehavior.qml, the control box dialog's Treat as (16 S85; 05 S46): the question is
// asked only when connections would go; Yes holds the change and the dialog's OK removes the
// connections; Cancel keeps them. The model is the stand-in in stand_ins/Gremlin/Profile (it
// holds the change until `ok()`, as the program's model does). An edit refused while the
// profile runs makes the rows disabled with the model's `refusal` as the reason.
import QtQuick
import QtQuick.Controls
import QtTest
import "../../../qml"
import "../../../qml/confirm.js" as Confirm
import Gremlin.Profile

TestCase {
    id: testCase
    name: "TreatAsQuestion"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 500
            height: 200
            visible: true
            property alias model: _model
            property alias behaviorRow: _row
            InputItemBindingModel { id: _model }
            InputBehavior { id: _row; inputBinding: _model }
        }
    }

    // Confirm.isOpen takes an item of the asking window (as the program passes); the
    // ApplicationWindow itself names its inner content item, not the root the question is kept under.
    function make(connections) {
        var w = createTemporaryObject(harness, testCase)
        verify(w !== null)
        w.model.connections = connections
        return w
    }

    function cleanup() {
        Confirm.clearAutoYes()
        // A question left open by a test belongs to that test's window (gone now): forget it.
        Confirm._open.splice(0, Confirm._open.length)
    }

    function test_no_connections_changes_at_once_without_asking() {
        var w = make(0)
        w.behaviorRow.treatAs("button")
        compare(Confirm.isOpen(w.behaviorRow), false)
        compare(w.model.behavior, "button")
    }

    function test_connections_ask_first_and_change_nothing_yet() {
        var w = make(2)
        w.behaviorRow.treatAs("button")
        compare(Confirm.isOpen(w.behaviorRow), true)
        compare(w.model.behavior, "axis")
    }

    function test_yes_holds_the_change_and_ok_removes_the_connections() {
        var w = make(2)
        Confirm.autoYes(w, "yes")
        w.behaviorRow.treatAs("button")
        compare(w.model.behavior, "button")
        // Held until the dialog's OK: the connections are still there.
        compare(w.model.connections, 2)
        compare(w.model.actionCount(), 0)
        w.model.ok()
        compare(w.model.connections, 0)
        compare(w.model.committed, "button")
    }

    function test_cancel_keeps_the_connections() {
        var w = make(2)
        Confirm.autoYes(w, "yes")
        w.behaviorRow.treatAs("button")
        w.model.cancel()
        compare(w.model.behavior, "axis")
        compare(w.model.connections, 2)
    }

    function test_the_question_names_connections_and_does_not_say_it_cannot_be_undone() {
        var w = make(2)
        w.behaviorRow.treatAs("button")
        // The newest question: confirm.js is one library for the whole run,
        // so an earlier case's question (its window gone) is still listed.
        var dlg = Confirm._open[Confirm._open.length - 1].dialog
        var text = dlg.bodyText + "|" + dlg.lastLine
        verify(text.indexOf("2 connections it has now.") >= 0, text)
        verify(text.indexOf("can't be undone") < 0, text)
    }

    function test_the_rows_read_the_models_refusal() {
        var w = make(2)
        w.model.refusal = "The profile is running."
        compare(w.behaviorRow.refusal, "The profile is running.")
        w.model.refusal = ""
        compare(w.behaviorRow.refusal, "")
    }
}
