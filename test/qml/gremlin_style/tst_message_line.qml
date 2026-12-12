// SPDX-License-Identifier: GPL-3.0-only
//
// qml/MessageLine.qml, the shared message line (01 S142, D-01-MESSAGE-LINE):
// plain for done, red for failed, an Undo link only when given (a click runs it
// once), stays until the next show() / clear().
//
// Moved from test/unit/test_message_line.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2); same steps, same expected values. Any QML
// warning fails the test, as the Python one failed on engine warnings.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "MessageLine"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 600
            height: 200
            visible: true

            property int undos: 0
            property alias line: _line

            MessageLine {
                id: _line
                x: 0; y: 0; width: 600
            }
        }
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)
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

    function shown(name) {
        var item = find(name)
        return item !== null && item.visible && item.width > 0
    }

    function rgb(c) {
        return String(Qt.rgba(c.r, c.g, c.b, 1))
    }

    function colour(name) {
        return rgb(find(name).color)
    }

    function click(name) {
        mouseClick(find(name))
        wait(50)
    }

    function test_message_line() {
        var line = "messageLine"
        var _line = win.line
        compare(!shown(line), true)  // empty-hidden

        // Done: plain.
        _line.show("Renamed.")
        tryVerify(function() { return shown(line) }, 5000, "the message")
        compare(shown(line), true)
        compare(_line.text, "Renamed.")
        compare(_line.failed, false)
        compare(colour("messageText") === rgb(Style.fg), true)
        compare(!shown("messageUndo"), true)

        // Failed: the failed colour.
        _line.show("That didn't work.", true)
        tryVerify(function() { return _line.failed }, 5000, "the failed message")
        compare(_line.failed, true)
        compare(colour("messageText") === rgb(Style.dangerText), true)
        compare(!shown("messageUndo"), true)

        // Undo: shown only with undoText; a real click runs it once.
        _line.show("Deleted.", false, "", function() { win.undos++ })
        wait(50)
        compare(!shown("messageUndo"), true)
        _line.show("Deleted.", false, "Undo", function() { win.undos++ })
        tryVerify(function() { return shown("messageUndo") }, 5000, "the Undo button")
        compare(shown("messageUndo"), true)
        compare(_line.undoText, "Undo")
        click("messageUndo")
        click("messageUndo")
        compare(win.undos, 1)
        // The message stays after the click and with time passing.
        wait(300)
        compare(_line.text, "Deleted.")
        compare(shown(line), true)

        // The next show replaces it.
        _line.show("Copied.")
        tryVerify(function() { return _line.text === "Copied." }, 5000, "the next message")
        compare(_line.text, "Copied.")
        compare(!shown("messageUndo"), true)

        // clear() empties.
        _line.clear()
        tryVerify(function() { return !shown(line) }, 5000, "the cleared line")
        compare(_line.text, "")
        compare(_line.failed, false)
        compare(!shown(line), true)

        // The × clears too.
        _line.show("Saved.", true)
        tryVerify(function() { return shown("messageClose") }, 5000, "the close button")
        click("messageClose")
        compare(_line.text, "")
    }
}
