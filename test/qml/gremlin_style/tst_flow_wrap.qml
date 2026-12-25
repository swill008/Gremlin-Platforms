// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 16 S371 (to-do 272 L24 a, the user: "approved"): a box line too long for its box wraps onto a
// second row inside the box, the box is as tall as its rows, and only text needing more than two
// rows is cut at the edge (its whole words go in the box's tool tip). flow_values.js's pure
// functions, with a measure of 6 units a character. Every test fails on the old code: there was
// no wrapLine or neededRows, and partRects put each line on one row, cut at the edge.

import QtQuick
import QtTest
import "../../../qml/flow_values.js" as Values

TestCase {
    name: "FlowWrap"

    // A box 160 wide (BOX.w): the text room is 160 - 2 * 16.8 = 126.4, 21 characters.
    readonly property var layout: ({ box: { w: 160, h: 56 } })

    function measure(text) {
        return String(text).length * 6
    }

    function part(text, key) {
        return key ? { text: text, key: key } : { text: text }
    }

    function box(lines, rows) {
        return { id: "b1", kind: "box", box: { lines: lines, rows: rows || 0, h: 0 } }
    }

    function test_a_line_that_fits_is_one_row() {
        var rows = Values.wrapLine([part("vJoy 2 ", ""), part("X Axis", "axis")], layout, measure)
        compare(rows.length, 1)
        compare(rows[0].length, 2)
    }

    function test_a_long_line_wraps_onto_a_second_row_inside_the_box() {
        var line = [part("Send to ", ""), part("VKBSim NXT SEM THQ FSM.GA", "device")]
        var rows = Values.wrapLine(line, layout, measure)
        compare(rows.length, 2)
        compare(rows[0][1].text, "VKBSim NXT")
        compare(rows[1][0].text, "SEM THQ FSM.GA")
        compare(rows[1][0].whole, "VKBSim NXT SEM THQ FSM.GA")
        var node = box([line], 2)
        compare(Values.neededRows(node, layout, measure, ""), 2)
        var rects = Values.partRects(node, layout, measure, "")
        compare(rects.length, 3)
        verify(rects[2].y > rects[0].y, "the rest is on the row under it")
        var bottom = Values.drawnHeight(node, layout)
        compare(bottom, 72)
        for (var i = 0; i < rects.length; i++) {
            verify(rects[i].x + rects[i].w <= layout.box.w - Values.leftX(layout) + 0.001, rects[i].text)
            verify(rects[i].y + rects[i].h <= bottom, rects[i].text)
            compare(rects[i].key === "device" || rects[i].key === "", true)
        }
    }

    function test_text_needing_more_than_two_rows_is_cut_on_the_second() {
        var long = "Alpha Bravo Charlie Delta Echo Foxtrot Golf Hotel India Juliett"
        var rows = Values.wrapLine([part(long, "note")], layout, measure)
        compare(rows.length, 2)
        var rects = Values.partRects(box([[part(long, "note")]], 2), layout, measure, "")
        compare(rects.length, 2)
        var last = rects[1]
        fuzzyCompare(last.x + last.w, layout.box.w - Values.leftX(layout), 0.001, "cut at the edge")
        verify(Values._width(last.text, layout, measure) > last.w, "its text is longer than its room")
        compare(last.whole, long)
    }

    function test_a_control_boxs_own_line_that_wraps_takes_two_rows() {
        var node = { id: "s1", kind: "start", mode: 0,
                     binding: { control: { device_name: "VKBSim NXT SEM THQ FSM.GA", treat_as: "Axis as Button",
                                           lines: [[part("gear", "note")]] } } }
        compare(Values.controlLine(node, ""), "VKBSim NXT SEM THQ FSM.GA · Axis as Button")
        compare(Values.firstRow(node, layout, measure, ""), 2)
        compare(Values.neededRows(node, layout, measure, ""), 3)
        var rects = Values.partRects(node, layout, measure, "")
        compare(rects[0].y, Values.rowY(node, layout, 2, measure, ""))
    }

    function test_own_words_are_the_child_modes() {
        var modes = [{ mode: "Default", parent: "" }, { mode: "Combat", parent: "Default" }]
        compare(Values.ownWords({ kind: "start", mode: 1 }, modes, "%1's own"), "Combat's own")
        compare(Values.ownWords({ kind: "start", mode: 0 }, modes, "%1's own"), "")
    }
}
