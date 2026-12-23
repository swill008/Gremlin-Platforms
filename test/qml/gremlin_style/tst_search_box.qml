// SPDX-License-Identifier: GPL-3.0-only
//
// qml/SearchBox.qml, the shared search box (01 S141, D-01-SEARCH-BOX):
// Ctrl+F goes to it, × clears it, Esc clears it and (01 S134) leaves the box,
// Enter is accepted, and the line under it says "N found" / "Nothing matches"
// (or the caller's countText), hidden for count -1 or a blank search.
//
// Moved from test/unit/test_search_box.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2); same steps, same expected values. The runner
// installs the program's own leave-text filter (01 S134), as the program does.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "SearchBox"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 600
            height: 300
            visible: true

            property int accepts: 0
            property int clears: 0
            property alias box: _box
            property alias tagged: _tagged
            property alias second: _second

            SearchBox {
                id: _box
                objectName: "box"
                x: 10; y: 10; width: 400
                placeholder: "Search layers…"
                onAccepted: _win.accepts++
                onCleared: _win.clears++
            }
            // Two boxes of a window with the Tag tick (gripe 115).
            SearchBox {
                id: _tagged
                objectName: "tagged"
                x: 10; y: 100; width: 500
                tagWindow: "one"
                findShortcut: false
                count: 3
                onAccepted: _win.accepts++
                onCleared: _win.clears++
            }
            SearchBox {
                id: _second
                objectName: "second"
                x: 10; y: 170; width: 400
                visible: false
                tagWindow: "one"
                findShortcut: false
            }
            SearchBox {
                objectName: "other"
                x: 10; y: 210; width: 400
                tagWindow: "two"
                findShortcut: false
            }
            Button {
                objectName: "elsewhere"
                x: 450; y: 250; width: 100; height: 30
                text: "Other"
            }
        }
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)  // as the Python test failed on engine warnings
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
        wait(200)
    }

    function find(name, from) {
        var start = from || win.contentItem
        if (start.objectName === name)
            return start
        for (var i = 0; i < start.children.length; i++) {
            var found = find(name, start.children[i])
            if (found)
                return found
        }
        return null
    }

    function click(name) {
        mouseClick(find(name))
        wait(50)
    }

    function key(code, mods) {
        keyClick(code, mods === undefined ? Qt.NoModifier : mods)
        wait(50)
    }

    function typeText(text) {
        for (var i = 0; i < text.length; i++)
            keyClick(text[i])
        wait(50)
    }

    function isShown(name) {
        var item = find(name)
        return item !== null && item.visible
    }

    function focused() {
        return find("searchField").activeFocus
    }

    function line() {
        return String(find("searchCount").text)
    }

    function test_search_box() {
        var box = win.box
        compare(find("searchField").placeholderText, "Search layers…")
        compare(focused(), false)  // start-focus

        // Ctrl+F goes to the box; typing fills it.
        key(Qt.Key_F, Qt.ControlModifier)
        compare(focused(), true)
        typeText("ab")
        compare(box.text, "ab")

        // The count line.
        compare(isShown("searchCount"), false)
        box.count = 3
        tryVerify(function() { return line() === "3 found" }, 5000, "the count line")
        compare(isShown("searchCount"), true)
        compare(line(), "3 found")
        box.count = 0
        tryVerify(function() { return line() === "Nothing matches" }, 5000, "the zero line")
        compare(line(), "Nothing matches")
        box.countText = "2 of 5 layers"
        tryVerify(function() { return line() === "2 of 5 layers" }, 5000, "the override line")
        compare(line(), "2 of 5 layers")
        box.countText = ""
        tryVerify(function() { return line() !== "2 of 5 layers" }, 5000,
                  "the override cleared")

        // Enter.
        key(Qt.Key_Return)
        compare(win.accepts, 1)
        compare(focused(), true)  // enter-kept-focus

        // × clears (and the line goes with the text).
        compare(isShown("searchClear"), true)
        click("searchClear")
        compare(box.text, "")
        compare(win.clears, 1)
        compare(!isShown("searchCount"), true)
        compare(!isShown("searchClear"), true)

        // Esc clears and leaves the box.
        box.focusField()
        typeText("mode")
        key(Qt.Key_Escape)
        compare(box.text, "")
        compare(win.clears, 2)
        compare(focused(), false)

        // Ctrl+F off: the shortcut does nothing.
        box.findShortcut = false
        key(Qt.Key_F, Qt.ControlModifier)
        compare(focused(), false)
    }

    // The query: each tag and an end mark, then what is typed.
    readonly property string end: "\u0001"

    function part(name, box) {
        return find(name, find(box || "tagged"))
    }

    function tickOn() {
        mouseClick(part("searchTagSelect"))
        wait(50)
        compare(win.tagged.tagging, true)
        win.tagged.focusField()
    }

    function tag(text) {
        typeText(text)
        key(Qt.Key_Return)
    }

    // 115: off at first, Enter is the window's; on, Enter makes a tag and
    // Enter with nothing new typed is the window's again.
    function test_enter_makes_a_tag_only_with_the_tick_on() {
        var box = win.tagged
        compare(part("searchTagSelect").checked, false)
        compare(find("searchTagSelect", find("box")).visible, false)  // no tagWindow: no tick
        box.focusField()
        tag("ab")
        compare(win.accepts, 1)
        compare(box.query, "ab")
        box.clear()

        tickOn()
        tag("Button 5")
        compare(win.accepts, 1)
        compare(box.text, "")
        compare(box.query, "Button 5" + end)
        compare(part("searchCount").visible, true)
        typeText("gl")
        compare(box.query, "Button 5" + end + "gl")
        key(Qt.Key_Return)
        compare(box.query, "Button 5" + end + "gl" + end)
        key(Qt.Key_Return)
        compare(win.accepts, 2)
        mouseClick(part("searchTagSelect"))  // off again, for the other cases
        wait(50)
    }

    function test_a_tags_x_a_click_on_a_tag_and_the_tick_off() {
        var box = win.tagged
        tickOn()
        tag("one")
        tag("two")
        tag("three")
        mouseClick(part("searchTagRemove:1"))
        wait(50)
        compare(box.query, "one" + end + "three" + end)
        // A click on the words turns the tag back into text.
        var chip = part("searchTag:0")
        mouseClick(chip, 8, chip.height / 2)
        wait(50)
        compare(box.query, "three" + end + "one")
        compare(part("searchField").activeFocus, true)
        // Off: every tag is plain text again.
        mouseClick(part("searchTagSelect"))
        wait(50)
        compare(box.query, "three one")
        compare(box.tags.length, 0)
    }

    function test_x_esc_and_a_double_click_clear_everything_data() {
        return [{ tag: "x" }, { tag: "esc" }, { tag: "double-click" }]
    }

    function test_x_esc_and_a_double_click_clear_everything(data) {
        var box = win.tagged
        tickOn()
        tag("one")
        typeText("two")
        compare(box.query, "one" + end + "two")
        var field = part("searchField")
        if (data.tag === "x")
            mouseClick(part("searchClear"))
        else if (data.tag === "esc")
            key(Qt.Key_Escape)
        else
            mouseDoubleClickSequence(field, field.width * 0.8, field.height / 2)
        wait(50)
        compare(box.query, "")
        compare(box.tags.length, 0)
        compare(win.clears, 1)
        mouseClick(part("searchTagSelect"))
        wait(50)
    }

    // Layers and Chips: no tick, and the double-click clears there too.
    function test_a_double_click_clears_a_box_without_tags() {
        win.box.focusField()
        typeText("mode")
        var field = find("searchField", find("box"))
        mouseDoubleClickSequence(field, 20, field.height / 2)
        wait(50)
        compare(win.box.text, "")
        compare(win.clears, 1)
    }

    function test_each_window_remembers_its_own_tick() {
        tickOn()
        compare(part("searchTagSelect", "other").checked, false)
        // Another box of the window follows when it shows; the next opening too.
        win.second.visible = true
        wait(50)
        compare(win.second.tagging, true)
        var again = createTemporaryObject(harness, testCase)
        compare(again.tagged.tagging, true)
        mouseClick(part("searchTagSelect"))
        wait(50)
    }

    // A remembered search: its tags with the tick on, plain text with it off.
    function test_load() {
        var box = win.tagged
        box.load("one" + end + "two" + end + "th")
        compare(box.query, "one two th")
        tickOn()
        box.load("one" + end + "two" + end + "th")
        compare(box.tags.length, 2)
        compare(box.text, "th")
        mouseClick(part("searchTagSelect"))
        wait(50)
        compare(box.query, "one two th")
    }

    // 105: the box stays dark while typing, with the blue border.
    function test_the_box_stays_dark_while_typing() {
        win.tagged.focusField()
        var field = part("searchField")
        tryCompare(field, "activeFocus", true)
        verify(Qt.colorEqual(field.background.color, Style.background))
        verify(Qt.colorEqual(field.background.border.color, Style.accent))
    }
}
