// SPDX-License-Identifier: GPL-3.0-only
//
// qml/ConfirmDialog.qml, qml/confirm.js and qml/DangerButton.qml, the one
// question before every delete, remove or clear (01 S140, D-01-CONFIRM): the
// title names the action, the text says what goes, the last line says
// "You can restore it from Tools › History." / "This can't be undone." (or the
// note), a red button named for the action and Cancel. Cancel has the focus;
// Enter and Esc cancel; only a click (or Space) on the red button goes ahead;
// one question at a time per window. The red button's colours come from Style.
//
// Moved from test/unit/test_confirm_dialog.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2); same steps, same expected values.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/confirm.js" as Confirm

TestCase {
    id: testCase
    name: "ConfirmDialog"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 700
            height: 500
            visible: true

            property int accepts: 0
            property int cancels: 0
            property var dlg: null
            property var second: null
            property var innerDlg: null
            property alias inner: _inner
            property alias danger: _danger
            property alias dangerOff: _dangerOff

            function ask(undoable, note) {
                dlg = Confirm.ask(_host, {
                    title: "Delete mode Combat?",
                    text: "12 bindings go with it.",
                    undoable: undoable,
                    note: note,
                    action: "Delete Mode",
                    onAccept: function() { _win.accepts++ },
                    onCancel: function() { _win.cancels++ }
                })
            }
            // A Window declared inside another object has a parent (Qt 6.7+): the
            // question must still open in it (the Device Mapping Editor is such a window).
            function askInner() {
                _inner.visible = true
                innerDlg = Confirm.ask(_inner, { title: "Inner?", action: "Remove" })
            }
            function askAgain() {
                second = Confirm.ask(_win, { title: "Again?", action: "Remove" })
            }

            Item {
                id: _host
                anchors.fill: parent
                Window {
                    id: _inner
                    width: 320
                    height: 240
                    visible: false
                }
            }

            DangerButton {
                id: _danger
                objectName: "danger"
                x: 10; y: 10; width: 160; height: 40
                text: "Clear History…"
                // The off-screen platform turns hover off by default.
                hoverEnabled: true
            }
            DangerButton {
                id: _dangerOff
                objectName: "dangerOff"
                x: 10; y: 60; width: 160; height: 40
                text: "Remove"
                enabled: false
            }
            Button {
                objectName: "elsewhere"
                x: 500; y: 450; width: 100; height: 30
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

    // The item with this objectName: in the window, or in the question that is
    // open (a Popup's items are children of the Popup, not of the window's
    // item tree), or the question itself.
    function find(name) {
        var found = findIn(name, win.contentItem)
        if (found)
            return found
        var dialog = win.dlg
        if (dialog && dialog.objectName === "confirmDialog") {
            if (name === "confirmDialog")
                return dialog
            return findIn(name, dialog.contentItem)
        }
        return null
    }

    function findIn(name, start) {
        if (!start)
            return null
        if (start.objectName === name)
            return start
        var kids = start.children
        for (var i = 0; i < kids.length; i++) {
            var found = findIn(name, kids[i])
            if (found)
                return found
        }
        return null
    }

    function textOf(name) {
        var item = find(name)
        return item === null ? "<missing>" : String(item.text)
    }

    function isOpen() {
        return win.dlg !== null && win.dlg.opened === true
    }

    function counts() {
        return win.accepts + "/" + win.cancels
    }

    function key(code) {
        keyClick(code)
        wait(100)
    }

    function click(name) {
        mouseClick(find(name))
        wait(100)
    }

    // The colour's rgb as "#rrggbb" (QColor.name(): no alpha).
    function rgb(c) {
        return String(Qt.rgba(c.r, c.g, c.b, 1))
    }

    function colour(item, prop) {
        if (item === null)
            return "<missing>"
        return rgb(item[prop])
    }

    function openQuestion(undoable, note) {
        win.ask(undoable, note)
        tryVerify(isOpen, 5000, "the question to open")
    }

    function test_confirm_question() {
        // Undoable: the History line; Cancel has the focus; Enter cancels.
        win.ask(true, "")
        tryVerify(isOpen, 5000, "the question to open")
        compare(isOpen(), true)
        compare(textOf("confirmTitle"), "Delete mode Combat?")
        compare(textOf("confirmText"), "12 bindings go with it.")
        compare(textOf("confirmLastLine"), "You can restore it from Tools › History.")
        compare(textOf("confirmAction"), "Delete Mode")
        compare(textOf("confirmCancel"), "Cancel")
        compare(find("confirmCancel").activeFocus, true)
        // One at a time per window: a second question there does nothing.
        win.askAgain()
        compare(win.second === null, true)
        key(Qt.Key_Return)
        // Enter cancels: onAccept never called.
        compare(counts(), "0/1")
        compare(find("confirmDialog") === null && !isOpen(), true)

        // Not undoable: the can't-be-undone line; Esc cancels.
        win.ask(false, "")
        tryVerify(isOpen, 5000, "the question to open")
        compare(textOf("confirmLastLine"), "This can't be undone.")
        key(Qt.Key_Escape)
        compare(counts(), "0/2")
        compare(!isOpen(), true)

        // A note replaces the last line; the keypad Enter on the red button
        // (Tab to it) still cancels.
        win.ask(true, "Your files stay as they are.")
        tryVerify(isOpen, 5000, "the question to open")
        compare(textOf("confirmLastLine"), "Your files stay as they are.")
        key(Qt.Key_Backtab)
        compare(find("confirmAction").activeFocus, true)
        key(Qt.Key_Enter)
        compare(counts(), "0/3")

        // A click on Cancel cancels.
        win.ask(true, "")
        tryVerify(isOpen, 5000, "the question to open")
        click("confirmCancel")
        compare(counts(), "0/4")

        // A click on the red button goes ahead, once.
        win.ask(true, "")
        tryVerify(isOpen, 5000, "the question to open")
        click("confirmAction")
        tryVerify(function() { return !isOpen() }, 5000, "the question to close")
        compare(counts(), "1/4")
        compare(!isOpen(), true)

        // Space on the red button goes ahead.
        win.ask(true, "")
        tryVerify(isOpen, 5000, "the question to open")
        key(Qt.Key_Backtab)
        key(Qt.Key_Space)
        compare(counts(), "2/4")

        win.askInner()
        tryVerify(function() { return win.innerDlg !== null && win.innerDlg.opened },
                  5000, "the inner question to open")
        compare(win.innerDlg !== null && win.innerDlg.opened
                && win.innerDlg.parent === win.inner.contentItem, true)
    }

    function test_danger_button_colours() {
        // DangerButton colours from Style: red, darker on hover, white text,
        // greyed when disabled.
        var danger = win.danger
        var fill = danger.background
        var label = danger.contentItem
        compare(colour(fill, "color") === rgb(Style.danger), true)
        compare(colour(label, "color") === rgb(Style.onColor), true)
        // Real mouse moves: away, then onto the button.
        mouseMove(win.contentItem, 300, 300)
        wait(100)
        mouseMove(danger, danger.width / 2, danger.height / 2)
        wait(100)
        compare(danger.hovered, true)
        compare(colour(fill, "color") === rgb(Style.dangerHover), true)
        mousePress(danger, danger.width / 2, danger.height / 2)
        tryVerify(function() { return colour(fill, "color") === rgb(Style.dangerPressed) },
                  1000, "the pressed colour")
        compare(colour(fill, "color") === rgb(Style.dangerPressed), true)
        mouseRelease(danger, danger.width / 2, danger.height / 2)
        var off = win.dangerOff
        compare(colour(off.contentItem, "color") === rgb(Style.fgDisabled), true)
        compare(colour(off.background, "color") !== rgb(Style.danger), true)
    }
}
