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
        wait(100)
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
        wait(100)
        compare(sv.rightPadding, 0)
        compare(sv.availableWidth, 300)
    }
}
