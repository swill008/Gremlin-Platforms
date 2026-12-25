// SPDX-License-Identifier: GPL-3.0-only
//
// View › Show Only a Mode in the Binding Flow Editor's menu bar and the view it keeps
// (D-16-MODE-DIM; the user, 2026-12-24: "lets add them all", "approved as recommended",
// questions 24 a, 25 a and 32 a): qml/FlowMenuBar.qml's submenu after Show Only the Picked
// Control holds All Modes first, then one checkable row per mode (chart_json's `modes`), the
// chosen one checked and no key; it is greyed, with "The profile has one mode.", while the
// profile has one mode. Its rows run the declared flowEditor.show.mode {mode} and
// flowEditor.show.allModes (qml/flow_actions.js), which call the editor's setModeFocus and keep
// the view; qml/flow_view_memory.js keeps the choice with the view and puts it back (a mode
// the profile lacks is refused, so All Modes stays). The FlowMenuBar is the real file, over a
// stand-in window (`_win`, the names the bar uses) and a stand-in FlowEditor. Fails on the code
// before D-16-MODE-DIM: there was no submenu, no such ids and no flow_view_memory.js.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Menus
import "../../../qml"
import "../../../qml/flow_actions.js" as FlowActions
import "../../../qml/flow_view_memory.js" as ViewMemory

TestCase {
    id: testCase
    name: "FlowModeMenu"
    when: windowShown
    width: 100
    height: 100

    // A stand-in FlowEditor's view reads and setters: setModeFocus refuses a mode the profile
    // lacks as Rust does ({error, code: not_found}); "" is All Modes.
    Component {
        id: editorComp
        QtObject {
            property var modes: ["Default", "Combat"]
            property string modeFocus: ""
            // Options › Switch the Map to the Control You Move reads it.
            property bool followPresses: false
            property bool fadeHighlights: true
            property string setupJson: "{\"filter\":\"all\"}"
            property bool running: false
            property bool canUndo: false
            property bool canRedo: false
            property string undoText: ""
            property string redoText: ""
            property string saveFlowReason: "Select boxes first."
            property string selectionJson: "{\"boxes\":[],\"leaders\":[]}"
            property var focusCalls: []
            // The Leader menu and Options › Leader Defaults read these (to-do 272).
            property bool leaderFormatHeld: false
            property string optionsJson: "{\"flow-editor-leader-weight\":15,\"flow-editor-leader-shape\":\"right-angle\"}"
            property var leaderCalls: []
            property var connectionMoveReason: function() { return "" }
            function setLeaderStyle(ids, style) { leaderCalls.push("style " + ids + " " + style); return "" }
            function deleteLeaders(ids) { leaderCalls.push("delete " + ids); return "" }
            function setOption(key, value) { leaderCalls.push("option " + key + " " + value); return "" }
            function resetLeaderDefaults() { leaderCalls.push("reset"); return "" }
            function setModeFocus(mode) {
                focusCalls.push(mode)
                if (mode !== "" && modes.indexOf(mode) < 0)
                    return JSON.stringify({ error: "No mode " + mode + ".", code: "not_found" })
                modeFocus = mode
                return ""
            }
            function setupFilter(filter, find) { setupJson = JSON.stringify({ filter: filter }); return "" }
            function setFadeHighlights(on) { fadeHighlights = on; return "" }
            function showControl(device, control, mode) { return "" }
            function setupSelect(row) { return "" }
            function showEverything() { return "" }
        }
    }

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 900
            height: 600
            visible: true

            property var editor: null
            property var calls: []
            property int kept: 0
            readonly property alias canvas: _canvas
            readonly property var setupSide: ({ open: true })
            readonly property var librarySide: ({ open: true })
            readonly property alias bar: _bar
            // The grid rows FlowMenuBar.qml's View menu reads of the window (D-16-NO-BANDS, 16 S59;
            // the real window's defaults).
            property bool gridOn: true
            property int gridSize: 8
            property bool snapOn: true
            property bool snapEntOn: true
            property bool guidesOn: true
            function pickedControl() { return null }
            function offeredKinds() { return { quick: [], groups: [] } }
            function keepView() { kept++ }
            function rememberShown(shown) {}
            // The window's act(): the declared action's run, as Commands.runOwn calls it.
            function act(id, args) {
                calls.push({ id: id, args: args })
                var list = FlowActions.list(_win)
                for (var i = 0; i < list.length; i++) {
                    if (list[i].id === "flowEditor." + id)
                        return list[i].run(args || {})
                }
                return undefined
            }

            // The FlowCanvas's chart (chart_json parsed): its `modes`, in Manage Modes' order.
            QtObject {
                id: _canvas
                property var chart: ({ modes: [{ mode: "Default", parent: "" }, { mode: "Combat", parent: "Default" }],
                                     leaders: [{ id: "c1", loose: false, from: { box: "a1", point: "single" }, to: { box: "a2" },
                                                 first: "right-angle", spines: [],
                                                 style: { weight: 15, color: "", outline: "solid", head_start: "none", head_end: "none" } }] })
                function leaderMid(id, segment) { return { x: 100, y: 50 } }
                function zoomStep(sign) {}
            }

            menuBar: FlowMenuBar { id: _bar }
        }
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase, { editor: createTemporaryObject(editorComp, testCase) })
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
    }

    function viewMenu() {
        for (var i = 0; i < win.bar.count; i++) {
            var m = win.bar.menuAt(i)
            if (m && m.objectName === "flowMenuView")
                return m
        }
        return null
    }

    // The View menu's row that opens the submenu, and the submenu.
    function modeRow() {
        var view = viewMenu()
        for (var i = 0; i < view.count; i++) {
            var item = view.itemAt(i)
            if (item && item.subMenu && item.subMenu.objectName === "flowMenuShowMode")
                return item
        }
        return null
    }

    function rowsOf(menu) {
        var out = []
        for (var i = 0; i < menu.count; i++)
            out.push(menu.itemAt(i))
        return out
    }

    function openView() {
        var view = viewMenu()
        view.open()
        tryVerify(function() { return view.opened })
        return view
    }

    function test_the_submenu_follows_show_only_the_picked_control() {
        var view = openView()
        var shown = view.describe()
        var at = shown.indexOf("Show Only the Picked Control")
        verify(at >= 0, shown)
        compare(shown[at + 1], "Show Only a Mode >")
        // View › Follow Presses is gone: the switch is Options › Switch the Map (G8).
        compare(shown[at + 2], "Fade Highlights")
        view.close()
    }

    function test_all_modes_comes_first_then_one_row_per_mode_with_no_key() {
        var sub = modeRow().subMenu
        var rows = rowsOf(sub)
        compare(rows.map(function(r) { return r.text }), ["All Modes", "Default", "Combat"])
        compare(rows.map(function(r) { return r.actionId }),
                ["flowEditor.show.allModes", "flowEditor.show.mode", "flowEditor.show.mode"])
        for (var i = 0; i < rows.length; i++) {
            verify(rows[i].checkable, rows[i].text)
            compare(rows[i].hint, "", rows[i].text)
        }
        // None chosen: All Modes is checked.
        compare(rows.map(function(r) { return r.checked }), [true, false, false])
        win.editor.modeFocus = "Combat"
        compare(rows.map(function(r) { return r.checked }), [false, false, true])
        // A mode added in Manage Modes gets its row.
        win.canvas.chart = { modes: [{ mode: "Default" }, { mode: "Combat" }, { mode: "Landing" }] }
        compare(rowsOf(sub).map(function(r) { return r.text }), ["All Modes", "Default", "Combat", "Landing"])
    }

    function test_a_row_runs_its_declared_action_and_keeps_the_view() {
        var rows = rowsOf(modeRow().subMenu)
        rows[2].triggered()
        compare(win.calls[0], { id: "show.mode", args: { mode: "Combat" } })
        compare(win.editor.focusCalls, ["Combat"])
        compare(win.editor.modeFocus, "Combat")
        compare(win.kept, 1)
        verify(rows[2].checked)
        rows[0].triggered()
        compare(win.calls[1].id, "show.allModes")
        compare(win.editor.focusCalls, ["Combat", ""])
        compare(win.editor.modeFocus, "")
        compare(win.kept, 2)
        verify(rows[0].checked && !rows[2].checked)
    }

    function test_the_two_ids_are_looking_and_say_why_with_one_mode() {
        var list = FlowActions.list(win)
        function spec(id) { return list.filter(function(a) { return a.id === id })[0] }
        var mode = spec("flowEditor.show.mode")
        var all = spec("flowEditor.show.allModes")
        compare(mode.args.map(function(a) { return [a.name, a.type, a.required] }), [["mode", "string", true]])
        // Allowed while the profile runs (13 S169, looking): no Undo step, no question.
        win.editor.running = true
        verify(mode.enabled({ mode: "Combat" }) && all.enabled({}))
        verify(!mode.undoable && !all.undoable && !mode.destructive && !all.destructive)
        verify(all.checked())
        win.editor.modeFocus = "Default"
        verify(!all.checked())
        // A mode the profile lacks is the editor's not_found, as is.
        compare(mode.run({ mode: "Nope" }), { error: "No mode Nope.", code: "not_found" })
        compare(win.editor.modeFocus, "Default")
        win.canvas.chart = { modes: [{ mode: "Default" }] }
        verify(!mode.enabled({ mode: "Default" }) && !all.enabled({}))
        compare(mode.reason({}), "The profile has one mode.")
        compare(all.reason({}), "The profile has one mode.")
    }

    function test_one_mode_greys_the_submenu_with_its_reason() {
        var row = modeRow()
        verify(row.subMenu.enabled)
        compare(row.subMenu.whyText, "")
        win.canvas.chart = { modes: [{ mode: "Default" }] }
        verify(!row.subMenu.enabled)
        compare(row.subMenu.whyText, "The profile has one mode.")
        // Greyed in the open View menu (not left out), and the pointer over it gets the reason.
        var view = openView()
        verify(row.visible && !row.enabled)
        var why = null
        var kids = view.contentItem.parent.children
        for (var i = 0; i < kids.length; i++) {
            if (kids[i].objectName === "flowMenuWhy")
                why = kids[i]
        }
        verify(why !== null)
        var p = why.mapFromItem(row, row.width / 2, row.height / 2)
        compare(why.tipAt(p.x, p.y), "The profile has one mode.")
        view.close()
        // Two modes again: it opens, and nothing is said over it.
        win.canvas.chart = { modes: [{ mode: "Default" }, { mode: "Combat" }] }
        view = openView()
        verify(row.enabled)
        p = why.mapFromItem(row, row.width / 2, row.height / 2)
        compare(why.tipAt(p.x, p.y), "")
        view.close()
    }

    // ---- the Leader menu (to-do 272, L5) and Options › Leader Defaults -------------

    function barMenu(name) {
        for (var i = 0; i < win.bar.count; i++) {
            var m = win.bar.menuAt(i)
            if (m && m.objectName === name)
                return m
        }
        return null
    }

    function openMenu(name) {
        var m = barMenu(name)
        m.open()
        tryVerify(function() { return m.opened })
        return m
    }

    function rowNamed(menu, text) {
        for (var i = 0; i < menu.count; i++) {
            var item = menu.itemAt(i)
            if (item && item.text === text)
                return item
        }
        return null
    }

    function test_the_leader_menu_sits_between_arrange_and_options() {
        var names = []
        for (var i = 0; i < win.bar.count; i++)
            names.push(win.bar.menuAt(i).objectName)
        compare(names, ["flowMenuFile", "flowMenuEdit", "flowMenuView", "flowMenuInsert", "flowMenuArrange",
                        "flowMenuLeader", "flowMenuOptions", "flowMenuHelp"])
    }

    function test_the_leader_menu_has_the_mapping_editors_rows_greyed_with_no_leader() {
        var m = openMenu("flowMenuLeader")
        compare(m.describe(), ["Leader", "Leader Color…", "Weight >", "Add Straight Spine", "Add Curved Spine",
                               "This Segment >", "All Segments >", "Clear All Spines", "Delete Spine",
                               "Delete Leader (Delete)", "Copy Format (Ctrl+Alt+C)", "Paste Format (Ctrl+Alt+V)",
                               "-", "Leader Ends", "Detach Output End", "Detach Input End", "-", "Outline >",
                               "Arrowheads >"])
        verify(!rowNamed(m, "Delete Leader").enabled)
        verify(!rowNamed(m, "Leader Color…").enabled)
        compare(rowNamed(m, "Delete Leader").actionId, "flowEditor.leader.delete")
        m.close()
    }

    function test_a_selected_leader_enables_its_rows_and_a_row_runs_the_declared_action() {
        win.editor.selectionJson = JSON.stringify({ boxes: [], leaders: ["c1"], spine: null, frames: [] })
        var m = openMenu("flowMenuLeader")
        verify(rowNamed(m, "Delete Leader").enabled)
        verify(rowNamed(m, "Detach Output End").enabled)
        verify(rowNamed(m, "Add Straight Spine").enabled)
        // No spine yet: nothing to clear or delete; no format held: nothing to paste.
        verify(!rowNamed(m, "Clear All Spines").enabled)
        verify(!rowNamed(m, "Delete Spine").enabled)
        verify(!rowNamed(m, "Paste Format").enabled)
        // Outline › Dashed: one leader.style call for the selected leader.
        var dashed = rowNamed(m, "Outline").subMenu.itemAt(1)
        compare(dashed.text, "Dashed")
        dashed.triggered()
        compare(win.editor.leaderCalls, ['style c1 {"outline":"dashed"}'])
        compare(win.calls[win.calls.length - 1], { id: "leader.style", args: { ids: "c1", outline: "dashed" } })
        m.close()
        // The profile runs: an attached leader's end can't detach or delete (16 S92).
        win.editor.running = true
        m = openMenu("flowMenuLeader")
        verify(!rowNamed(m, "Detach Output End").enabled)
        verify(!rowNamed(m, "Delete Leader").enabled)
        verify(rowNamed(m, "Leader Color…").enabled)
        m.close()
    }

    function test_options_has_leader_defaults_that_run_the_option_actions() {
        var m = barMenu("flowMenuOptions")
        var defaults = null
        for (var i = 0; i < m.count; i++) {
            var item = m.itemAt(i)
            if (item && item.subMenu && item.subMenu.objectName === "flowMenuLeaderDefaults")
                defaults = item.subMenu
        }
        verify(defaults !== null)
        compare(rowNamed(defaults, "Weight").subMenu.itemAt(2).text, "1.5")
        verify(rowNamed(defaults, "Weight").subMenu.itemAt(2).checked)
        verify(rowNamed(defaults, "Shape").subMenu.itemAt(0).checked)
        rowNamed(defaults, "Weight").subMenu.itemAt(3).triggered()
        rowNamed(defaults, "Reset Leader Defaults").triggered()
        compare(win.editor.leaderCalls, ["option flow-editor-leader-weight 20", "reset"])
    }

    // The canvas's right-click menu on a leader (L4, L10, L11, L14): Move Earlier and Later for an
    // attached one, then the Leader, Leader Ends and Line sections the menu bar's Leader menu has;
    // a box's menu offers Reconnect to This Box while a selected leader has a free end.
    Component {
        id: canvasMenuComp
        FlowCanvasMenu { }
    }

    // The menu's rows after Undo, Redo and their divider (LG17 78 a: every menu of the map starts
    // with them; tst_flow_canvas_menu.qml checks them).
    function _body(m) {
        var q = m.quick.slice()
        while (q.length && (q[0].actionId === "flowEditor.undo" || q[0].actionId === "flowEditor.redo"))
            q.shift()
        if (q.length && q[0].kind === "separator")
            q.shift()
        return q
    }

    function test_the_right_click_menu_on_a_leader_has_the_same_rows() {
        win.editor.selectionJson = JSON.stringify({ boxes: [], leaders: ["c1"], spine: null, frames: [] })
        win.editor.connectionMoveReason = function() { return "" }
        var canvas = { editor: win.editor, chart: win.canvas.chart, act: function(id, args) { win.calls.push({ id: id, args: args }) } }
        var menu = createTemporaryObject(canvasMenuComp, testCase, { canvas: canvas })
        var m = menu.modelFor({ kind: "leader", leader: "c1", x: 10, y: 20 })
        compare(_body(m).map(function(r) { return r.text }), ["Move Earlier", "Move Later"])
        compare(m.sections.map(function(s) { return s.title }), ["Leader", "Leader Ends", "Line"])
        compare(m.sections[0].items.map(function(r) { return r.text }),
                ["Leader Color…", "Weight", "Add Straight Spine", "Add Curved Spine", "This Segment", "All Segments",
                 "Clear All Spines", "Delete Spine", "Delete Leader", "Copy Format", "Paste Format"])
        var del = m.sections[0].items[8]
        del.run()
        compare(win.calls[win.calls.length - 1], { id: "leader.delete", args: { ids: "c1" } })
        // A loose leader is not a connection: no Move Earlier or Later.
        canvas = { editor: win.editor, act: canvas.act,
                   chart: { leaders: [{ id: "c9", loose: true, from: { box: "a1", point: "single" }, to: { x: 5, y: 5 }, spines: [], style: {} }] } }
        menu.canvas = canvas
        m = menu.modelFor({ kind: "leader", leader: "c9", x: 10, y: 20 })
        compare(_body(m).length, 0)
        // A box's menu while that loose leader is selected: Reconnect to This Box, its free input end.
        win.editor.selectionJson = JSON.stringify({ boxes: [], leaders: ["c9"], spine: null, frames: [] })
        var node = { box: { id: "a2", name: "Map", points: [] }, x: 300, y: 100 }
        var bm = menu.modelFor({ kind: "box", node: node, x: 300, y: 100 })
        var texts = bm.quick.map(function(r) { return r.text })
        verify(texts.indexOf("Reconnect to This Box") >= 0, texts.join("|"))
        bm.quick[texts.indexOf("Reconnect to This Box")].run()
        compare(win.calls[win.calls.length - 1], { id: "leader.reconnect", args: { id: "c9", end: "input", box: "a2" } })
    }

    // ---- the view kept (flow_view_memory.js) -----------------------------------

    function test_the_mode_choice_is_kept_with_the_view() {
        var ed = win.editor
        compare(ViewMemory.kept(ed, null).modeFocus, "")
        ed.setModeFocus("Combat")
        ed.followPresses = true
        var k = ViewMemory.kept(ed, { device: "dev", control: "button 3", mode: "" })
        // The map switching (16 S106) is a program option, not kept with the window's view.
        // Fails on the code before G7: the view kept followPresses.
        compare(k, { filter: "all", fadeHighlights: true, modeFocus: "Combat",
                     shown: { device: "dev", control: "button 3", mode: "" } })
    }

    function test_a_kept_mode_is_put_back_and_a_lost_one_is_all_modes() {
        var ed = createTemporaryObject(editorComp, testCase)
        var shown = ViewMemory.restore(ed, { filter: "bound", fadeHighlights: false,
                                             modeFocus: "Combat", shown: { device: "dev", control: "button 3" } })
        compare(ed.modeFocus, "Combat")
        compare(ed.fadeHighlights, false)
        compare(JSON.parse(ed.setupJson).filter, "bound")
        compare(shown, { device: "dev", control: "button 3" })
        // A mode the profile no longer has: refused, so the editor stays at All Modes.
        var other = createTemporaryObject(editorComp, testCase)
        compare(ViewMemory.restore(other, { modeFocus: "Gone" }), null)
        compare(other.focusCalls, ["Gone"])
        compare(other.modeFocus, "")
        // All Modes kept, or nothing kept: setModeFocus is not called at all.
        var fresh = createTemporaryObject(editorComp, testCase)
        ViewMemory.restore(fresh, { modeFocus: "" })
        ViewMemory.restore(fresh, null)
        compare(fresh.focusCalls, [])
    }
}
