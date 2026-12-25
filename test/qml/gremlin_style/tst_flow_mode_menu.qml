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
            property string selectionJson: "{\"boxes\":[],\"connections\":[]}"
            property var focusCalls: []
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
                property var chart: ({ modes: [{ mode: "Default", parent: "" }, { mode: "Combat", parent: "Default" }] })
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
