// SPDX-License-Identifier: GPL-3.0-only
//
// rowlookup-fix (01 S146 (1), 13 S124): a window's own action that refuses a row
// (none, or several called that) answers {error, code} from Commands.runOwn and does
// not throw out of the click handler; Commands.matchRow is row_lookup.js, so a key is
// exact and a shared name lists the keys.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Menus

TestCase {
    id: testCase
    name: "RowClicks"
    when: windowShown
    width: 100
    height: 100

    property var rows: [
        { key: "a:1", name: "Button 1" },
        { key: "a:2", name: "Button 1" },
        { key: "Pick", name: "Other" },
        { key: "b:1", name: "Pick" }
    ]

    Component {
        id: harness
        ApplicationWindow {
            width: 200
            height: 100
            visible: true
            title: "Row clicks"
        }
    }

    function openOwner(win) {
        var own = Commands.openWindow(win, "rowClicks")
        var rows = testCase.rows
        Commands.defineActions(own, [
            { id: "rowClicks.go", text: "Go",
              args: [ { name: "row", type: "string", required: true, about: "A row." } ],
              run: function(a) {
                  return Commands.matchRow(rows, a.row,
                      function(r) { return r.name }, function(r) { return r.key }).key
              } }
        ])
        return own
    }

    function test_a_refused_row_does_not_throw_out_of_a_click() {
        var win = createTemporaryObject(harness, testCase)
        var own = openOwner(win)
        // runOwn logs each refusal (a warning, not a throw).
        ignoreWarning(new RegExp("Commands.runOwn: 'rowClicks.go' refused"))
        ignoreWarning(new RegExp("Commands.runOwn: 'rowClicks.go' refused"))
        var shared = Commands.runOwn(own, "rowClicks.go", { row: "button 1" })
        compare(shared.code, "bad_args")
        verify(shared.error.indexOf("a:1, a:2") >= 0, shared.error)
        var none = Commands.runOwn(own, "rowClicks.go", { row: "Nothing" })
        compare(none.code, "not_found")
        Commands.closeWindow(own)
    }

    function test_a_key_finds_its_row_and_beats_a_name_spelled_the_same() {
        var win = createTemporaryObject(harness, testCase)
        var own = openOwner(win)
        compare(Commands.runOwn(own, "rowClicks.go", { row: "a:2" }), "a:2")
        compare(Commands.runOwn(own, "rowClicks.go", { row: "Pick" }), "Pick")
        Commands.closeWindow(own)
    }

    // Two sticks with one shown title (HidHide's device rows): a click passes the second
    // one's instance id and gets that row; its title alone is refused as several rows.
    function test_a_click_on_the_second_of_two_same_title_rows_gets_that_row() {
        var win = createTemporaryObject(harness, testCase)
        var own = openOwner(win)
        ignoreWarning(new RegExp("Commands.runOwn: 'rowClicks.go' refused"))
        compare(Commands.runOwn(own, "rowClicks.go", { row: "a:2" }), "a:2")
        compare(Commands.runOwn(own, "rowClicks.go", { row: "Button 1" }).code, "bad_args")
        Commands.closeWindow(own)
    }
}
