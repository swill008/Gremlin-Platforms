// SPDX-License-Identifier: GPL-3.0-only
//
// 13 S121, S122 (D-13-ARG-VALUE): action.run (Commands.runAction) checks each argument against
// its declared type before anything runs. A `value` argument takes text, a number, true or
// false, or an object (New Mode...'s {new: "<name>"}), as `to` of flowEditor.box.value.set and
// flowEditor.boxes.set does; a list is refused naming the type. A `string` argument still takes
// text only. (Failed before: `value` was no type, so it was checked as text and a number or an
// object was refused "'to' must be text.")
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Menus

TestCase {
    id: testCase
    name: "ActionArgTypes"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 200
            height: 100
            visible: true
            title: "Arg types"
        }
    }

    property var got: []

    function openOwner(win) {
        var own = Commands.openWindow(win, "argTypes")
        Commands.defineActions(own, [
            { id: "argTypes.set", text: "Set",
              args: [ { name: "to", type: "value", required: true, about: "Any value." } ],
              run: function(a) { testCase.got.push(a.to) } },
            { id: "argTypes.name", text: "Name",
              args: [ { name: "to", type: "string", required: true, about: "Text." } ],
              run: function(a) { testCase.got.push(a.to) } }
        ])
        return own
    }

    function init() {
        got = []
    }

    function test_a_value_argument_takes_text_a_number_a_bool_and_an_object() {
        var win = createTemporaryObject(harness, testCase)
        var own = openOwner(win)
        compare(Commands.runAction("Arg types", "argTypes.set", { to: "/mixer/1" }).ran, true)
        compare(Commands.runAction("Arg types", "argTypes.set", { to: 3 }).ran, true)
        compare(Commands.runAction("Arg types", "argTypes.set", { to: true }).ran, true)
        compare(Commands.runAction("Arg types", "argTypes.set", { to: { "new": "Patrol" } }).ran, true)
        compare(got.length, 4)
        compare(got[1], 3)
        compare(got[3]["new"], "Patrol")
        Commands.closeWindow(own)
    }

    function test_a_value_argument_refuses_a_list_and_a_string_argument_stays_text_only() {
        var win = createTemporaryObject(harness, testCase)
        var own = openOwner(win)
        var list = Commands.runAction("Arg types", "argTypes.set", { to: [1, 2] })
        compare(list.code, "bad_args")
        compare(list.error, "'to' must be text, a number, true or false, or an object.")
        var number = Commands.runAction("Arg types", "argTypes.name", { to: 3 })
        compare(number.code, "bad_args")
        compare(number.error, "'to' must be text.")
        compare(got.length, 0)
        Commands.closeWindow(own)
    }
}
