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

            SearchBox {
                id: _box
                objectName: "box"
                x: 10; y: 10; width: 400
                placeholder: "Search layers…"
                onAccepted: _win.accepts++
                onCleared: _win.clears++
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
}
