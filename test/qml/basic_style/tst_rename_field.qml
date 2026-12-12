// SPDX-License-Identifier: GPL-3.0-only
//
// 01 S135 (D-01-ONE-RENAME): the one inline Rename box, qml/RenameField.qml.
//
// Opens focused with the whole name selected; Enter or leaving it (a click
// away, 01 S134) saves once; Esc cancels; an empty or unchanged name isn't
// saved; ended() follows every edit with open already false.
//
// Real QML off-screen with the program's real leave-text filter (01 S134,
// installed by the runner) and real Qt key/mouse events. Moved from
// test/unit/test_rename_field.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2): the 12 tests, same steps and values. The
// original ran one story and each test read its part; here each test replays
// the story from the start up to its own step (play()), on a fresh window, so
// no test depends on another having run.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "RenameField"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        Window {
            id: win
            width: 640; height: 480
            visible: true
            property var saves: []
            property int ends: 0
            property bool openAtEnd: true
            property int closes: 0
            property alias rename: _rename

            // As EscapeCloses.qml: Esc closes the window.
            Shortcut { sequences: [StandardKey.Cancel]; onActivated: win.closes++ }

            Label {
                objectName: "label"; x: 10; y: 10
                text: _rename.name; visible: !_rename.open
            }
            RenameField {
                id: _rename
                objectName: "rename"
                x: 10; y: 10; width: 300; height: 30
                name: "Original"
                onRenamed: (newName) => {
                    var s = win.saves.slice(); s.push(newName); win.saves = s
                    name = newName
                }
                onEnded: { win.ends++; win.openAtEnd = open }
            }
            Button {
                objectName: "button"; x: 400; y: 10; width: 100; height: 30
                focusPolicy: Qt.NoFocus
            }
        }
    }

    function init() {
        failOnWarning(/.*/)
    }

    // "(saves, ends, open, visible)" as one string: "Alpha,Beta|2|false|false".
    function stateOf(win) {
        var field = win.rename
        return win.saves.join(",") + "|" + win.ends + "|" + field.open + "|" + field.visible
    }

    function spin() { wait(30) }

    function start(field) {
        field.start()
        spin()
    }

    function typeText(text) {
        for (var i = 0; i < text.length; i++)
            keyClick(text[i])
        spin()
    }

    function key(code) {
        keyClick(code)
        spin()
    }

    function click(win, x, y) {
        mouseClick(win.contentItem, x, y)
        spin()
    }

    // The story of the Python test, up to and including the step `until`
    // (recorded results by name; the step's values are what the test checks).
    function play(until) {
        var win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active }, 5000)
        wait(50)
        var field = win.rename
        var r = { win: win }
        function rec(name, value) {
            r[name] = value
            return name === until
        }
        var blank = { x: 500, y: 400 }

        // Closed to start with.
        if (rec("closed_at_start", field.open + "," + field.visible)) return r

        // Opens focused with the whole name selected.
        start(field)
        if (rec("opened", [field.open, field.visible, field.activeFocus,
                           field.selectedText, field.text].join("|"))) return r
        // Typing replaces it; Enter saves once.
        typeText("Alpha")
        if (rec("typed", field.text)) return r
        key(Qt.Key_Return)
        rec("enter", stateOf(win))
        if (rec("enter_open_at_end", win.openAtEnd)) return r
        click(win, blank.x, blank.y)
        if (rec("enter_then_click", stateOf(win))) return r

        // Reopen: a click away saves once; a second click saves nothing more.
        start(field)
        if (rec("reopened", field.activeFocus + "|" + field.selectedText)) return r
        typeText("Beta")
        click(win, blank.x, blank.y)
        if (rec("click_away", stateOf(win))) return r
        click(win, blank.x, blank.y)
        if (rec("click_away_twice", stateOf(win))) return r

        // A click on another control saves once too.
        start(field)
        typeText("Gamma")
        click(win, 450, 25)
        if (rec("click_button", stateOf(win))) return r

        // Esc cancels: nothing saved, even after the focus loss; the window's
        // Esc shortcut doesn't run.
        start(field)
        typeText("Nope")
        key(Qt.Key_Escape)
        rec("escape", stateOf(win))
        rec("escape_closes", win.closes)
        rec("escape_open_at_end", win.openAtEnd)
        rec("escape_name", field.name)
        click(win, blank.x, blank.y)
        if (rec("escape_then_click", stateOf(win))) return r

        // Empty isn't saved.
        start(field)
        key(Qt.Key_Backspace)
        rec("empty_text", field.text)
        key(Qt.Key_Return)
        rec("empty", stateOf(win))
        if (rec("empty_name", field.name)) return r

        // Spaces only count as empty; unchanged isn't saved.
        start(field)
        typeText("   ")
        key(Qt.Key_Return)
        start(field)
        key(Qt.Key_Return)
        if (rec("blank_and_unchanged", stateOf(win))) return r

        // Trimmed before it is saved.
        start(field)
        typeText("  Delta  ")
        key(Qt.Key_Return)
        if (rec("trimmed", stateOf(win))) return r

        // The owner closing it mid-edit cancels.
        start(field)
        typeText("Epsilon")
        field.open = false
        spin()
        rec("owner_close", stateOf(win))
        return r
    }

    function test_closed_until_opened() {
        compare(play("closed_at_start").closed_at_start, "false,false")
    }

    function test_opens_focused_with_the_whole_name_selected() {
        compare(play("opened").opened, "true|true|true|Original|Original")
    }

    function test_typing_replaces_the_name() {
        compare(play("typed").typed, "Alpha")
    }

    function test_enter_saves_once_and_ends() {
        var r = play("enter_then_click")
        compare(r.enter, "Alpha|1|false|false")
        compare(String(r.enter_open_at_end), "false")
        compare(r.enter_then_click, "Alpha|1|false|false")
    }

    function test_reopen_selects_the_new_name() {
        compare(play("reopened").reopened, "true|Alpha")
    }

    function test_click_away_saves_once() {
        var r = play("click_away_twice")
        compare(r.click_away, "Alpha,Beta|2|false|false")
        compare(r.click_away_twice, "Alpha,Beta|2|false|false")
    }

    function test_click_on_another_control_saves_once() {
        compare(play("click_button").click_button, "Alpha,Beta,Gamma|3|false|false")
    }

    function test_escape_cancels_and_the_focus_loss_saves_nothing() {
        var r = play("escape_then_click")
        compare(r.escape, "Alpha,Beta,Gamma|4|false|false")
        compare(String(r.escape_open_at_end), "false")
        compare(r.escape_name, "Gamma")
        compare(String(r.escape_closes), "0")
        compare(r.escape_then_click, r.escape)
    }

    function test_empty_name_is_not_saved() {
        var r = play("empty_name")
        compare(r.empty_text, "")
        compare(r.empty, "Alpha,Beta,Gamma|5|false|false")
        compare(r.empty_name, "Gamma")
    }

    function test_blank_or_unchanged_name_is_not_saved() {
        compare(play("blank_and_unchanged").blank_and_unchanged,
                "Alpha,Beta,Gamma|7|false|false")
    }

    function test_saved_name_is_trimmed() {
        compare(play("trimmed").trimmed, "Alpha,Beta,Gamma,Delta|8|false|false")
    }

    function test_owner_closing_mid_edit_cancels() {
        compare(play("owner_close").owner_close, "Alpha,Beta,Gamma,Delta|9|false|false")
    }
}
