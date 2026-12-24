// SPDX-License-Identifier: GPL-3.0-only
//
// qml/LibraryFlowChart.qml, the Action Library's How it flows (16 S163, S165, S166; contract B
// 3.4, 5.4), over the `chart` JSON the Rust rules give (action_library_window/how_it_flows.rs).
// It draws the boxes and connections with the editor's own FlowBox and FlowConnection, a Wait
// box's loop back as the editor draws it, every open end as a hollow circle with "open end" and
// its badge, the notes as a numbered list, and is for looking only: a press, a drag or a
// double-click on it moves, selects and changes nothing. Before this there was no chart.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "LibraryFlowChart"
    when: windowShown
    width: 100
    height: 100

    // "Hold to repeat a key": open end 1 into a key box, a Wait box that loops back while held.
    readonly property var holdChart: ({
        layout: { box: { w: 160, h: 56 } },
        size: { w: 1100, h: 160 },
        boxes: [
            { id: "b1", kind: "box", x: 624, y: 0, badge: 2,
              box: { kind: "map-to-keyboard", name: "Map to Keyboard", line: "F5",
                     points: [{ name: "out", label: "", number_shown: false }] } },
            { id: "b2", kind: "box", x: 864, y: 0, badge: 3,
              box: { kind: "wait", name: "Wait", line: "200 ms · Hold",
                     points: [{ name: "out", label: "", number_shown: false }] } }
        ],
        connections: [
            { id: "c1", from: "b1", point: "out", to: "b2", loop_back: false },
            { id: "c2", from: "b2", point: "out", to: "b1", loop_back: true }
        ],
        openEnds: [{ n: 1, to: "b1", x: 24, y: 0, badge: 1 }],
        notes: [{ badge: 1, text: "your control connects here" },
                { badge: 2, text: "presses the key (change it)" },
                { badge: 3, text: "waits, then goes round again while held" }]
    })

    Component {
        id: harness
        ApplicationWindow {
            width: 700
            height: 500
            visible: true
            property alias chart: _chart
            LibraryFlowChart {
                id: _chart
                width: 640
            }
        }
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

    function all(item, prefix, out) {
        var list = out || []
        if (String(item.objectName).indexOf(prefix) === 0)
            list.push(item)
        for (var i = 0; i < item.children.length; i++)
            all(item.children[i], prefix, list)
        return list
    }

    function open(props) {
        var win = createTemporaryObject(harness, testCase)
        verify(win)
        for (var k in props)
            win.chart[k] = props[k]
        waitForRendering(win.contentItem)
        return win
    }

    function test_the_boxes_and_connections_are_the_editors_pieces() {
        var win = open({ chart: holdChart })
        var boxes = all(win.contentItem, "flowBox:")
        compare(boxes.map(function(b) { return b.objectName }).sort(), ["flowBox:b1", "flowBox:b2"])
        compare(named(win.contentItem, "flowBox:b2").line, "200 ms · Hold")
        verify(named(win.contentItem, "flowConnection:c1") !== null)
        // The loop through the Wait box is drawn as the editor draws it (dashed, under the boxes).
        var back = named(win.contentItem, "flowConnection:c2")
        verify(back.loopBack)
        verify(!named(win.contentItem, "flowConnection:c1").loopBack)
        verify(back.pts.length === 6, "the loop back runs under both boxes")
    }

    function test_an_open_end_is_a_hollow_circle_with_its_words_and_badge() {
        var win = open({ chart: holdChart })
        var end = named(win.contentItem, "libraryOpenEnd:1")
        verify(end !== null)
        var circle = named(end, "libraryOpenEndCircle")
        compare(circle.color.a, 0, "hollow")
        verify(circle.border.width > 0)
        compare(named(end, "libraryOpenEndWords").text, "open end")
        compare(named(circle, "libraryChartBadge").number, 1)
        // Its line runs into the box it leads to.
        verify(named(win.contentItem, "flowConnection:end1") !== null)
    }

    function test_the_badges_are_explained_in_a_numbered_list() {
        var win = open({ chart: holdChart })
        var notes = all(named(win.contentItem, "libraryFlowNotes"), "libraryFlowNote")
            .filter(function(n) { return n.objectName === "libraryFlowNote" })
        compare(notes.map(function(n) { return n.text }),
                ["your control connects here", "presses the key (change it)",
                 "waits, then goes round again while held"])
        compare(named(named(win.contentItem, "flowBox:b2"), "libraryChartBadge").number, 3)
    }

    function test_a_flow_of_mine_numbers_its_open_ends_and_has_no_list() {
        var mine = JSON.parse(JSON.stringify(holdChart))
        mine.notes = []
        delete mine.boxes[0].badge
        delete mine.boxes[1].badge
        var win = open({ chart: mine })
        verify(!named(win.contentItem, "libraryFlowNotes").visible)
        compare(named(named(win.contentItem, "libraryOpenEnd:1"), "libraryChartBadge").number, 1)
    }

    function test_the_chart_is_for_looking_only() {
        var win = open({ chart: holdChart })
        var box = named(win.contentItem, "flowBox:b1")
        var before = [box.x, box.y, box.selected]
        var at = box.mapToItem(win.contentItem, box.width / 2, box.height / 2)
        mousePress(win.contentItem, at.x, at.y)
        mouseMove(win.contentItem, at.x + 60, at.y + 40)
        mouseRelease(win.contentItem, at.x + 60, at.y + 40)
        mouseDoubleClickSequence(win.contentItem, at.x, at.y)
        keyClick(Qt.Key_Delete)
        compare([box.x, box.y, box.selected], before)
        compare(all(win.contentItem, "flowBox:").length, 2)
        compare(all(win.contentItem, "flowConnection:c").length, 2)
    }

    function test_a_plain_action_is_only_its_box_with_its_points() {
        var win = open({ plainBox: { name: "Tempo", points: [{ name: "short", label: "short" },
                                                           { name: "long", label: "long" }] } })
        var boxes = all(win.contentItem, "flowBox:")
        compare(boxes.length, 1)
        compare(boxes[0].title, "Tempo")
        compare(boxes[0].points.length, 2)
        compare(all(win.contentItem, "flowConnection:").length, 0)
        compare(all(win.contentItem, "libraryOpenEnd:").length, 0)
    }

    function test_a_wide_chart_is_scaled_down_to_the_width_given() {
        var win = open({ chart: holdChart })
        verify(win.chart.fit < 1)
        var drawing = named(win.contentItem, "libraryFlowChartDrawing")
        verify(drawing.width <= win.chart.width + 0.5)
    }
}
