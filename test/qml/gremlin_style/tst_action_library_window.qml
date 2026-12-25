// SPDX-License-Identifier: GPL-3.0-only
//
// qml/WindowActionLibrary.qml, the Action Library window (16 S151-S175, S201, S210; 13 S179;
// contract B 3.6, 3.7, 4.1), over a stand-in of its Rust ActionLibrary that records every call
// (test/qml/stand_ins/Gremlin/Backend/ActionLibrary.qml). Each control runs its declared
// action, and the action calls the element: Find, Show, Level and Fits; a click, the arrows,
// a right-click, the Menu key, Shift+F10 and Delete on the list; Rename… and Edit Description…
// in place in the details; the buttons; selectRow, renameRow and describeRow for the docked
// panel and the main window. Before this there was no window.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtTest
import "../../../qml"
import "../../../qml/action_library_actions.js" as LibraryActions

TestCase {
    id: testCase
    name: "WindowActionLibrary"
    when: windowShown
    width: 100
    height: 100

    function row(key, name, origin, tag) {
        return { key: key, kind: origin === "" ? "plain" : "flow", name: name, tag: tag || "",
                 first: "Does " + name + ".", enabled: true, fits: ["button"], origin: origin }
    }

    readonly property string list: JSON.stringify({
        find: "", show: "all", level: "any", fits: "any", selected: "file:Toggle.gflow", running: false,
        groups: [
            { key: "plain", title: "Plain actions (2)", open: false, takesBoxes: false,
              rows: [row("plain:tempo", "Tempo", ""), row("plain:macro", "Macro", "")] },
            { key: "builtIn", title: "Built-in flows (1)", open: true, takesBoxes: false,
              rows: [row("builtIn:1", "Hold to repeat a key", "builtIn", "Simple")] },
            { key: "mine", title: "Mine (2)", open: true, takesBoxes: true,
              rows: [row("file:Toggle.gflow", "Toggle", "mine", "Advanced"),
                     row("file:Second.gflow", "Second", "mine", "Simple")] },
            { key: "imported", title: "Imported (0)", open: true, takesBoxes: false, rows: [] }
        ]
    })

    readonly property string details: JSON.stringify({
        key: "file:Toggle.gflow", kind: "flow", name: "Toggle",
        facts: "Mine · Advanced · fits a button · a flow of 1 box with 1 open end", lines: [],
        sections: [{ title: "What it does", text: "Toggles." }, { title: "How it flows", chart: true }],
        chart: { layout: { box: { w: 160, h: 56 } }, size: { w: 800, h: 56 },
                 boxes: [{ id: "b1", kind: "box", x: 624, y: 0,
                           box: { name: "Smart Toggle", line: "", points: [{ name: "out", label: "" }] } }],
                 connections: [], openEnds: [{ n: 1, to: "b1", x: 24, y: 0, badge: 1 }], notes: [] },
        plainBox: null,
        buttons: [{ actionId: "actionLibrary.duplicateToMine", text: "Duplicate to Mine", enabled: true, reason: "" }]
    })

    readonly property string question: JSON.stringify({
        title: "Delete Toggle?", text: "Toggle will be deleted from Mine.",
        warning: "This can't be undone.", yes: "Delete", no: "Cancel" })

    Component {
        id: window
        WindowActionLibrary {}
    }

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

    function all(item, name, out) {
        var list = out || []
        if (item.objectName === name)
            list.push(item)
        for (var i = 0; i < item.children.length; i++)
            all(item.children[i], name, list)
        return list
    }

    function open() {
        var win = createTemporaryObject(window, testCase, { visible: true, width: 1000, height: 700 })
        verify(win !== null)
        tryVerify(function() { return win.visible }, 2000)
        var lib = win.library
        lib.answers = { deleteQuestion: function(r) {
            return r.indexOf("file:") === 0 ? testCase.question
                : (r.indexOf("builtIn:") === 0 ? "Built-in items are read-only."
                   : "A Plain action is part of the program, so it can't be changed.") } }
        lib.selected = "file:Toggle.gflow"
        lib.listJson = list
        lib.detailsJson = details
        waitForRendering(win.contentItem)
        return win
    }

    function called(win, name) {
        return win.library.calls.filter(function(c) { return c.indexOf(name) === 0 })
    }

    function rowItem(win, name) {
        var rows = all(win.contentItem, "libraryItemRow").filter(function(r) { return r.visible && r.name === name })
        return rows.length ? rows[0] : null
    }

    function test_the_window_is_the_action_library_with_its_key() {
        var win = open()
        compare(win.title, "Action Library")
        compare(win.windowKey, "actionLibrary")
        verify(win.library.remember, "Show and Level are kept (01 S262)")
        compare(called(win, "startFits"), ["startFits "], "no editor open: Fits starts at any control (16 S155)")
        var find = named(win.contentItem, "actionLibraryFind")
        compare(find.placeholderText, "Find an action or a flow…")
        compare(find.text, "", "Find starts empty (16 S155)")
    }

    function test_the_declared_ids_are_the_windows_nine() {
        var ids = LibraryActions.list({}).map(function(a) { return a.id })
        compare(ids, ["actionLibrary.select", "actionLibrary.filter", "actionLibrary.duplicateToMine",
                      "actionLibrary.rename", "actionLibrary.describe", "actionLibrary.delete",
                      "actionLibrary.showInFolder", "actionLibrary.export", "actionLibrary.importFlow"])
        verify(ids.indexOf("actionLibrary.useInFlowEditor") < 0, "Use in Flow Editor lands at D2")
    }

    function test_find_show_level_and_fits_narrow_through_the_filter_action() {
        var win = open()
        var find = named(win.contentItem, "actionLibraryFind")
        find.forceActiveFocus()
        keyClick(Qt.Key_R)
        compare(called(win, "setFind"), ["setFind r"])
        mouseClick(named(win.contentItem, "actionLibraryShow:flows"))
        mouseClick(named(win.contentItem, "actionLibraryLevel:simple"))
        compare(called(win, "filter"), ["filter flows  ", "filter  simple "])
        verify(named(win.contentItem, "actionLibraryShow:all").checked, "Show follows the list's word")
        var fits = named(win.contentItem, "actionLibraryFits")
        compare(fits.currentText, "any control")
        fits.activated(2)
        compare(called(win, "filter")[2], "filter   axis")
    }

    function test_the_groups_and_their_rows() {
        var win = open()
        var groups = all(win.contentItem, "actionLibraryGroup").filter(function(g) { return g.visible })
        compare(groups.map(function(g) { return g.text }),
                ["\u25B8 Plain actions (2)", "\u25BE Built-in flows (1)", "\u25BE Mine (2)", "\u25BE Imported (0)"])
        verify(rowItem(win, "Tempo") === null, "Plain actions is closed")
        var toggle = rowItem(win, "Toggle")
        verify(toggle.selected)
        compare(toggle.tag, "Advanced")
        compare(toggle.selectActionId, "actionLibrary.select")
        compare(toggle.dragRow.key, "file:Toggle.gflow")
        compare(rowItem(win, "Hold to repeat a key").tag, "Simple")
        mouseClick(rowItem(win, "Second"))
        compare(called(win, "select"), ["select file:Second.gflow"])
        mouseClick(groups[0])
        compare(called(win, "toggleGroup"), ["toggleGroup plain"])
    }

    function test_a_long_name_is_cut_and_shown_in_full_on_hover() {
        var win = open()
        var l = JSON.parse(list)
        var long = "A very long name for a flow that keeps on going, and going, well past the end of the row, and then on and on through a second whole line of words, still going, never once stopping for breath, until it is far past any width"
        l.groups[2].rows[1].name = long
        win.library.listJson = JSON.stringify(l)
        waitForRendering(win.contentItem)
        var item = rowItem(win, long)
        verify(named(item, "libraryItemName").truncated, "cut with the ellipsis (16 S154)")
        compare(item.hoverText, long + "\nDoes Second.")
        verify(named(item, "libraryItemName").width <= item.width)
    }

    function test_the_keys_move_open_the_menu_and_ask_to_delete() {
        var win = open()
        win.library.answers.menuJson = JSON.stringify({ row: "file:Toggle.gflow", rows: [
            { text: "Duplicate to Mine", actionId: "actionLibrary.duplicateToMine", enabled: true, reason: "" },
            { text: "Delete…", actionId: "actionLibrary.delete", enabled: true, reason: "" }] })
        win.list.forceActiveFocus()
        keyClick(Qt.Key_Down)
        compare(called(win, "select"), ["select file:Second.gflow"])
        keyClick(Qt.Key_Menu)
        compare(called(win, "menuJson"), ["menuJson file:Toggle.gflow window"])
        tryVerify(function() { return win.itemMenu.opened })
        win.itemMenu.close()
        tryVerify(function() { return !win.itemMenu.opened })
        win.list.forceActiveFocus()
        keyClick(Qt.Key_F10, Qt.ShiftModifier)
        compare(called(win, "menuJson").length, 2)
        win.itemMenu.close()
        tryVerify(function() { return !win.itemMenu.opened })
        win.list.forceActiveFocus()
        keyClick(Qt.Key_Delete)
        compare(called(win, "deleteQuestion"), ["deleteQuestion file:Toggle.gflow"])
        var box = null
        tryVerify(function() { box = findChild(win.contentItem, "confirmDialog"); return box !== null })
        compare([box.titleText, box.bodyText, box.lastLine, box.actionText, box.cancelText],
                ["Delete Toggle?", "Toggle will be deleted from Mine.", "This can't be undone.", "Delete", "Cancel"])
        compare(called(win, "deleteRow"), [], "nothing is deleted before the answer")
        box.accept()
        tryVerify(function() { return called(win, "deleteRow").length === 1 })
        compare(called(win, "deleteRow"), ["deleteRow file:Toggle.gflow"])
    }

    function test_a_right_click_selects_the_row_and_opens_its_menu() {
        var win = open()
        win.library.answers.menuJson = JSON.stringify({ row: "file:Second.gflow", rows: [
            { text: "Show in Folder", actionId: "actionLibrary.showInFolder", enabled: true, reason: "" }] })
        mouseClick(rowItem(win, "Second"), 30, 10, Qt.RightButton)
        compare(called(win, "select")[0], "select file:Second.gflow")
        compare(called(win, "menuJson"), ["menuJson file:Second.gflow window"])
        tryVerify(function() { return win.itemMenu.opened })
        win.itemMenu.close()
    }

    function test_delete_on_a_builtin_row_asks_nothing() {
        var win = open()
        win.library.selected = "builtIn:1"
        var l = JSON.parse(list)
        l.selected = "builtIn:1"
        win.library.listJson = JSON.stringify(l)
        win.list.forceActiveFocus()
        keyClick(Qt.Key_Delete)
        compare(called(win, "deleteQuestion"), [])
    }

    function test_the_details_show_the_facts_sections_chart_and_buttons() {
        var win = open()
        compare(named(win.contentItem, "actionLibraryName").text, "Toggle")
        compare(named(win.contentItem, "actionLibraryFacts").text,
                "Mine · Advanced · fits a button · a flow of 1 box with 1 open end")
        var titles = all(win.contentItem, "actionLibrarySectionTitle").filter(function(t) { return t.visible })
        compare(titles.map(function(t) { return t.text }), ["How it flows"],
                "What it does of Mine is the description field")
        compare(named(win.contentItem, "actionLibraryDescription").text, "Toggles.")
        verify(named(win.contentItem, "libraryOpenEnd:1") !== null)
        named(win.contentItem, "actionLibraryButton:actionLibrary.duplicateToMine").clicked()
        compare(called(win, "duplicate"), ["duplicate file:Toggle.gflow"])
    }

    function test_rename_opens_the_rename_box_on_the_name_and_saves_on_enter() {
        var win = open()
        compare(win.act("rename", { row: "file:Toggle.gflow" }), undefined)
        var box = named(win.contentItem, "actionLibraryRename")
        tryVerify(function() { return box.open && box.activeFocus })
        compare(box.text, "Toggle")
        box.selectAll()
        keyClick(Qt.Key_N)
        keyClick(Qt.Key_Return)
        compare(called(win, "rename"), ["rename file:Toggle.gflow n"])
    }

    function test_a_builtin_is_refused_rename_with_the_rules_words() {
        var win = open()
        var r = win.act("rename", { row: "builtIn:1" })
        compare(r.reason, "Built-in items are read-only.")
        verify(!named(win.contentItem, "actionLibraryRename").open)
    }

    function test_describe_row_puts_the_cursor_in_the_description() {
        var win = open()
        compare(win.describeRow("file:Toggle.gflow"), "")
        compare(called(win, "select")[0], "select file:Toggle.gflow")
        var field = named(win.contentItem, "actionLibraryDescription")
        tryVerify(function() { return field.activeFocus })
        keyClick(Qt.Key_X)
        field.editingFinished()
        compare(called(win, "describe"), ["describe file:Toggle.gflow Toggles.x"])
    }

    // The window's top-left corner of an item, in the window's content item.
    function at(win, item) {
        return item.mapToItem(win.contentItem, 0, 0)
    }

    // G5 (picture G5-proposed-C2, questions 63 and 64 c): the details and How it flows on the
    // left, the list on the right at its own width. Find and Import Flow… share the right
    // column's first row, just under the title bar; Show and Level share one row; Fits is under
    // them at the column's full width; the list starts 20 (scaled) further down. On the old
    // code the list was on the left, Import Flow… had a band of its own above everything, and
    // Show and Level were on two rows.
    function test_the_details_are_left_of_the_list_and_the_filters_are_compact() {
        var win = open()
        var details = named(win.contentItem, "actionLibraryDetails")
        var column = named(win.contentItem, "actionLibraryListColumn")
        var list = named(win.contentItem, "actionLibraryList")
        var find = named(win.contentItem, "actionLibraryFind")
        var imp = named(win.contentItem, "actionLibraryImport")
        var show = named(win.contentItem, "actionLibraryShow:all")
        var level = named(win.contentItem, "actionLibraryLevel:any")
        var fits = named(win.contentItem, "actionLibraryFits")
        verify(at(win, details).x + details.width <= at(win, column).x, "details left of the list")
        verify(column.width < win.width / 2 + 100, "the list keeps its own width")
        verify(Math.abs((at(win, find).y + find.height / 2) - (at(win, imp).y + imp.height / 2)) < 2,
               "Find and Import Flow… are one row")
        verify(at(win, find).x + find.width <= at(win, imp).x, "Import Flow… at the right of Find")
        verify(at(win, find).y < Style.dp(20), "no empty band above Find")
        verify(Math.abs((at(win, show).y + show.height / 2) - (at(win, level).y + level.height / 2)) < 2,
               "Show and Level are one row")
        verify(at(win, level).x > at(win, show).x + show.width, "Level at the right of Show")
        verify(at(win, fits).y >= at(win, show).y + show.height, "Fits under Show and Level")
        verify(fits.width > column.width * 0.7, "Fits is at the column's full width")
        verify(at(win, list).y >= at(win, fits).y + fits.height + Style.libraryDetailsGap,
               "20 (scaled) more room above the list")
    }

    // G5: the details' text and the diagram are 1.3 times the old size, from Style's tokens, and
    // the diagram fills the details' width in its own shape; the section after the diagram has
    // 20 (scaled) more room above it. On the old code the text was 12 and 13 and the diagram
    // was never drawn larger than its own units.
    function test_the_details_text_and_the_diagram_are_larger() {
        var win = open()
        compare(Style.libraryDetailsText, Style.dp(12 * 1.3))
        compare(named(win.contentItem, "actionLibraryName").font.pixelSize, Style.libraryDetailsName)
        compare(named(win.contentItem, "actionLibrarySectionText").font.pixelSize, Style.libraryDetailsText)
        compare(named(win.contentItem, "actionLibrarySectionTitle").font.pixelSize, Style.libraryDetailsHeading)
        var charts = all(win.contentItem, "actionLibraryFlowChart").filter(function(c) { return c.visible && c.width > 0 })
        compare(charts.length, 1, "one visible chart, in the How it flows section")
        var chart = charts[0]
        verify(chart.fillWidth)
        var drawing = named(chart, "libraryFlowChartDrawing")
        verify(Math.abs(drawing.width - chart.width) < 2 || drawing.width >= chart.size.w * 2.9,
               "the drawing fills the chart's width")
        verify(drawing.width > Style.dp(300), "not a thin strip")
    }

    function test_the_section_after_the_diagram_has_more_room_above_it() {
        var win = open()
        win.library.detailsJson = JSON.stringify(Object.assign(JSON.parse(details), {
            sections: [{ title: "How it flows", chart: true }, { title: "Settings you'll want to change",
                                                                   text: "The threshold." }] }))
        waitForRendering(win.contentItem)
        var sections = all(win.contentItem, "actionLibrarySection")
        compare(sections.length, 2)
        compare(sections[0].Layout.topMargin, 0)
        compare(sections[1].Layout.topMargin, Style.libraryDetailsGap)
    }

    // G1.2 (question 67 a): the whole row starts the drag, not only the dots; a click still
    // selects. A press on the NAME is caught by the row's one MouseArea (the drag target is the
    // row's LibraryRowDrag), and a press and release without a move is a click. On the old code
    // the drag area covered the dots only, so a press on the name was a plain click area.
    function test_a_press_on_the_row_name_starts_the_drag_and_a_click_selects() {
        var win = open()
        var row = rowItem(win, "Hold to repeat a key")
        verify(row !== null)
        var name = findChild(row, "libraryItemName")
        var p = name.mapToItem(row, name.width / 2, name.height / 2)
        verify(p.x > row.width * 0.1, "the press is on the name, away from the dots")
        compare(row.area.width, row.width, "the area covers the whole row")
        var clicks = []
        row.clicked.connect(function() { clicks.push("clicked") })
        mousePress(row, p.x, p.y)
        verify(row.area.pressed, "the press on the name is the drag area's")
        verify(row.area.drag.target !== null, "a left press carries the drag target")
        compare(row.area.drag.target.objectName, "libraryRowDrag")
        mouseRelease(row, p.x, p.y)
        mousePress(row, p.x, p.y, Qt.RightButton)
        compare(row.area.drag.target, null, "a right press starts no drag")
        mouseRelease(row, p.x, p.y, Qt.RightButton)
        clicks = []
        mousePress(row, p.x, p.y)
        mouseRelease(row, p.x, p.y)
        compare(clicks, ["clicked"], "a click still selects")
        // A greyed row (its list row not enabled) starts no drag, even while pressed.
        var l = JSON.parse(list)
        l.groups[1].rows[0].enabled = false
        win.library.listJson = JSON.stringify(l)
        waitForRendering(win.contentItem)
        row = rowItem(win, "Hold to repeat a key")
        verify(row !== null && !row.canDrag)
        mousePress(row, p.x, p.y)
        compare(row.area.drag.target, null, "a greyed row starts no drag")
        mouseRelease(row, p.x, p.y)
    }

    function test_import_flow_with_a_path_imports_through_c_s_file_boxes() {
        var win = open()
        var button = named(win.contentItem, "actionLibraryImport")
        compare([button.text, button.actionId], ["Import Flow…", "actionLibrary.importFlow"])
        var drop = findChild(win.contentItem, "gflowDrop")
        verify(drop !== null, "C's GflowDrop is placed in the window (16 S187)")
        verify(drop.host === win.files)
        win.library.answers.importFlows = JSON.stringify({
            added: [{ key: "file:Toggle (2).gflow", name: "Toggle (2)" }], refused: [], message: "" })
        compare(win.act("importFlow", { path: "E:\\in\\Toggle.gflow" }).added, ["Toggle (2)"])
        compare(called(win, "importFlows"), ["importFlows [\"E:\\\\in\\\\Toggle.gflow\"]"])
        win.library.answers.importFlows = JSON.stringify({
            added: [], refused: ["x.zip: Only .gflow files can be added here."], message: "" })
        compare(win.act("importFlow", { path: "E:\\x.zip" }).reason, "x.zip: Only .gflow files can be added here.")
    }

    function test_export_with_a_path_writes_the_flow_and_a_plain_action_is_refused() {
        var win = open()
        win.library.answers.menuJson = function(row) {
            return JSON.stringify({ row: row === "Tempo" ? "plain:tempo" : "file:Toggle.gflow", rows: [] }) }
        win.library.answers.exportFlow = JSON.stringify({ path: "E:\\out\\Toggle.gflow" })
        compare(win.act("export", { row: "Toggle", path: "E:\\out\\Toggle.gflow" }).path, "E:\\out\\Toggle.gflow")
        compare(called(win, "exportFlow"), ["exportFlow file:Toggle.gflow E:\\out\\Toggle.gflow"])
        compare(win.act("export", { row: "Tempo", path: "E:\\t.gflow" }).reason, "Only a flow can be exported.")
        compare(called(win, "exportFlow").length, 1)
        win.library.answers.menuJson = JSON.stringify({ error: "Nothing in the Action Library is called Nope.", code: "not_found" })
        compare(win.act("export", { row: "Nope", path: "E:\\n.gflow" }).code, "not_found")
    }

    function test_select_row_selects_through_the_action() {
        var win = open()
        compare(win.selectRow("Second"), "")
        compare(called(win, "select"), ["select Second"])
        win.library.answers.select = JSON.stringify({ error: "Nothing in the Action Library is called Nope.", code: "not_found" })
        compare(win.selectRow("Nope").code, "not_found")
    }
}
