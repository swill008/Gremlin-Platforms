// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowLibraryPanel.qml, the Binding Flow Editor's Action Library panel (16 S154-S161, S171,
// S201, S205; contract B 3.7, 5.2), over a stand-in window with the `editor.libraryJson` the Rust
// backend gives and a stand-in of the program's ActionLibrary element. Plain actions shows a
// heading line (Map to, Axis and Hat, Logic and Timing, Other) before the first row under it, and
// the Find box says "Find an action or a flow...". The panel has Open Library, the Show and Level
// rows, four groups, an (i) on every row, the item menu from the program's rows, Delete that
// asks, and the foot line "(i): more in the Action Library.". Before stage 2 the panel had the
// Plain actions group only, with none of these.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/confirm.js" as Confirm

TestCase {
    id: testCase
    name: "FlowLibraryPanel"
    when: windowShown
    width: 100
    height: 100

    function _row(name, heading) {
        return { name: name, tag: name, heading: heading, what_it_does: "Does " + name + ". More.", enabled: true,
                 key: "plain:" + name, kind: "plain", fits: ["button"], first: "Does " + name + ".", levelTag: "" }
    }

    function _flow(name, key, origin, level) {
        return { name: name, tag: "", heading: "", what_it_does: name + ", described. More.", enabled: true,
                 key: key, kind: "flow", fits: ["button"], first: name + ", described.", levelTag: level,
                 origin: origin, description: name + ", described. More.", level: level.toLowerCase(),
                 boxes: 2, openEnds: 1, readOnly: origin === "builtIn" }
    }

    function _library(plainOpen, show, level) {
        return JSON.stringify({
            find: "", show: show || "all", level: level || "any",
            fits: { text: "Fits: any control", on: false }, control_input: "",
            groups: [
                { key: "plain", title: "Plain actions (5)", open: plainOpen, takesBoxes: false,
                  rows: [_row("Map to vJoy", "Map to"), _row("Map to Keyboard", "Map to"),
                         _row("Response Curve", "Axis and Hat"),
                         _row("Condition", "Logic and Timing"), _row("Macro", "Other")] },
                { key: "builtIn", title: "Built-in flows (1)", open: true, takesBoxes: false,
                  rows: [_flow("Toggle on press", "builtIn:0", "builtIn", "Simple")] },
                { key: "mine", title: "Mine (1)", open: true, takesBoxes: true,
                  rows: [_flow("My curve", "file:My curve.gflow", "mine", "Advanced")] },
                { key: "imported", title: "Imported (0)", open: true, takesBoxes: false, rows: [] }
            ]
        })
    }

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 400
            height: 900
            visible: true
            property var calls: []
            property alias panel: _panel
            property var editor: QtObject {
                property string libraryJson: ""
                property bool running: false
                property string saveFlowReason: ""
                property var viewCalls: []
                function libraryView(show, level) { viewCalls.push([show, level]); return "" }
            }
            property var dropped: []
            property var makeFlows: QtObject {
                property var files: QtObject { function importFiles(urls) { _win.dropped.push(urls) } }
            }
            function act(id, args) { calls.push({ id: id, args: args }); return "" }
            FlowLibraryPanel {
                id: _panel
                anchors.fill: parent
            }
        }
    }

    property var win: null
    // The panel's item menu of a flow of Mine: [text, actionId, enabled, reason].
    property var menuRows: []

    // What the program's Action Library element answers the panel (the stand-in holds no rule).
    function _answers() {
        return {
            duplicate: "{\"row\":\"My curve (copy)\",\"key\":\"file:My curve (copy).gflow\"}",
            deleteQuestion: "{\"title\":\"Delete My curve?\",\"text\":\"My curve will be deleted from Mine.\",\"warning\":\"This can't be undone.\",\"yes\":\"Delete\",\"no\":\"Cancel\"}",
            // A rename with no name: a flow of Mine may be renamed (bad_args, no name); a
            // built-in or a Plain action is refused with a sentence.
            rename: function(row, name) {
                if (name === "" && row.indexOf("builtIn:") === 0)
                    return "Built-in items are read-only."
                if (name === "" && row.indexOf("plain:") === 0)
                    return "A Plain action is part of the program, so it can't be changed."
                if (name === "")
                    return "{\"error\":\"A flow needs a name.\",\"code\":\"bad_args\"}"
                return ""
            },
            menuJson: function(row, place) {
                return JSON.stringify({ row: row, rows: testCase.menuRows.map(function(r) {
                    return { text: r[0], actionId: r[1], enabled: r[2], reason: r[3] }
                }) })
            }
        }
    }

    function init() {
        menuRows = [
            ["Use in Flow Editor", "flowEditor.flow.insert", true, ""],
            ["Duplicate to Mine", "flowEditor.library.duplicateToMine", true, ""],
            ["Rename...", "flowEditor.library.rename", true, ""],
            ["Edit Description...", "flowEditor.library.describe", true, ""],
            ["Export Flow...", "flowEditor.flow.export", true, ""],
            ["Show in Folder", "flowEditor.library.showInFolder", true, ""],
            ["Delete...", "flowEditor.library.delete", false, "The profile is running."]
        ]
        win = createTemporaryObject(harness, testCase)
        verify(win)
        win.panel.lib.answers = _answers()
        win.editor.libraryJson = _library(true)
        waitForRendering(win.contentItem)
    }

    // The item menu of `key` as the panel opens it (ActionLibraryItemMenu's model).
    function itemMenuOf(key) {
        verify(win.panel.openItemMenu(key, win.panel, 0, 0))
        var menu = win.panel.itemMenu
        var m = menu.modelFor(menu.shownMenu, menu.titleText)
        menu.close()
        return m
    }

    function texts() {
        var out = []
        var list = findChild(win.contentItem, "flowLibraryList")
        for (var i = 0; i < list.count; i++)
            out.push(list.model[i].kind + ":" + list.model[i].text)
        return out
    }

    // The list item of the line with this text.
    function lineItem(text) {
        var list = findChild(win.contentItem, "flowLibraryList")
        for (var i = 0; i < list.count; i++) {
            if (list.model[i].text === text) {
                list.positionViewAtIndex(i, ListView.Contain)
                waitForRendering(list)
                return list.itemAtIndex(i)
            }
        }
        return null
    }

    function acts(id) {
        return win.calls.filter(function(c) { return c.id === id })
    }

    function test_the_four_groups_come_in_order_with_plain_actions_under_headings() {
        compare(texts(), [
            "group:Plain actions (5)",
            "heading:Map to", "row:Map to vJoy", "row:Map to Keyboard",
            "heading:Axis and Hat", "row:Response Curve",
            "heading:Logic and Timing", "row:Condition",
            "heading:Other", "row:Macro",
            "group:Built-in flows (1)", "row:Toggle on press",
            "group:Mine (1)", "row:My curve",
            "group:Imported (0)"])
    }

    function test_a_closed_group_shows_only_its_heading() {
        win.editor.libraryJson = _library(false)
        compare(texts(), [
            "group:Plain actions (5)",
            "group:Built-in flows (1)", "row:Toggle on press",
            "group:Mine (1)", "row:My curve",
            "group:Imported (0)"])
    }

    function test_a_heading_is_not_a_row_and_picks_nothing() {
        var list = findChild(win.contentItem, "flowLibraryList")
        list.positionViewAtBeginning()
        // The heading line is a label only: no select call comes from clicking it.
        mouseClick(list, 40, 26 + 13)
        compare(acts("library.select").length, 0)
    }

    function test_find_placeholder_names_actions_and_flows() {
        compare(findChild(win.contentItem, "flowLibraryFind").placeholderText, "Find an action or a flow\u2026")
    }

    function test_open_library_is_a_button_that_runs_library_open() {
        var open = findChild(win.contentItem, "flowLibraryOpen")
        compare(open.text, "Open Library")
        mouseClick(open)
        compare(acts("library.open").length, 1)
        compare(acts("library.open")[0].args, {})
    }

    function test_show_and_level_rows_run_the_filter_and_show_the_choice() {
        win.editor.libraryJson = _library(true, "flows", "simple")
        compare(findChild(win.contentItem, "flowLibraryShow_flows").checked, true)
        compare(findChild(win.contentItem, "flowLibraryShow_all").checked, false)
        compare(findChild(win.contentItem, "flowLibraryLevel_simple").checked, true)
        mouseClick(findChild(win.contentItem, "flowLibraryShow_actions"))
        mouseClick(findChild(win.contentItem, "flowLibraryLevel_advanced"))
        var filters = acts("library.filter")
        compare(filters.length, 2)
        compare(filters[0].args, { show: "actions" })
        compare(filters[1].args, { level: "advanced" })
    }

    // G9: Show and Level share one row at the width the panel gives itself, with Fits under them.
    function test_show_and_level_share_one_row_at_the_default_width() {
        win.width = Math.ceil(win.panel.defaultWidth)
        waitForRendering(win.contentItem)
        var show = findChild(win.contentItem, "flowLibraryShowGroup")
        var level = findChild(win.contentItem, "flowLibraryLevelGroup")
        var fits = findChild(win.contentItem, "flowLibraryFits")
        var find = findChild(win.contentItem, "flowLibraryFind")
        compare(show.mapToItem(win.contentItem, 0, 0).y, level.mapToItem(win.contentItem, 0, 0).y)
        verify(level.mapToItem(win.contentItem, level.width, 0).x <= win.width)
        verify(fits.mapToItem(win.contentItem, 0, 0).y > level.mapToItem(win.contentItem, 0, 0).y)
        compare(fits.mapToItem(win.contentItem, fits.width, 0).x, find.mapToItem(win.contentItem, find.width, 0).x)
    }

    // G9: dragged narrower than the row, Level goes under Show and is fully visible.
    function test_level_wraps_under_show_when_the_panel_is_narrow() {
        win.width = Math.floor(win.panel.defaultWidth) - Math.round(win.panel.defaultWidth * 0.25)
        waitForRendering(win.contentItem)
        var show = findChild(win.contentItem, "flowLibraryShowGroup")
        var level = findChild(win.contentItem, "flowLibraryLevelGroup")
        verify(level.mapToItem(win.contentItem, 0, 0).y >= show.mapToItem(win.contentItem, 0, show.height).y)
        verify(level.mapToItem(win.contentItem, level.width, 0).x <= win.width)
        verify(level.mapToItem(win.contentItem, 0, 0).x >= 0)
    }

    // G8: the list's scroll bar has a strip of its own; the rows end before it.
    function test_the_rows_end_before_the_scroll_bar() {
        var list = findChild(win.contentItem, "flowLibraryList")
        var bar = findChild(win.contentItem, "flowLibraryScroll")
        verify(bar)
        var line = lineItem("Map to vJoy")
        verify(line)
        var rowRight = line.mapToItem(win.contentItem, line.width, 0).x
        var barLeft = bar.mapToItem(win.contentItem, 0, 0).x
        verify(rowRight <= barLeft, "row ends at " + rowRight + ", bar starts at " + barLeft)
        verify(bar.mapToItem(win.contentItem, bar.width, 0).x <= win.width)
    }

    function test_every_flow_row_has_an_info_button_that_opens_the_library_on_it() {
        var item = lineItem("My curve")
        verify(item)
        mouseClick(findChild(item, "libraryItemInfo"))
        compare(acts("library.open").length, 1)
        compare(acts("library.open")[0].args, { row: "file:My curve.gflow" })
        // A click on the row only selects (S161), and by its key (S124).
        mouseClick(item, 40, 10)
        compare(acts("library.select").length, 1)
        compare(acts("library.select")[0].args, { row: "file:My curve.gflow" })
        compare(acts("library.open").length, 1)
    }

    function test_select_row_takes_a_key_or_a_shown_name() {
        win.panel.selectRow("My curve")
        compare(win.panel.selectedRow, "file:My curve.gflow")
        win.panel.selectRow("builtIn:0")
        compare(win.panel.selectedRow, "builtIn:0")
        compare(win.panel.selectKey("plain:Macro"), true)
        compare(win.panel.selectedRow, "plain:Macro")
        compare(win.panel.selectKey("file:Nothing.gflow"), false)
    }

    function test_the_item_menu_is_the_programs_rows_each_running_its_declared_id() {
        var m = itemMenuOf("file:My curve.gflow")
        verify(m)
        compare(m.quick.map(function(r) { return r.text }), [
            "Use in Flow Editor", "Duplicate to Mine", "Rename...", "Edit Description...",
            "Export Flow...", "Show in Folder", "Delete..."])
        compare(win.panel.lib.calls[0], "menuJson file:My curve.gflow panel")
        m.quick[1].run()
        m.quick[0].run()
        m.quick[4].run()
        compare(win.calls.map(function(c) { return c.id }), ["library.duplicateToMine", "flow.insert", "flow.export"])
        compare(win.calls[0].args, { row: "file:My curve.gflow" })
        compare(win.calls[1].args, { item: "file:My curve.gflow" })
        compare(win.calls[2].args, { item: "file:My curve.gflow" })
        // Greyed while the profile runs, with its reason; the Delete row is the red one.
        compare(m.quick[6].enabled, false)
        compare(m.quick[6].tip, "The profile is running.")
        compare(m.quick[6].danger, true)
        compare(m.quick[6].shownOff, true)
        // A Plain action's row is inserted by its shown name.
        win.panel.selectKey("plain:Macro")
        testCase.menuRows = [["Use in Flow Editor", "flowEditor.flow.insert", true, ""]]
        itemMenuOf("plain:Macro").quick[0].run()
        compare(win.calls[3].args, { item: "Macro" })
    }

    function test_right_click_selects_and_opens_the_menu() {
        var item = lineItem("My curve")
        mouseClick(item, 40, 10, Qt.RightButton)
        compare(acts("library.select")[0].args, { row: "file:My curve.gflow" })
        compare(win.panel.lib.calls.indexOf("menuJson file:My curve.gflow panel") >= 0, true)
    }

    function test_the_menu_key_and_shift_f10_open_the_selected_rows_menu() {
        win.panel.selectKey("file:My curve.gflow")
        var list = findChild(win.contentItem, "flowLibraryList")
        list.forceActiveFocus()
        keyClick(Qt.Key_Menu)
        compare(win.panel.lib.calls.filter(function(c) { return c.indexOf("menuJson") === 0 }).length, 1)
        win.panel.itemMenu.close()
        wait(50)
        list.forceActiveFocus()
        win.panel.lib.calls = []
        keyClick(Qt.Key_F10, Qt.ShiftModifier)
        compare(win.panel.lib.calls.filter(function(c) { return c.indexOf("menuJson") === 0 }).length, 1)
    }

    function test_the_arrow_keys_move_the_selection_and_delete_asks_for_a_flow() {
        win.panel.selectKey("builtIn:0")
        var list = findChild(win.contentItem, "flowLibraryList")
        list.forceActiveFocus()
        keyClick(Qt.Key_Down)
        compare(acts("library.select").pop().args, { row: "file:My curve.gflow" })
        win.panel.selectKey("file:My curve.gflow")
        keyClick(Qt.Key_Delete)
        compare(acts("library.delete").length, 1)
        compare(acts("library.delete")[0].args, { row: "file:My curve.gflow" })
        // Delete on a Plain action asks nothing (the program refuses it when asked by id).
        win.panel.selectKey("plain:Macro")
        keyClick(Qt.Key_Delete)
        compare(acts("library.delete").length, 1)
    }

    function test_delete_asks_first_and_deletes_only_when_answered() {
        var mark = Confirm.seq()
        compare(win.panel.askDelete("My curve"), "")
        compare(Confirm.openSince(mark), "Delete My curve?")
        verify(win.panel.lib.calls.indexOf("deleteQuestion file:My curve.gflow") >= 0)
        compare(win.panel.lib.calls.filter(function(c) { return c.indexOf("deleteRow") === 0 }).length, 0)
        var root = win.contentItem
        while (root.parent)
            root = root.parent
        var dialog = findChild(root, "confirmDialog")
        verify(dialog)
        compare(findChild(dialog.contentItem, "confirmText").text, "My curve will be deleted from Mine.")
        compare(findChild(dialog.contentItem, "confirmLastLine").text, "This can't be undone.")
        // Answered Yes: the delete runs, once, and the list is asked for again.
        dialog.confirmed()
        compare(win.panel.lib.calls.filter(function(c) { return c.indexOf("deleteRow") === 0 }),
                ["deleteRow file:My curve.gflow"])
        compare(win.editor.viewCalls.length, 1)
    }

    function test_rename_types_over_the_row_and_a_refused_row_gives_the_programs_sentence() {
        compare(win.panel.rename("My curve"), "")
        compare(win.panel.renaming, "file:My curve.gflow")
        compare(win.panel.rename("Toggle on press"), "Built-in items are read-only.")
        compare(win.panel.rename("Macro"), "A Plain action is part of the program, so it can't be changed.")
        win.panel.renaming = ""
        compare(win.panel.rename("My curve", "My curve 2"), "")
        verify(win.panel.lib.calls.indexOf("rename My curve My curve 2") >= 0)
    }

    function test_duplicate_selects_the_copy_and_asks_the_list_again() {
        var text = win.panel.duplicateToMine("My curve")
        compare(JSON.parse(text).key, "file:My curve (copy).gflow")
        compare(win.editor.viewCalls.length, 1)
        compare(win.editor.viewCalls[0], ["", ""])
    }

    function test_edit_description_opens_no_box_here_and_the_foot_line_says_where_more_is() {
        compare(win.panel.describe("Toggle on press"), "Built-in items are read-only.")
        compare(win.panel.describe("My curve", "Longer text"), "")
        verify(win.panel.lib.calls.indexOf("describe My curve Longer text") >= 0)
        compare(findChild(win.contentItem, "flowLibraryFoot").text,
                "Drag a row onto the chart or onto a control's box. (i): more in the Action Library.")
    }

    function test_the_mine_heading_menu_has_save_as_flow_and_import_flow() {
        var rows = win.panel.mineMenuRows()
        compare(rows.length, 2)
        compare(rows[0].actionId, "flowEditor.flow.save")
        compare(rows[0].enabled, true)
        compare(rows[1].actionId, "flowEditor.flow.import")
        win.editor.saveFlowReason = "Select a box first."
        var off = win.panel.mineMenuRows()[0]
        compare(off.enabled, false)
        compare(off.tip, "Select a box first.")
        rows[1].run()
        compare(win.calls[win.calls.length - 1].id, "flow.import")
        var heading = lineItem("Mine (1)")
        verify(heading)
        mouseClick(heading, 40, 10, Qt.RightButton)
        compare(win.panel.mineMenu.opened, true)
    }

    function test_the_panel_has_the_gflow_drop_on_the_makeflows_files() {
        var drop = findChild(win.contentItem, "gflowDrop")
        verify(drop)
        compare(drop.host, win.makeFlows.files)
    }
}
