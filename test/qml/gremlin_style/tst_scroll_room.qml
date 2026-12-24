// SPDX-License-Identifier: GPL-3.0-only
//
// The scroll bar never draws over the content (09 S195, tour T26): while it shows, a list in a
// layout (JGListView) and a ScrollView keep room for it; a list that fits keeps no room.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtTest
import "../../../qml"

TestCase {
    id: testCase
    name: "ScrollRoom"
    when: windowShown
    width: 400
    height: 300
    visible: true

    function init() { failOnWarning(/.*/) }

    Component {
        id: listMaker
        RowLayout {
            id: row
            property int rows: 50
            width: 300
            height: 200
            property alias list: _list
            JGListView {
                id: _list
                objectName: "list"
                Layout.fillWidth: true
                Layout.fillHeight: true
                model: row.rows
                delegate: Rectangle { width: ListView.view.width; height: 20; color: "gray" }
            }
        }
    }
    Component {
        id: scrollMaker
        ScrollView {
            id: sv
            property int tall: 800
            width: 300
            height: 200
            contentWidth: availableWidth
            contentHeight: tall
            Rectangle { width: sv.availableWidth; height: sv.tall; color: "gray" }
        }
    }

    function test_list_keeps_room_for_its_bar_beside_the_rows() {
        var row = createTemporaryObject(listMaker, testCase)
        var bar = row.list.ScrollBar.vertical
        tryVerify(function() { return bar.visible }, 3000, "the bar shows")
        tryVerify(function() { return row.list.width < 300 }, 3000, "room is kept")
        verify(row.list.x + row.list.width <= bar.x + 0.5, "the bar starts where the rows end")
        verify(bar.x + bar.width <= 300 + 0.5, "the bar stays inside the row")
        tryVerify(function() { return row.list.itemAtIndex(0) !== null }, 3000, "rows exist")
        compare(row.list.itemAtIndex(0).width, row.list.width, "rows are as wide as the list")
    }

    function test_list_that_fits_keeps_no_room() {
        var row = createTemporaryObject(listMaker, testCase, { rows: 3 })
        waitForRendering(row)
        tryVerify(function() { return row.list.itemAtIndex(2) !== null }, 3000, "all rows exist")
        tryCompare(row.list.ScrollBar.vertical, "size", 1)
        compare(row.list.ScrollBar.vertical.visible, false)
        compare(row.list.width, 300)
    }

    function test_scroll_view_keeps_room_for_its_bar() {
        var sv = createTemporaryObject(scrollMaker, testCase)
        var bar = sv.ScrollBar.vertical
        tryVerify(function() { return bar.visible }, 3000, "the bar shows")
        tryVerify(function() { return sv.rightPadding > 0 }, 3000, "room is kept")
        verify(sv.availableWidth <= sv.width - bar.width + 0.5, "content ends where the bar starts")
    }

    function test_scroll_view_that_fits_keeps_no_room() {
        var sv = createTemporaryObject(scrollMaker, testCase, { tall: 50 })
        waitForRendering(sv)
        tryCompare(sv.contentItem, "contentHeight", 50, 3000, "the view took the content height")
        tryCompare(sv, "availableWidth", 300, 3000, "no room is taken from the width")
        compare(sv.rightPadding, 0)
        compare(sv.availableWidth, 300)
    }

    // 09 S195: a view that fits shows no bar, a tall one shows a bar sized to what is in view.
    // Fails on the old style: a Connections on control.ScrollBar.vertical left the bar's size at 0,
    // so it read as "more to scroll" and drew full height over every view that fits.
    function test_the_bar_is_hidden_when_it_fits_and_sized_when_tall() {
        var fits = createTemporaryObject(scrollMaker, testCase, { tall: 50 })
        waitForRendering(fits)
        tryCompare(fits.ScrollBar.vertical, "size", 1, 3000, "the bar sees that the view fits")
        compare(fits.ScrollBar.vertical.visible, false)
        var tall = createTemporaryObject(scrollMaker, testCase, { tall: 800 })
        waitForRendering(tall)
        tryCompare(tall.ScrollBar.vertical, "size", 0.25, 3000, "the bar shows a quarter in view")
        compare(tall.ScrollBar.vertical.visible, true)
    }

    // The bar must not take a layout cell of its own (a visible child of a layout is one):
    // the list keeps exactly one bar width of room, not two.
    Component {
        id: columnMaker
        ColumnLayout {
            width: 300
            height: 200
            spacing: 0
            property alias list: _list
            JGListView {
                id: _list
                Layout.fillWidth: true
                Layout.fillHeight: true
                model: 50
                delegate: Rectangle { width: ListView.view.width; height: 20; color: "gray" }
            }
        }
    }
    Component {
        id: gridMaker
        GridLayout {
            width: 300
            height: 200
            columns: 1
            rowSpacing: 0
            columnSpacing: 0
            property alias list: _list
            JGListView {
                id: _list
                Layout.fillWidth: true
                Layout.fillHeight: true
                model: 50
                delegate: Rectangle { width: ListView.view.width; height: 20; color: "gray" }
            }
        }
    }
    Component {
        id: stackMaker
        StackLayout {
            width: 300
            height: 200
            property alias list: _list
            JGListView {
                id: _list
                model: 50
                delegate: Rectangle { width: ListView.view.width; height: 20; color: "gray" }
            }
        }
    }

    function check_one_bar_of_room(layout) {
        var list = layout.list
        var bar = list.ScrollBar.vertical
        tryVerify(function() { return bar.visible }, 3000, "the bar shows")
        tryVerify(function() { return list.width < 300 }, 3000, "room is kept")
        tryCompare(list, "width", 300 - bar.width, 3000, "exactly one bar width of room")
        compare(list.y, 0, "the bar took no cell above the list")
        compare(list.height, 200, "the bar took no cell below the list")
        tryCompare(bar, "x", list.x + list.width, 3000, "the bar starts where the rows end")
        compare(bar.y, list.y)
        compare(bar.height, list.height)
    }

    function test_column_layout_keeps_no_double_room() {
        check_one_bar_of_room(createTemporaryObject(columnMaker, testCase))
    }

    function test_grid_layout_keeps_no_double_room() {
        check_one_bar_of_room(createTemporaryObject(gridMaker, testCase))
    }

    function test_row_layout_keeps_no_double_room() {
        // The first test only checks the order; this one checks the amount.
        var row = createTemporaryObject(listMaker, testCase)
        var bar = row.list.ScrollBar.vertical
        tryVerify(function() { return bar.visible }, 3000, "the bar shows")
        tryCompare(row.list, "width", 300 - bar.width, 3000, "exactly one bar width of room")
        tryCompare(bar, "x", 300 - bar.width, 3000, "the bar ends at the row's edge")
    }

    function test_stack_layout_overlays_without_room() {
        // A StackLayout is not a box layout: no room is kept and the bar overlays inside the list.
        var stack = createTemporaryObject(stackMaker, testCase)
        var bar = stack.list.ScrollBar.vertical
        tryVerify(function() { return bar.visible }, 3000, "the bar shows")
        compare(stack.list.width, 300)
        tryCompare(bar, "x", 300 - bar.width, 3000, "the bar sits inside the list's edge")
    }

    // A wrapping text whose height depends on the width the bar leaves it. At a height that
    // fits the wide text but not the narrowed one both states are self-consistent; the padding
    // must not jump back and forth while the width changes in 1 px steps.
    Component {
        id: wrapMaker
        ScrollView {
            id: sv
            property string words: ""
            contentWidth: availableWidth
            contentHeight: _text.contentHeight
            Text {
                id: _text
                width: sv.availableWidth
                wrapMode: Text.WordWrap
                font.pixelSize: 14
                text: sv.words
            }
        }
    }
    Component {
        id: probeMaker
        Text {
            property string words: ""
            wrapMode: Text.WordWrap
            font.pixelSize: 14
            text: words
        }
    }

    function test_scroll_view_with_wrapping_text_is_stable() {
        var words = ""
        for (var i = 0; i < 60; i++)
            words += "word" + i + " "
        var probe = createTemporaryObject(probeMaker, testCase, { words: words })
        var barWidth = createTemporaryObject(scrollMaker, testCase).ScrollBar.vertical.implicitWidth
        function heightAt(w) { probe.width = w; return Math.ceil(probe.contentHeight) }
        var start = -1
        for (var w = 150; w <= 280; w++) {
            if (heightAt(w) < heightAt(w - barWidth)) { start = w; break }
        }
        if (start < 0)
            fail("no width where the bar changes the number of lines: the test cannot measure")
        var sv = createTemporaryObject(wrapMaker, testCase, { words: words, width: start, height: heightAt(start) })
        var flips = 0
        var last = null
        for (var step = -10; step <= 10; step++) {
            sv.width = start + step
            waitForRendering(sv)
            var shown = sv.rightPadding > 0
            if (last !== null && shown !== last)
                flips++
            last = shown
        }
        verify(flips <= 1, "the padding changed " + flips + " times over 20 one-pixel steps")
    }
}
