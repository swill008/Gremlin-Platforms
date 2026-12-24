// SPDX-License-Identifier: GPL-3.0-only
//
// qml/ConvertFilesWindow.qml (Update your files for the Binding Flow Editor), over a stand-in of
// its Rust ConvertFiles. Picture 12 legend 3: under the zip the window says what comes next,
// "Convert and check every file (...)" with its two grey lines (picture compare 2026-12-24,
// fault 13: missing). Picture 13: after converting the report heads the window, and the intro's
// "nothing changes until you choose Save Zip and Convert" is gone (N8: it stayed at the top).
import QtQuick
import QtQuick.Controls
import QtTest
import "../../../qml"

TestCase {
    id: testCase
    name: "ConvertFilesWindow"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: window
        ConvertFilesWindow {}
    }

    // The item called `name` anywhere under `item`.
    function named(item, name) {
        if (item.objectName === name)
            return item
        for (var i = 0; i < item.children.length; i++) {
            var f = named(item.children[i], name)
            if (f)
                return f
        }
        return null
    }

    function shown(win, name) {
        var item = named(win.contentItem, name)
        verify(item !== null, name + " is in the window")
        return item
    }

    function open(props) {
        var p = props || {}
        p.visible = true
        var win = createTemporaryObject(window, testCase, p)
        verify(win !== null)
        tryVerify(function() { return win.visible }, 2000)
        return win
    }

    function report(win) {
        win._files.reportJson = JSON.stringify({
            ok: true, summary: "All 1 files were converted and checked.",
            zip_text: "The originals are saved in E:\\home\\Documents\\x.zip (2 KB).",
            rows: [ { ok: true, shown: "old one.xml",
                      text: "same controls, actions and outputs", notes: [] } ] })
        win._files.phase = "report"
        win._files.changed()
    }

    function test_the_list_says_each_file_is_converted_and_checked() {
        var win = open()
        var step = shown(win, "convertCheckStep")
        verify(step.visible)
        compare(step.text, "Convert and check every file (each one is opened again and "
                           + "compared with the original).")
        var history = shown(win, "convertHistoryNote")
        verify(history.visible)
        compare(history.text, "History keeps its entries as they are; an old entry is "
                              + "converted when you restore it.")
        var elsewhere = shown(win, "convertElsewhereNote")
        verify(elsewhere.visible)
        compare(elsewhere.text, "A file elsewhere (a device file on your desktop) is converted "
                                + "when you open it, the same way.")
        verify(shown(win, "convertIntro").visible, "the intro heads the list")
    }

    function test_the_window_for_one_opened_file_leaves_out_the_elsewhere_line() {
        var win = open({ onlyFile: "E:\\Desktop\\pack.zip" })
        verify(shown(win, "convertCheckStep").visible)
        verify(shown(win, "convertHistoryNote").visible)
        verify(!shown(win, "convertElsewhereNote").visible)
    }

    function test_after_converting_the_intro_and_the_next_step_are_gone() {
        var win = open()
        report(win)
        verify(shown(win, "convertSummary").visible, "the report heads the window")
        verify(!shown(win, "convertIntro").visible,
               "'nothing changes until you choose Save Zip and Convert' is gone")
        verify(!shown(win, "convertCheckStep").visible)
        verify(!shown(win, "convertHistoryNote").visible)
    }

    function test_while_converting_the_intro_is_gone_and_the_progress_shows() {
        var win = open()
        win._files.progressText = "Converting old one.xml"
        win._files.phase = "converting"
        verify(!shown(win, "convertIntro").visible)
        verify(!shown(win, "convertCheckStep").visible)
        verify(shown(win, "convertProgress").visible)
    }

    // 16 S294, 13 S61: program.exit asks each window busyReason(), which discard: true doesn't
    // override. This one gives its words only while it can't close (it converts), so the quit
    // says busy instead of ending the run; it has no unsaved work. Fails on the old code: the
    // window had no busyReason() (its hasUnsavedWork() made the words "Unsaved changes in ...",
    // and discard: true ended the program mid-run).
    function test_it_tells_program_exit_it_is_busy_only_while_it_converts() {
        var win = open()
        compare(win.busyReason(), "", "the list can close")
        win._files.phase = "converting"
        win._files.canClose = false
        compare(win.busyReason(), "The files are being converted.")
        verify(win.hasUnsavedWork === undefined, "busy is not unsaved work")
        win._files.phase = "report"
        win._files.canClose = true
        compare(win.busyReason(), "", "the report can close")
    }

    // The three step 3 texts come from the model (the Rust ConvertFiles), not from this window.
    function test_the_step_texts_are_the_models() {
        var win = open()
        win._files.checkStepText = "step A"
        win._files.historyNote = "note B"
        win._files.elsewhereNote = "note C"
        compare(shown(win, "convertCheckStep").text, "step A")
        compare(shown(win, "convertHistoryNote").text, "note B")
        compare(shown(win, "convertElsewhereNote").text, "note C")
        win._files.elsewhereNote = ""
        verify(!shown(win, "convertElsewhereNote").visible, "the model leaves it out")
    }

    // 16 S277, D-16-CONVWIN-HEIGHT: the window's height follows its content, in the list, the
    // converting and the report states. Fails on the old code: the window was a fixed 640 high
    // (scaled) with its content in the top half.
    function test_the_height_follows_the_content() {
        var win = open()
        var column = named(win.contentItem, "convertIntro").parent
        function check(state) {
            var wanted = column.implicitHeight + 2 * 16
            var cap = Style.fitHeight(Style.dp(900), win.screen)
            verify(win.height >= Math.min(wanted, cap) - 4, state + ": height " + win.height
                   + " cuts the content " + wanted + " (screen cap " + cap + ")")
            verify(win.height <= wanted + 40, state + ": height " + win.height
                   + " is not more than the content " + wanted + " plus margins")
        }
        check("list")
        win._files.phase = "converting"
        win._files.canClose = false
        win._files.changed()
        check("converting")
        win._files.canClose = true
        report(win)
        check("report")
    }

    // Fix round finding: y was set once from the first height, so a taller report left the window
    // off-centre or past the screen's bottom. Fails on the old code (y never changed with height).
    function test_the_window_stays_centred_and_on_screen_as_its_height_changes() {
        var win = open()
        var top = win.screen.virtualY
        var room = win.screen.desktopAvailableHeight
        win.centreY = top + room / 2
        function check(state) {
            tryVerify(function() { return win.y >= top }, 1000, state + ": not above the screen")
            verify(win.y + win.height <= top + room + 1, state + ": bottom " + (win.y + win.height)
                   + " is past the screen edge " + (top + room))
            var middle = win.y + win.height / 2
            verify(Math.abs(middle - (top + room / 2)) <= 1 || win.y === top
                   || win.y + win.height === top + room, state + ": centred (middle " + middle + ")")
        }
        check("list")
        win._files.phase = "converting"
        win._files.canClose = false
        win._files.changed()
        check("converting")
        win._files.canClose = true
        report(win)
        check("report")
        win.centreY = top + room - 10  // a main window low on the screen: clamped, not off it
        check("low main window")
    }
}
