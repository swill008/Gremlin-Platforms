// SPDX-License-Identifier: GPL-3.0-only
//
// 01 S134 (D-01-LEAVE-TEXT): a text box being typed in is left by Esc or a
// press outside it, keeping what was typed; the C++ filter (H26,
// native/crates/ui/src/leave_text.cpp) is the one owner for every window. The
// runner (test/qml/runner) compiles that same file and installs the filter on
// the application, as the program does.
//
// Moved from test/unit/test_leave_text.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2): the 14 tests, the same windows, steps and
// expected values. Each test makes its own windows, so the original's order
// dependence (one run in a row) is gone; every step it needed is repeated.
import QtQuick
import QtQuick.Controls
import QtTest

TestCase {
    id: testCase
    name: "LeaveText"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: mainWindow
        Window {
            id: win
            width: 640; height: 480
            visible: true
            property string savedField: ""
            property string savedArea: ""
            property string savedSeenByButton: "-"
            property int buttonClicks: 0
            property int popupClicks: 0
            property bool renameCancelled: false
            property alias field: _field
            property alias area: _area
            property alias button: _button
            property alias rename: _rename
            property alias readonlyBox: _readonly
            property alias popup: _popup
            property alias popupButton: _popupButton

            // As EscapeCloses.qml: Esc closes the window.
            Shortcut { sequences: [StandardKey.Cancel]; onActivated: win.close() }

            TextField {
                id: _field
                x: 10; y: 10; width: 200; height: 30
                onEditingFinished: win.savedField = text
            }
            ScrollView {
                x: 10; y: 60; width: 200; height: 80
                TextArea {
                    id: _area
                    onActiveFocusChanged: if (!activeFocus) win.savedArea = text
                }
            }
            Button {
                id: _button
                x: 300; y: 10; width: 100; height: 30
                focusPolicy: Qt.NoFocus
                onClicked: { win.savedSeenByButton = win.savedField; win.buttonClicks++ }
            }
            TextField {
                id: _rename
                x: 10; y: 160; width: 200; height: 30
                text: "Original"
                Keys.onEscapePressed: (event) => {
                    text = "Original"; win.renameCancelled = true; event.accepted = true
                }
            }
            TextField {
                id: _readonly
                x: 10; y: 210; width: 200; height: 30
                readOnly: true; text: "fixed"
            }
            Popup {
                id: _popup
                x: 300; y: 200; width: 150; height: 80
                focus: false; modal: false; closePolicy: Popup.NoAutoClose
                Button {
                    id: _popupButton
                    anchors.fill: parent
                    focusPolicy: Qt.NoFocus
                    onClicked: win.popupClicks++
                }
            }
        }
    }

    Component {
        id: dialogWindow
        Window {
            id: win
            width: 640; height: 480
            visible: true
            property string saved: ""
            property int menuClicks: 0
            property alias dialog: _dialog
            property alias dialogField: _dialogField
            property alias menu: _menu
            property alias menuButton: _menuButton
            Dialog {
                id: _dialog
                x: 100; y: 100; width: 300; height: 200
                modal: true; closePolicy: Popup.NoAutoClose
                TextField {
                    id: _dialogField
                    x: 10; y: 10; width: 200; height: 30
                    onEditingFinished: win.saved = text
                }
            }
            // A popup stacked above the dialog, as the box's right-click menu.
            Popup {
                id: _menu
                x: 450; y: 300; width: 150; height: 80
                focus: false; modal: false; closePolicy: Popup.NoAutoClose
                Button {
                    id: _menuButton
                    anchors.fill: parent
                    focusPolicy: Qt.NoFocus
                    onClicked: win.menuClicks++
                }
            }
        }
    }

    Component {
        id: optedOutWindow
        Window {
            id: win
            width: 400; height: 300
            visible: true
            property bool leaveTextOnEscape: false
            property int escapes: 0
            property alias field: _field
            // As Module Setup: Esc does nothing (sticks send it).
            Shortcut { sequence: "Esc"; onActivated: win.escapes++ }
            TextField { id: _field; x: 10; y: 10; width: 200; height: 30 }
        }
    }

    function show(component) {
        var window = createTemporaryObject(component, testCase)
        verify(window !== null)
        window.requestActivate()
        tryVerify(function() { return window.active }, 5000)
        wait(50)
        return window
    }

    function click(window, x, y) {
        mouseClick(window.contentItem, x, y)
        wait(30)
    }

    function clickOn(item) {
        mouseClick(item)
        wait(30)
    }

    function pressEscape() {
        keyClick(Qt.Key_Escape)
        wait(30)
    }

    function typeInto(item, text) {
        item.forceActiveFocus()
        wait(30)
        for (var i = 0; i < text.length; i++)
            keyClick(text[i])
        wait(30)
    }

    function init() {
        failOnWarning(/.*/)
    }

    function test_press_on_blank_space_leaves_a_text_field() {
        var win = show(mainWindow)
        typeInto(win.field, "abc")
        compare(win.field.activeFocus, true)  // typed_focus
        click(win, 500, 400)
        compare(win.field.activeFocus, false)
        compare(win.savedField, "abc")
    }

    function test_press_on_blank_space_leaves_a_text_area() {
        var win = show(mainWindow)
        typeInto(win.area, "notes")
        click(win, 500, 400)
        compare(win.area.activeFocus, false)
        compare(win.savedArea, "notes")
    }

    function test_press_inside_the_box_keeps_it() {
        var win = show(mainWindow)
        typeInto(win.area, "x")
        clickOn(win.area)
        compare(win.area.activeFocus, true)
        click(win, 500, 400)
    }

    function test_press_on_another_control_leaves_and_the_control_acts() {
        var win = show(mainWindow)
        // Saved before the button acted; the button got its click.
        win.field.text = ""
        typeInto(win.field, "button")
        clickOn(win.button)
        compare(win.field.activeFocus, false)
        compare(win.buttonClicks, 1)
        compare(win.savedSeenByButton, "button")
    }

    function test_escape_leaves_the_box_and_keeps_the_text() {
        var win = show(mainWindow)
        win.field.text = ""
        typeInto(win.field, "esc")
        pressEscape()
        compare(win.field.activeFocus, false)
        compare(win.savedField, "esc")
        compare(win.visible, true)
    }

    function test_escape_still_cancels_where_the_box_cancels() {
        var win = show(mainWindow)
        typeInto(win.rename, " changed")
        pressEscape()
        compare(win.rename.text, "Original")
        compare(win.renameCancelled, true)
        compare(win.rename.activeFocus, false)
        compare(win.visible, true)
    }

    function test_escape_twice_where_escape_closes_the_window() {
        var win = show(mainWindow)
        // Where Esc closes the window: the first Esc leaves the box, the
        // second closes the window.
        typeInto(win.field, "q")
        pressEscape()
        compare(win.field.activeFocus, false)
        compare(win.visible, true)
        pressEscape()
        compare(win.visible, false)
    }

    function test_opted_out_window_escape_does_nothing() {
        var out = show(optedOutWindow)
        // The window's own Esc shortcut takes it; the box keeps the focus.
        typeInto(out.field, "name")
        pressEscape()
        compare(out.field.activeFocus, true)
        compare(out.escapes, 1)
        compare(out.visible, true)
    }

    function test_opted_out_window_press_away_still_leaves() {
        var out = show(optedOutWindow)
        typeInto(out.field, "name")
        pressEscape()
        click(out, 300, 250)
        compare(out.field.activeFocus, false)
    }

    function test_read_only_box_is_ignored() {
        var win = show(mainWindow)
        // A read-only box is not a box being typed in: a press elsewhere
        // leaves its focus alone.
        win.readonlyBox.forceActiveFocus()
        wait(30)
        click(win, 500, 400)
        compare(win.readonlyBox.activeFocus, true)
    }

    function test_press_on_an_open_popup_keeps_the_box() {
        var win = show(mainWindow)
        // A press on an open popup doesn't take the box's focus away, and the
        // popup's control still gets the click.
        win.popup.open()
        wait(100)
        typeInto(win.field, "p")
        clickOn(win.popupButton)
        compare(win.field.activeFocus, true)
        compare(win.popupClicks, 1)
        win.popup.close()
        wait(100)
    }

    function test_modal_dialog_press_on_its_blank_space_leaves_the_box() {
        var dwin = show(dialogWindow)
        dwin.dialog.open()
        wait(100)
        typeInto(dwin.dialogField, "in")
        click(dwin, 300, 260)
        compare(dwin.dialogField.activeFocus, false)
        compare(dwin.saved, "in")
    }

    function test_modal_dialog_press_on_the_dimmed_area_leaves_the_box() {
        var dwin = show(dialogWindow)
        dwin.dialog.open()
        wait(100)
        // The original ran this after the "in" step on the same box, so the
        // saved text was "inout".
        typeInto(dwin.dialogField, "in")
        click(dwin, 300, 260)
        typeInto(dwin.dialogField, "out")
        click(dwin, 20, 450)
        compare(dwin.dialogField.activeFocus, false)
        compare(dwin.saved, "inout")
    }

    function test_modal_dialog_press_on_a_popup_above_keeps_the_box() {
        var dwin = show(dialogWindow)
        dwin.dialog.open()
        wait(100)
        typeInto(dwin.dialogField, "in")
        click(dwin, 300, 260)
        typeInto(dwin.dialogField, "out")
        click(dwin, 20, 450)
        dwin.menu.open()
        wait(100)
        typeInto(dwin.dialogField, "m")
        clickOn(dwin.menuButton)
        compare(dwin.dialogField.activeFocus, true)
        compare(dwin.menuClicks, 1)
    }
}
