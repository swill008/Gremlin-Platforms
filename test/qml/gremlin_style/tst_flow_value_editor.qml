// SPDX-License-Identifier: GPL-3.0-only
//
// Editing a box's values on the Binding Flow Editor's chart (16 S83-S92, S324-S328; contract
// 5.5): the in-place number and text field (qml/FlowValueEditor.qml), the in-place list
// (qml/FlowValueList.qml), the several-box window (qml/FlowBoxesSettings.qml), a box drawn with
// its value lines (qml/FlowBox.qml, qml/flow_values.js) and the points a taller box keeps
// (qml/flow_hit.js), over a stand-in for the window's FlowEditor (the Rust invokables are not
// here). Each case fails on the code before this batch: none of these components or functions
// existed. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/confirm.js" as Confirm
import "../../../qml/flow_hit.js" as Hit
import "../../../qml/flow_value_actions.js" as ValueActions
import "../../../qml/flow_values.js" as Values
import "../../../qml/treat_as.js" as TreatAs

TestCase {
    id: testCase
    name: "FlowValueEditor"
    when: windowShown
    width: 100
    height: 100

    readonly property var layout: ({ box: { w: 160, h: 56 }, chip_below: 0.6, zoom: { min: 10, max: 400 } })

    // The window's FlowEditor, as far as the value components ask it.
    Component {
        id: edStandIn
        QtObject {
            property bool running: false
            property var calls: []
            // What valueCheck / valueSet / boxOk answer: "" is done, else the sentence.
            property string checkAnswer: ""
            property string setAnswer: ""
            property string okAnswer: ""
            function valueCheck(box, key, text) { calls.push(["check", box, key, text]); return checkAnswer }
            function valueSet(box, key, to, confirm) { if (typeof to !== "string") return "to must be a JSON string"; calls.push(["set", box, key, JSON.parse(to), confirm]); return setAnswer }
            function valueCancel() { calls.push(["cancel"]); return "" }
            function boxesSet(key, to) { if (typeof to !== "string") return "to must be a JSON string"; calls.push(["boxesSet", key, JSON.parse(to)]); return "" }
            function boxOk(draft) { calls.push(["boxOk", draft]); return okAnswer }
            function boxCancel(draft) { calls.push(["boxCancel", draft]); return "" }
            function of(kind) { return calls.filter(function(c) { return c[0] === kind }) }
        }
    }

    // A shown window (an item is `visible` only when its window is).
    Component {
        id: harness
        ApplicationWindow {
            id: _h
            width: 800
            height: 600
            visible: true
            property alias value: _value
            property alias list: _list
            property alias boxes: _boxes
            property alias stage: _stage
            property alias edObj: _edLoader.item
            property var keptLog: []
            property var refusedLog: []
            property var tabLog: []
            Loader { id: _edLoader; sourceComponent: edStandIn }
            Item {
                id: _stage
                anchors.fill: parent
                FlowValueEditor {
                    id: _value
                    onKept: (b, k) => _h.keptLog.push([b, k])
                    onRefused: (s) => _h.refusedLog.push(s)
                    onTab: (b, k, d) => _h.tabLog.push([b, k, d])
                }
                FlowValueList { id: _list }
                FlowBoxesSettings { id: _boxes }
            }
        }
    }

    function make() {
        var h = createTemporaryObject(harness, testCase)
        verify(h !== null)
        h.value.editor = h.edObj
        h.list.editor = h.edObj
        h.boxes.editor = h.edObj
        return h
    }

    function cleanup() {
        Confirm.clearAutoYes()
    }

    readonly property var oscMeta: ({ key: "max", label: "Max", editor: "number", step: 0.1, min: -100000,
                                      max: 100000, decimals: 2 })

    function open(h, text, rect) {
        h.value.beginWith({ box: "b1", value: "max", editor: "number", text: text }, rect || Qt.rect(100, 100, 60, 18),
                          oscMeta)
    }

    // ---- The number and text field ---------------------------------------------------------

    function test_enter_keeps_the_value_as_one_set() {
        var h = make()
        open(h, "1.00")
        h.value.field.text = "2.50"
        verify(h.value.enter())
        compare(h.edObj.of("set").length, 1)
        compare(h.edObj.of("set")[0].slice(0, 4), ["set", "b1", "max", "2.50"])
        compare(h.value.isOpen, false)
        compare(h.keptLog, [["b1", "max"]])
    }

    function test_escape_cancels_and_sets_nothing() {
        var h = make()
        open(h, "1.00")
        h.value.field.text = "9"
        h.value.dismiss()
        compare(h.edObj.of("set").length, 0)
        compare(h.edObj.of("cancel").length, 1)
        compare(h.value.isOpen, false)
    }

    function test_text_value_goes_as_the_typed_text() {
        var h = make()
        h.value.beginWith({ box: "b1", value: "address", editor: "text", text: "/mixer/fader1" },
                          Qt.rect(10, 10, 90, 18), { key: "address", label: "Address" })
        h.value.field.text = "/mixer/fader2"
        h.value.enter()
        compare(h.edObj.of("set")[0].slice(0, 4), ["set", "b1", "address", "/mixer/fader2"])
    }

    function test_focus_loss_keeps_the_value() {
        var h = make()
        open(h, "1.00")
        h.value.field.text = "3.00"
        h.value.focusLost()
        compare(h.edObj.of("set").length, 1)
        compare(h.value.isOpen, false)
        compare(h.refusedLog.length, 0)
    }

    function test_focus_loss_with_a_refused_value_closes_with_nothing_changed_and_tells() {
        var h = make()
        open(h, "1.00")
        h.edObj.setAnswer = "Use a whole number from 1 to 65535 for the port."
        h.value.field.text = "99999"
        h.value.focusLost()
        compare(h.value.isOpen, false)
        compare(h.edObj.of("cancel").length, 1)
        compare(h.refusedLog, ["Use a whole number from 1 to 65535 for the port."])
    }

    function test_a_refused_enter_keeps_it_open_with_its_text_and_the_sentence() {
        var h = make()
        open(h, "1.00")
        h.edObj.setAnswer = "The profile is running."
        h.value.field.text = "2.00"
        compare(h.value.enter(), false)
        compare(h.value.isOpen, true)
        compare(h.value.field.text, "2.00")
        compare(h.value.error, "The profile is running.")
    }

    function test_arrows_change_by_the_step_and_pages_by_ten_clamped() {
        var h = make()
        open(h, "1.00")
        h.value.nudge(1, false)
        compare(h.value.field.text, "1.10")
        h.value.nudge(-1, false)
        h.value.nudge(-1, false)
        compare(h.value.field.text, "0.90")
        h.value.nudge(1, true)
        compare(h.value.field.text, "1.90")
        h.value.field.text = "99999.95"
        h.value.nudge(1, true)
        compare(h.value.field.text, "100000.00")
        // The nudges are one change, kept at Enter as one set.
        h.value.enter()
        compare(h.edObj.of("set").length, 1)
    }

    function test_arrows_work_in_shown_units_and_keep_the_unit() {
        var meta = { step: 0.05, min: 0, max: 1, decimals: 0, scale: 1000, unit: "ms" }
        compare(Values.nudge("250 ms", meta, 1, false), "300 ms")
        compare(Values.nudge("990 ms", meta, 1, true), "1000 ms")
        compare(Values.nudge("20 ms", meta, -1, true), "0 ms")
        compare(Values.nudge("250", meta, 1, false), "300 ms")
    }

    function test_a_control_boxs_lines_come_from_binding_control() {
        var n = { id: "s1", kind: "start", binding: { control: { h: 88, lines: [[{ text: "x", key: "k" }]],
                  values: [{ key: "k" }] } } }
        compare(Values.boxLines(n).length, 1)
        compare(Values.boxValues(n)[0].key, "k")
        compare(Values.drawnHeight(n, layout), 88)
    }

    function test_several_boxes_press_off_is_unchecked() {
        var h = make()
        var a = manyAnswer()
        a.activation.press = { value: false }
        h.boxes.openWith(a)
        compare(h.boxes._flag("press"), Qt.Unchecked)
    }

    function test_the_note_says_what_the_arrows_do_and_the_shared_count() {
        var h = make()
        open(h, "1.00")
        compare(h.value.note, "↑ ↓ to change by 0.1")
        h.value.shared = { item: "oscTarget", name: "Mixer", usedBy: 3 }
        compare(h.value.note, "Mixer is used by 3 boxes. Enter changes all 3; Esc cancels.")
        h.value.shared = { item: "oscTarget", name: "Mixer", usedBy: 1 }
        compare(h.value.note, "Mixer is used by 1 box (this one).")
    }

    function test_a_bad_value_gets_a_red_frame_and_the_sentence_as_it_is_typed() {
        var h = make()
        open(h, "1.00")
        h.edObj.checkAnswer = "Use a whole number from 1 to 65535 for the port."
        h.value.field.text = "0"
        h.value.check()
        compare(h.value.error, "Use a whole number from 1 to 65535 for the port.")
        compare(h.value.note, h.value.error)
        verify(Qt.colorEqual(findChild(h.value, "flowValueFrame").border.color, Style.danger))
        h.edObj.checkAnswer = ""
        h.value.field.text = "8000"
        h.value.check()
        compare(h.value.error, "")
        verify(Qt.colorEqual(findChild(h.value, "flowValueFrame").border.color, Style.accent))
    }

    function test_tab_keeps_and_asks_for_the_next_value() {
        var h = make()
        open(h, "1.00")
        h.value.tabKey(1)
        compare(h.edObj.of("set").length, 1)
        compare(h.tabLog, [["b1", "max", 1]])
        compare(h.value.isOpen, false)
        // A refused value stays open and goes nowhere.
        open(h, "1.00")
        h.edObj.setAnswer = "No."
        h.value.tabKey(-1)
        compare(h.value.isOpen, true)
        compare(h.tabLog.length, 1)
    }

    function test_tab_goes_along_the_shown_values_and_ends_at_the_last() {
        var node = { id: "b1", kind: "box", x: 0, y: 0, box: { lines: [
            [{ text: "Mixer", key: "target" }, { text: " · " }, { text: "host:9000", key: "target_address" }],
            [{ text: "/a", key: "address" }],
            [{ text: "0.00", key: "min" }, { text: " – " }, { text: "1.00", key: "max" }]] } }
        compare(Values.shownKeys(node), ["target", "target_address", "address", "min", "max"])
        compare(Values.nextKey(node, "address", 1), "min")
        compare(Values.nextKey(node, "address", -1), "target_address")
        compare(Values.nextKey(node, "max", 1), "")
        compare(Values.nextKey(node, "target", -1), "")
    }

    function test_the_font_is_the_same_at_25_and_400_percent_zoom() {
        var h = make()
        open(h, "1.00", Qt.rect(100, 100, 14, 5))
        var small = h.value.field.font.pixelSize
        var smallWidth = h.value.width
        open(h, "1.00", Qt.rect(100, 100, 224, 72))
        compare(h.value.field.font.pixelSize, small)
        compare(small, h.value.fontSize)
        verify(smallWidth >= Style.dp(90))
        verify(h.value.width > smallWidth)
    }

    // ---- The list ---------------------------------------------------------------------------

    readonly property var vjoyRows: [
        { value: 1, text: "Button 1", note: "", state: "normal", tip: "", selected: true },
        { value: 2, text: "Button 2", note: "used by Test Stick · Button 3", state: "used",
          tip: "vJoy 1 Button 2 is used by Test Stick · Button 3. Two controls may overwrite each other.",
          selected: false },
        { value: 9, text: "Button 9", note: "", state: "notClaimed",
          tip: "vJoy 1 Button 9 isn't claimed. Claim it in Output Module Setup first.", selected: false }]

    function openList(h, rows) {
        var all = rows || vjoyRows
        h.list.beginWith({ box: "b2", value: "output" }, all, Qt.rect(100, 100, 120, 18))
        tryVerify(function() {
            for (var i = 0; i < Math.min(all.length, 12); i++) {
                if (h.list.rowsView.itemAtIndex(i) === null)
                    return false
            }
            return true
        })
        return h.list
    }

    function test_a_used_row_is_grey_with_its_note_and_can_be_picked() {
        var h = make()
        var l = openList(h)
        var row = l.rowsView.itemAtIndex(1)
        verify(row !== null)
        verify(Qt.colorEqual(row.nameColor, Style.fgMuted))
        compare(row.words, "used by Test Stick · Button 3")
        verify(Qt.colorEqual(row.wordsColor, Style.fgMuted))
        verify(row.pickable)
        verify(l.pick(1))
        compare(h.edObj.of("set")[0].slice(0, 4), ["set", "b2", "output", 2])
        compare(l.isOpen, false)
    }

    function test_a_not_claimed_row_is_dimmed_with_red_words_cannot_be_picked_and_never_lights() {
        var h = make()
        var l = openList(h)
        var row = l.rowsView.itemAtIndex(2)
        verify(Qt.colorEqual(row.nameColor, Style.fgDisabled))
        compare(row.words, "(not claimed)")
        verify(Qt.colorEqual(row.wordsColor, Style.danger))
        compare(row.pickable, false)
        compare(l.pick(2), false)
        compare(h.edObj.of("set").length, 0)
        compare(l.isOpen, true)
        // The arrow keys skip it and the pointer's shade never lands on it (C-5c).
        l.current = 1
        l.move(1)
        compare(l.current, 1)
        mouseMove(row, 10, 10)
        wait(20)
        verify(Qt.colorEqual(row.color, "transparent"))
    }

    function test_the_normal_row_lights_under_the_pointer_and_the_ticked_row_keeps_only_its_tick() {
        var h = make()
        var l = openList(h)
        var ticked = l.rowsView.itemAtIndex(0)
        verify(findChild(ticked, "flowListTick").visible)
        verify(!findChild(l.rowsView.itemAtIndex(1), "flowListTick").visible)
        l.current = 1
        tryVerify(function() { return Qt.colorEqual(l.rowsView.itemAtIndex(1).color, Style.menuHover) })
        verify(Qt.colorEqual(l.rowsView.itemAtIndex(0).color, "transparent"))
    }

    function test_the_tooltips_are_the_rows_sentences_under_the_pointer() {
        var h = make()
        var l = openList(h)
        var row = l.rowsView.itemAtIndex(2)
        mouseMove(row, 12, 6)
        wait(20)
        compare(l.tip, "vJoy 1 Button 9 isn't claimed. Claim it in Output Module Setup first.")
        var tip = findChild(l, "flowListTip")
        verify(tip.visible)
        // Under the pointer, not above the row.
        verify(tip.y > l._tipY)
    }

    function test_arrow_keys_enter_and_escape() {
        var h = make()
        var l = openList(h)
        compare(l.current, 0)
        l.move(1)
        compare(l.current, 1)
        l.enter()
        compare(h.edObj.of("set")[0][3], 2)
        l = openList(h)
        l.dismiss()
        compare(h.edObj.of("cancel").length, 1)
        compare(l.isOpen, false)
    }

    function test_a_long_list_has_a_find_line_that_narrows_it() {
        var h = make()
        var rows = []
        for (var i = 1; i <= 40; i++)
            rows.push({ value: i, text: "Button " + i, note: "", state: "normal", tip: "", selected: i === 3 })
        var l = openList(h, rows)
        verify(l.hasFind)
        verify(l.findField.visible)
        compare(l.shown.length, 40)
        l.findText = "Button 3"
        compare(l.shown.length, 11)
        l.findText = "zzz"
        compare(l.shown.length, 0)
        var few = make()
        verify(!openList(few).hasFind)
    }

    function test_new_mode_turns_into_a_name_field_and_a_taken_name_is_refused() {
        var h = make()
        var rows = [{ value: "Default", text: "Default", note: "", state: "normal", tip: "", selected: true },
                    { value: "Combat", text: "Combat", note: "", state: "normal", tip: "", selected: false },
                    { value: { "new": true }, text: "New Mode...", note: "", state: "new", tip: "", selected: false }]
        var l = openList(h, rows)
        compare(l.pick(2), false)
        verify(l.naming)
        verify(l.nameField.visible)
        h.edObj.setAnswer = "That name is taken."
        l.nameField.text = "combat"
        compare(l.makeNew(), false)
        compare(l.error, "That name is taken.")
        compare(l.isOpen, true)
        compare(h.edObj.of("set")[0][3], { "new": "combat" })
        h.edObj.setAnswer = ""
        l.nameField.text = "Patrol"
        verify(l.makeNew())
        compare(h.edObj.of("set")[1][3], { "new": "Patrol" })
        compare(l.isOpen, false)
    }

    // ---- Treat as of a control box (3.11; 05 S46) -------------------------------------------

    readonly property string removes: "Changing how this input is treated removes the 2 connections it has now."

    function test_treat_as_with_connections_sends_confirm_only_on_yes() {
        var h = make()
        var rows = [{ value: "axis", text: "Axis", note: "", state: "normal", tip: "", selected: true },
                    { value: "button", text: "Button", note: "", state: "normal", tip: "", selected: false }]
        var l = openList(h, rows)
        l.key = "treat_as"
        h.edObj.setAnswer = removes
        // Yes: the pick goes again with confirm.
        Confirm.autoYes(l, "yes")
        l.pick(1)
        compare(h.edObj.of("set").length, 2)
        compare(h.edObj.of("set")[0][4], false)
        compare(h.edObj.of("set")[1].slice(1, 5), ["b2", "treat_as", "button", true])
        // No: the question is asked and stays open; nothing is sent again, the list stays.
        h = make()
        l = openList(h, rows)
        l.key = "treat_as"
        h.edObj.setAnswer = removes
        compare(l.pick(1), false)
        compare(h.edObj.of("set").length, 1)
        compare(h.edObj.of("set")[0][4], false)
        compare(l.isOpen, true)
        verify(Confirm.isOpen(l))
    }

    function test_the_treat_as_question_has_the_windows_words_and_the_in_place_note() {
        var q = TreatAs.question("button", 2, false)
        compare(q.title, "Treat as Button?")
        compare(q.text, "Changing how this input is treated removes the 2 connections it has now.")
        compare(q.note, "It is applied when you press OK, and Undo takes it back.")
        compare(q.action, "Change and Remove")
        compare(q.undoable, true)
        compare(TreatAs.question("axis", 1, false).text,
                "Changing how this input is treated removes the connection it has now.")
        compare(TreatAs.question("button", 2, true).note, "Undo takes it back.")
        compare(TreatAs.countIn(removes), 2)
        compare(TreatAs.countIn("Changing how this input is treated removes the connection it has now."), 1)
        verify(TreatAs.isQuestion(removes))
        verify(!TreatAs.isQuestion("The profile is running."))
    }

    // ---- A box with value lines, and the points a taller box keeps --------------------------

    function oscBox(h, x, y) {
        return { id: "b1", kind: "box", x: x, y: y, mode: 0, box: {
            id: "b1", name: "Send OSC", line: "", h: h, points: [{ name: "out", label: "", number_shown: false }],
            lines: [[{ text: "Mixer", key: "target" }, { text: " · " }, { text: "192.168.1.20:9000", key: "target_address" }],
                    [{ text: "/mixer/fader1", key: "address" }],
                    [{ text: "Input value", key: "values", card: true }, { text: " · " }, { text: "0.00", key: "min" },
                     { text: " – " }, { text: "1.00", key: "max" }]],
            values: [oscMeta] } }
    }

    function fixed(t) { return t.length * 6 }

    Component {
        id: boxComp
        FlowBox {}
    }

    function test_a_box_draws_its_value_lines_and_is_as_tall_as_it_says() {
        var b = createTemporaryObject(boxComp, make().stage, { node: oscBox(88, 0, 0), layout: layout, editable: true })
        compare(b.height, 88)
        compare(b.width, 160)
        var keyed = b.parts.filter(function(p) { return p.editable }).map(function(p) { return p.key })
        compare(keyed, ["target", "target_address", "address", "values", "min", "max"])
        // The joining words are drawn but are not values.
        var words = b.parts.filter(function(p) { return !p.editable }).map(function(p) { return p.text })
        compare(words, [" · ", " · ", " – "])
        // A line is 16 units under the one before, the first under the title, the block in the
        // middle of the box (question 70 a).
        var ys = b.parts.map(function(p) { return p.y })
        compare(ys[0], Values.rowY(b.node, layout, 0))
        compare(ys[ys.length - 1] - ys[0], 2 * 16)
        // The library's box (one `line`, no `lines`) still draws as before.
        var lib = createTemporaryObject(boxComp, make().stage, { node: { id: "b2", kind: "box", x: 0, y: 0,
            box: { name: "Wait", line: "200 ms", points: [] } }, layout: layout })
        compare(lib.height, 56)
        verify(findChild(lib, "flowBoxLine").visible)
        compare(findChild(lib, "flowBoxLine").text, "200 ms")
        verify(!findChild(b, "flowBoxLine").visible)
    }

    function test_a_value_is_found_by_a_click_on_it_and_a_joining_word_is_not() {
        var node = oscBox(88, 100, 40)
        var rects = Values.partRects(node, layout, fixed)
        var first = rects[0]
        var hit = Values.valueAt(node, 100 + first.x + 3, 40 + first.y + 5, layout, fixed)
        compare(hit.key, "target")
        compare(hit.box, "b1")
        // A joining word (16 S371: the one at a wrapped line's break goes, so it is found by kind).
        var dot = rects.filter(function(r) { return !r.editable })[0]
        compare(Values.valueAt(node, 100 + dot.x + 2, 40 + dot.y + 5, layout, fixed), null)
        // Away from every value (a double-click there opens the settings window).
        compare(Values.valueAt(node, 100 + 150, 40 + 80, layout, fixed), null)
        compare(Hit.valueAt([node], 100 + first.x + 3, 40 + first.y + 5, layout, fixed).key, "target")
        // The box answers the same through its own measure.
        var b = createTemporaryObject(boxComp, make().stage, { node: node, layout: layout })
        compare(b.valueAt(100 + first.x + 1, 40 + first.y + 5).box, "b1")
    }

    function test_a_taller_box_keeps_its_points() {
        // A control box of 88 units (a Note and a virtual button's value lines): its out point is
        // still the middle of the first 56, and gates and saved places don't move.
        var start = { id: "s1", kind: "start", mode: 0, x: 24, y: 40, binding: { control: { h: 88,
            lines: [[{ text: "Treat as", key: "" }], [{ text: "Button", key: "treat_as" }]],
            device_name: "T.16000M", label: "X Axis" } } }
        var out = Hit.outPoints(start, layout)
        compare(out.length, 1)
        compare(out[0].x, 24 + 160)
        compare(out[0].y, 40 + layout.box.h / 2)
        // The drawn box: 88 tall, its out point 28 down.
        var b = createTemporaryObject(boxComp, make().stage, { node: start, layout: layout })
        compare(b.height, 88)
        compare(b.points[0].y, layout.box.h / 2)
        // An action box of 88 units: the way in at 28 and the out points spread over 56, as today.
        var act = oscBox(88, 224, 40)
        act.box.points = [{ name: "a", label: "A", number_shown: false }, { name: "b", label: "B", number_shown: false }]
        // A one-line box is 56 (G6: a box is never drawn shorter than its lines need).
        var plain = oscBox(56, 224, 40)
        plain.box.lines = [plain.box.lines[0]]
        plain.box.points = act.box.points
        compare(Hit.inPoint(act, layout), { x: 224, y: 40 + 28 })
        compare(Hit.outPoints(act, layout).map(function(p) { return p.y }),
                Hit.outPoints(plain, layout).map(function(p) { return p.y }))
        compare(Hit.outPoints(act, layout)[0].y, 40 + 56 / 3)
        // But a click on the lower part of the taller box is on the box.
        compare(Hit.nodeAt([act], 230, 40 + 80, layout), act)
        compare(Hit.nodeAt([plain], 230, 40 + 80, layout), null)
    }

    // ---- The several-box window -------------------------------------------------------------

    function manyAnswer() {
        return { form: "FlowBoxesSettings.qml", title: "Edit Settings of 3 Boxes · Send OSC", boxes: ["b1", "b2", "b3"], draft: 7,
                 fields: [{ key: "address", label: "Address", editor: "text", mixed: true },
                          { key: "max", label: "Max", editor: "number", value: 1.0 }],
                 label: { mixed: true }, activation: { press: { value: true }, release: { mixed: true } } }
    }

    function test_the_several_box_window_shows_mixed_and_an_untouched_field_writes_nothing() {
        var h = make()
        h.boxes.openWith(manyAnswer())
        verify(h.boxes.isOpen)
        compare(h.boxes.fieldText(h.boxes.fields[0]), "")
        compare(findChild(h.boxes, "flowBoxesField:address").placeholderText, "(mixed)")
        compare(findChild(h.boxes, "flowBoxesLabel").placeholderText, "(mixed)")
        compare(h.boxes._flag("press"), Qt.Checked)
        compare(h.boxes._flag("release"), Qt.PartiallyChecked)
        // Nobody touched a field: OK applies the drafts and writes no field.
        compare(h.boxes.ok(), "")
        compare(h.edObj.of("boxesSet").length, 0)
        compare(h.edObj.of("boxOk"), [["boxOk", 7]])
        compare(h.boxes.isOpen, false)
    }

    function test_a_changed_field_is_held_until_ok_and_cancel_lets_everything_go() {
        var h = make()
        h.boxes.openWith(manyAnswer())
        h.boxes.setField("max", 2)
        h.boxes.setField("address", "/x")
        compare(h.edObj.of("boxesSet"), [["boxesSet", "max", 2], ["boxesSet", "address", "/x"]])
        compare(h.boxes.fields[0].mixed, false)
        compare(h.boxes.fieldText(h.boxes.fields[1]), "2")
        h.boxes.setActivation("release", true)
        compare(h.boxes._flag("release"), Qt.Checked)
        compare(h.edObj.of("boxOk").length, 0)
        h.boxes.cancel()
        compare(h.edObj.of("boxCancel"), [["boxCancel", 7]])
        compare(h.boxes.isOpen, false)
    }

    function test_a_refused_ok_keeps_the_window_open_under_the_sentence() {
        var h = make()
        h.boxes.openWith(manyAnswer())
        h.edObj.okAnswer = "This input was changed while its action editor was open."
        compare(h.boxes.ok(), "This input was changed while its action editor was open.")
        compare(h.boxes.isOpen, true)
        compare(h.boxes.errorText.text, "This input was changed while its action editor was open.")
    }

    // ---- flowEditor.box.value.check, the declared action (contract 4) ------------------------

    // The action's run over a window whose FlowEditor answers valueCheck with `answer`.
    function checkRun(answer, args) {
        var w = { editor: { running: false,
                            boxNamed: function(name) { return JSON.stringify({ box: name }) },
                            valueCheck: function(box, key, text) { return answer } } }
        var found = ValueActions.list(w).filter(function(s) { return s.id === "flowEditor.box.value.check" })
        compare(found.length, 1)
        return found[0].run(args)
    }

    // A key the box lacks is the program's {error, code} (values.rs value_named, bad_args naming
    // the box's keys), answered as is like every action's (contract 4; Commands.trigger gives a
    // run's {error, code} to action.run as the call's error). Failed before: the action read any
    // JSON object as no refusal and answered {ok: true}.
    function test_a_value_check_of_a_key_the_box_lacks_answers_the_programs_error() {
        var bad = JSON.stringify({ error: "Send OSC has no value nope. Its values are address, target and max.",
                                   code: "bad_args" })
        // As JSON text, so a failure shows the answer itself.
        function shown(answer, args) { return JSON.stringify(checkRun(answer, args)) }
        compare(shown(bad, { box: "b1", value: "nope", text: "2" }), bad)
        compare(shown("", { box: "b1", value: "max", text: "2" }), JSON.stringify({ ok: true }))
        compare(shown("Give a number.", { box: "b1", value: "max", text: "x" }),
                JSON.stringify({ ok: false, reason: "Give a number." }))
    }
}
