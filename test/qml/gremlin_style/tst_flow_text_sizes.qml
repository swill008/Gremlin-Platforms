// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only
//
// The Binding Flow Editor's box text: centred top to bottom (question 70 a) and drawn at
// Options › Text Size's sizes (G10, questions 71 and 72 a), through the real qml/FlowCanvas.qml,
// FlowItems.qml and FlowBox.qml over a stand-in for the window's FlowEditor (as
// tst_flow_box_text.qml does); and the Options menu (the user: "these should be in a new menu for
// options, so we have a place to put them."), the real qml/FlowMenuBar.qml over a stand-in window
// and FlowEditor (as tst_flow_mode_menu.qml does). Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/flow_actions.js" as FlowActions

TestCase {
    id: testCase
    name: "FlowTextSizes"
    when: windowShown
    width: 100
    height: 100

    function part(text, key) {
        return key ? { text: text, key: key } : { text: text }
    }

    // A control box s1 with three value lines (Rust's h at the default sizes, 104) and a Map to
    // vJoy box b2 with its one settings line; `text` is the chart's layout.text (or none). The
    // boxes are 240 wide, so each line fits one row (16 S371: a longer one wraps).
    function chart(text, boxW) {
        var layout = { box: { w: boxW || 240, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } }
        if (text)
            layout.text = text
        return JSON.stringify({
            layout: layout,
            bounds: { x: 0, y: 0, w: 1200, h: 460 },
            modes: [{ mode: "Default", parent: "" }],
            bindings: [{ mode: 0, tag: "", start: "s1", n: 0, placed: false,
                         control: { device: "dev", device_name: "T.16000M", control: "axis 1",
                                    label: "X Axis", treat_as: "Axis as Button", h: 104,
                                    lines: [[part("Treat as ", ""), part("Button", "treat_as")],
                                            [part("Activate between ", ""), part("0.20", "between_low"),
                                             part(" to ", ""), part("0.80", "between_high")],
                                            [part("gear", "note")]] },
                         place: { x: 24, y: 40 } }],
            central: [],
            boxes: [
                { id: "b2", kind: "map-to-vjoy", name: "Map to vJoy", line: "vJoy 2 · X Axis", mode: 0,
                  place: { x: 624, y: 60 }, placed: true, keeps_running_while_paused: false, points: [] }
            ],
            leaders: []
        })
    }

    Component {
        id: canvasHarness
        ApplicationWindow {
            id: _cwin
            width: 1300
            height: 500
            visible: true

            property alias ed: _ed

            QtObject {
                id: _ed
                property string chartJson: ""
                property string selectionJson: "{\"boxes\":[],\"leaders\":[]}"
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: ""
                property string statusJson: ""
                property int zoomPercent: 100
                property bool running: false
                property bool paused: false
                signal found()
                function checkConnection(from, point, to) { return "" }
                function checkInsert(name, onto) { return "" }
                function insertMenu(box, point) { return "{\"quick\":[],\"groups\":[]}" }
                function pressFound(device, control) {}
                // 16 S371 (L24 a): what the canvas told of the rows wrapped lines need.
                property var told: []
                function measuredRows(json) { told = told.concat([json]); return "" }
            }

            FlowCanvas {
                anchors.fill: parent
                editor: _ed
                act: function(id, args) { return "" }
            }
        }
    }

    // A stand-in FlowEditor's Options menu settings: the text sizes kept by key as Rust's
    // `optionsJson` gives them, Switch the Map as its `followPresses` (on, the program's default).
    Component {
        id: editorComp
        QtObject {
            property string optionsJson: JSON.stringify(defaults())
            property var calls: []
            property bool running: false
            property string undoText: ""
            property string redoText: ""
            property bool canUndo: false
            property bool canRedo: false
            property string saveFlowReason: ""
            property bool followPresses: true
            property bool fadeHighlights: true
            property string modeFocus: ""
            function defaults() {
                return { "flow-editor-text-title": 13, "flow-editor-text-detail": 11,
                         "flow-editor-text-label": 10, "flow-editor-text-note": 10 }
            }
            function setOption(key, value) {
                calls.push(["setOption", key, value])
                var o = JSON.parse(optionsJson)
                o[key] = JSON.parse(value)
                optionsJson = JSON.stringify(o)
                return ""
            }
            function setFollowPresses(on) {
                calls.push(["setFollowPresses", on])
                followPresses = on
                return ""
            }
            function resetTextSizes() {
                calls.push(["resetTextSizes"])
                optionsJson = JSON.stringify(defaults())
                return ""
            }
        }
    }

    Component {
        id: menuHarness
        ApplicationWindow {
            id: _win
            width: 900
            height: 600
            visible: true

            property var editor: null
            property var calls: []
            readonly property alias canvas: _canvas
            readonly property var setupSide: ({ open: true })
            readonly property var librarySide: ({ open: true })
            readonly property alias bar: _bar
            property bool gridOn: true
            property int gridSize: 8
            property bool snapOn: true
            property bool snapEntOn: true
            property bool guidesOn: true
            function pickedControl() { return null }
            function offeredKinds() { return { quick: [], groups: [] } }
            function keepView() {}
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

            QtObject {
                id: _canvas
                property var chart: ({ modes: [{ mode: "Default", parent: "" }] })
                function zoomStep(sign) {}
            }

            menuBar: FlowMenuBar { id: _bar }
        }
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)
    }

    function canvas(text, boxW) {
        win = createTemporaryObject(canvasHarness, testCase)
        verify(win !== null)
        win.ed.chartJson = chart(text, boxW)
        win.requestActivate()
        tryVerify(function() { return win.active })
        wait(50)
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

    // The space above the title and below the last line, in the box's own units.
    function gaps(box, last) {
        var title = find("flowBoxTitle", box)
        verify(title !== null)
        var row = last.objectName.indexOf("flowValue:") === 0 ? last.parent : last
        return { top: title.y, bottom: box.height - (row.y + row.height) }
    }

    // Question 70 a ("the text should be centerd as well when you look at it"): in a box the title
    // and its lines sit as one block with as much space above as below, left-aligned as before.
    // Fails on d754d96c8: the title sat at 18 % of 56 (10.1) whatever the box's height, so the
    // three-line control box had 13 below its last line and the Map to vJoy box 13 too.
    function test_a_boxs_lines_are_one_block_in_the_middle() {
        canvas(null)
        var control = find("flowBox:s1")
        compare(control.height, 104)
        var g = gaps(control, find("flowValue:note", control))
        fuzzyCompare(g.top, g.bottom, 0.01)
        var action = find("flowBox:b2")
        var line = find("flowBoxLine", action)
        verify(line.visible)
        g = gaps(action, line)
        fuzzyCompare(g.top, g.bottom, 0.01)
        compare(find("flowBoxTitle", action).x, line.x)
    }

    // G10 (questions 71, 72 a): a larger Box Details size draws the details at it and makes the
    // three-line control box taller than Rust's 104 at the default sizes, every line inside and
    // the block still in the middle; the title keeps its own size. Fails on d754d96c8: the lines
    // were 11 px whatever layout.text said and the box stayed 104.
    function test_a_larger_box_details_size_grows_the_box_and_keeps_its_lines_inside() {
        // 300 wide: the build VM's runner font is wider than the PC's, and at 240 the "Activate between"
        // line wrapped, so its last value sat on a row of its own and the note fell below the box.
        canvas({ title: 13, detail: 14, label: 10, note: 10 }, 300)
        var control = find("flowBox:s1")
        verify(control.height > 104, "the box is " + control.height)
        var keys = ["treat_as", "between_low", "between_high", "note"]
        for (var i = 0; i < keys.length; i++) {
            var text = find("flowValue:" + keys[i], control)
            compare(text.font.pixelSize, 14, keys[i])
            verify(text.parent.y + text.parent.height <= control.height, keys[i])
        }
        compare(find("flowBoxTitle", control).font.pixelSize, 13)
        var g = gaps(control, find("flowValue:note", control))
        fuzzyCompare(g.top, g.bottom, 0.01)
    }

    // Every Text under `item` with its font size, by a path of object names and indexes.
    function fontSizes(item, path, out) {
        for (var i = 0; i < item.children.length; i++) {
            var c = item.children[i]
            var here = path + "/" + (c.objectName || i)
            if (c.font !== undefined && c.text !== undefined)
                out[here] = c.font.pixelSize
            fontSizes(c, here, out)
        }
        return out
    }

    // L20 a (2026-12-25, "approved"; measured: with 131 rows a wheel notch froze the window
    // 0.5-0.7 s in text shaping): a zoom step changes no box text's font size, above and below
    // the chip size, so no text is shaped again; the world's scale draws it. Fails on
    // a30e397ef: a box's chip title was 10 / zoom px at every zoom, so each step re-sized it.
    function test_a_zoom_step_leaves_every_box_texts_font_size_unchanged() {
        canvas(null)
        var boxes = [find("flowBox:s1"), find("flowBox:b2")]
        var steps = [[100, 90], [50, 45]]
        for (var k = 0; k < steps.length; k++) {
            win.ed.zoomPercent = steps[k][0]
            var before = boxes.map(function(b) { return fontSizes(b, "", {}) })
            win.ed.zoomPercent = steps[k][1]
            for (var i = 0; i < boxes.length; i++) {
                var after = fontSizes(boxes[i], "", {})
                compare(JSON.stringify(after), JSON.stringify(before[i]),
                        boxes[i].objectName + " at " + steps[k][1] + "%")
            }
        }
        win.ed.zoomPercent = 100
    }

    // L21 a and L22 a (2026-12-25, the user: "also the control names still do not fit in their
    // boxes"; "this says your control ... so we should remove your control?"): a control box's
    // title is the control's name and its device is on the smaller line under it; a top-level
    // mode's control box has no "your control"; a text cut at the box's edge is whole in the
    // box's tool tip. Fails on a30e397ef: the title was "T.16000M · X Axis" and a plain
    // control box's line said "your control".
    function test_a_control_box_title_is_the_control_and_its_device_is_under_it() {
        canvas(null)
        var control = find("flowBox:s1")
        compare(find("flowBoxTitle", control).text, "X Axis")
        var line = find("flowBoxLine", control)
        verify(line.visible)
        compare(line.text, "T.16000M · Axis as Button")
        verify(line.font.pixelSize < find("flowBoxTitle", control).font.pixelSize)
        verify(String(line.text).indexOf("your control") < 0)
        compare(control.cutWords, "")
    }

    // 16 S371 (to-do 272 L24 a, the user: "approved"): a control box whose device line is too long
    // for its box draws it on two rows, its value rows under them and inside the box, and the
    // canvas tells the editor the rows the box needs (5 against Rust's 4), so the layout makes
    // it taller; a line needing more than two rows is cut on the second and whole in the tool
    // tip. Fails on the old code: the line was one row cut at the edge and nothing was told.
    function test_a_line_too_long_for_its_box_wraps_onto_a_second_row() {
        win = createTemporaryObject(canvasHarness, testCase)
        verify(win !== null)
        var c = JSON.parse(chart(null))
        c.bindings[0].control.device_name = "VKBSim Gladiator NXT EVO SEM THQ FSM.GA Premium Left"
        c.boxes[0].line = "vJoy 2 · X Axis · a very long setting that goes on and on and on, "
                       + "and on again and further still, well past what two rows of this box hold, past two rows"
        win.ed.chartJson = JSON.stringify(c)
        win.requestActivate()
        tryVerify(function() { return win.active })
        tryVerify(function() { return win.ed.told.length > 0 })
        var told = JSON.parse(win.ed.told[0])
        compare(told.s1, 5, JSON.stringify(told))
        var control = find("flowBox:s1")
        var line = find("flowBoxLine", control)
        compare(line.lineCount, 2)
        var first = find("flowValue:treat_as", control)
        verify(first.parent.y >= line.y + line.height - 0.5, "the value rows follow the two rows")
        var action = find("flowBox:b2")
        var cut = find("flowBoxLine", action)
        compare(cut.lineCount, 2)
        verify(cut.truncated, "more than two rows' worth ends in an ellipsis")
        verify(action.cutWords.indexOf("past two rows") >= 0, action.cutWords)
    }

    function menu(name) {
        for (var i = 0; i < win.bar.count; i++) {
            var m = win.bar.menuAt(i)
            if (m && m.objectName === name)
                return m
        }
        return null
    }

    function rowsOf(m) {
        var out = []
        for (var i = 0; i < m.count; i++)
            out.push(m.itemAt(i))
        return out
    }

    function texts(m) {
        return rowsOf(m).filter(function(r) { return r && r.text !== undefined && r.text !== "" })
                        .map(function(r) { return r.text })
    }

    // The user ("these should be in a new menu for options, so we have a place to put them."): an
    // Options menu after Arrange, before Help, with Switch the Map (checked by default), Text Size
    // (Box Titles, Box Details, Point Labels, Small Notes, each a list of sizes with today's
    // marked "(default)") and Reset Text Sizes, which puts the defaults back. Fails on d754d96c8:
    // there was no Options menu.
    function test_the_options_menu_holds_its_rows_and_reset_puts_the_defaults_back() {
        win = createTemporaryObject(menuHarness, testCase, { editor: createTemporaryObject(editorComp, testCase) })
        verify(win !== null)
        var titles = []
        for (var i = 0; i < win.bar.count; i++)
            titles.push(win.bar.menuAt(i).title)
        compare(titles, ["File", "Edit", "View", "Insert", "Arrange", "Leader", "Options", "Help"])
        var options = menu("flowMenuOptions")
        var rows = rowsOf(options)
        var follow = rows.filter(function(r) { return r.text === "Switch the Map to the Control You Move" })[0]
        verify(follow.checkable && follow.checked)
        compare(follow.actionId, "flowEditor.option.followSwitch")
        var sizeRow = rows.filter(function(r) { return r.subMenu && r.subMenu.objectName === "flowMenuTextSize" })[0]
        verify(sizeRow !== undefined)
        var kinds = rowsOf(sizeRow.subMenu)
        compare(kinds.map(function(r) { return r.text }), ["Box Titles", "Box Details", "Point Labels", "Small Notes"])
        var details = rowsOf(kinds[1].subMenu)
        compare(details.map(function(r) { return r.text }), ["9", "10", "11 (default)", "12", "13", "14", "16"])
        compare(details.map(function(r) { return r.checked }), [false, false, true, false, false, false, false])
        compare(rowsOf(kinds[0].subMenu).filter(function(r) { return r.checked })[0].text, "13 (default)")
        verify(rows.filter(function(r) { return r.text === "Reset Text Sizes" }).length === 1)

        // A size runs flowEditor.option.textSize and is checked; the default row is not.
        details[5].triggered()
        compare(win.calls[0], { id: "option.textSize", args: { kind: "detail", size: 14 } })
        compare(win.editor.calls[0], ["setOption", "flow-editor-text-detail", "14"])
        verify(details[5].checked && !details[2].checked)
        // A click flips a check box's row before it runs (the View menu's rows read `checked`).
        follow.toggle()
        follow.triggered()
        compare(win.calls[1], { id: "option.followSwitch", args: { on: false } })
        compare(win.editor.calls[1], ["setFollowPresses", false])
        verify(!follow.checked)

        // Reset Text Sizes puts every kind back to today's size; Switch the Map stays as chosen.
        rows.filter(function(r) { return r.text === "Reset Text Sizes" })[0].triggered()
        compare(win.editor.calls[2], ["resetTextSizes"])
        verify(details[2].checked && !details[5].checked)
        compare(JSON.parse(win.editor.optionsJson)["flow-editor-text-detail"], 11)
        verify(!follow.checked)
    }

    // LG8 (56-59 a): Options has "Auto-Adjust Items While Resizing" under Switch the Map, a check
    // box read from the editor's `optionsJson` (flow-editor-auto-adjust, on when not there) that
    // runs flowEditor.option.autoAdjust, the editor's setOption. Fails on the old code: there was
    // no such row or action.
    function test_the_options_menu_has_auto_adjust_items_while_resizing() {
        win = createTemporaryObject(menuHarness, testCase, { editor: createTemporaryObject(editorComp, testCase) })
        verify(win !== null)
        var rows = rowsOf(menu("flowMenuOptions"))
        var texts = rows.map(function(r) { return r.text })
        var at = texts.indexOf("Auto-Adjust Items While Resizing")
        compare(at, texts.indexOf("Switch the Map to the Control You Move") + 1)
        var auto = rows[at]
        compare(auto.actionId, "flowEditor.option.autoAdjust")
        verify(auto.checkable && auto.checked)
        auto.toggle()
        auto.triggered()
        compare(win.calls[0], { id: "option.autoAdjust", args: { on: false } })
        compare(win.editor.calls[0], ["setOption", "flow-editor-auto-adjust", "false"])
        verify(!auto.checked)
        win.editor.setOption("flow-editor-auto-adjust", "true")
        verify(auto.checked)
    }
}
