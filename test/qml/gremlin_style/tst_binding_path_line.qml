// SPDX-License-Identifier: GPL-3.0-only
//
// 16 S116-S119, S122: a control row's small path. A plain binding shows its
// one chip; anything more shows one tag per box, a fork as a split with its
// points named, a join, a loop as "repeats", the sixth tag followed by
// "… +N", and a tag that can't be sent in red with its reason. Fails on
// today's tree: BindingPathLine.qml does not exist.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "BindingPathLine"
    when: windowShown
    // A TestCase is invisible until told otherwise; the checks below read the items' own visible.
    visible: true
    width: 700
    height: 120

    Component {
        id: line
        BindingPathLine {}
    }

    // The lines are made in a window of their own: a TestCase is itself not
    // visible (Qt's TestCase.qml sets visible: false), so an item made under
    // it reads visible false whatever it shows.
    Window {
        id: host
        width: 700
        height: 120
        visible: true
    }

    function all(name, start, out) {
        if (start.objectName === name)
            out.push(start)
        var kids = start.children
        for (var i = 0; i < kids.length; i++)
            all(name, kids[i], out)
        return out
    }

    function make(path) {
        failOnWarning(/.*/)
        var item = createTemporaryObject(line, host.contentItem, { path: path })
        verify(item !== null)
        wait(30)
        return item
    }

    function tag(text, extra) {
        var t = { box_id: "b", kind: "map", text: text, cant_send: null, warning: null,
                  fork: [], joins: false, repeats: false }
        for (var k in (extra || {}))
            t[k] = extra[k]
        return t
    }

    function test_a_plain_binding_shows_only_its_chip() {
        var item = make({ start: "s", plain: "vJoy 1 Button 3", tags: [], folded: 0 })
        compare(all("bindingBox", item, []).length, 1)
        compare(all("pathTag", item, []).length, 0)
        compare(all("pathArrow", item, []).length, 0)
    }

    function test_the_tags_show_in_order_with_arrows() {
        var item = make({ start: "s", plain: null, folded: 0,
                          tags: [tag("Tempo"), tag("Map to vJoy"), tag("Key F1")] })
        compare(all("pathTag", item, []).length, 3)
        var arrows = all("pathArrow", item, [])
        compare(arrows.filter(function(a) { return a.visible }).length, 2)
        compare(all("bindingBox", item, []).filter(function(a) { return a.visible }).length, 0)
    }

    function test_a_fork_names_each_connection_point() {
        var fork = [{ point: "short", tags: [tag("Key A")] }, { point: "long", tags: [tag("Key B")] }]
        var item = make({ start: "s", plain: null, folded: 0,
                          tags: [tag("Tempo", { fork: fork })] })
        var points = all("pathPoint", item, []).map(function(p) { return p.text })
        compare(points.length, 2)
        verify(points[0].indexOf("short") === 0, points[0])
        verify(points[1].indexOf("long") === 0, points[1])
    }

    function test_a_join_and_a_loop_are_marked() {
        var item = make({ start: "s", plain: null, folded: 0,
                          tags: [tag("Tempo"), tag("Key A", { joins: true }),
                                 tag("Wait", { repeats: true })] })
        var joins = all("pathJoin", item, []).filter(function(a) { return a.visible })
        var repeats = all("pathRepeats", item, []).filter(function(a) { return a.visible })
        compare(joins.length, 1)
        compare(repeats.length, 1)
        verify(repeats[0].text.indexOf("repeats") >= 0)
    }

    function test_more_than_six_tags_end_in_plus_n() {
        var tags = []
        for (var i = 0; i < 6; i++)
            tags.push(tag("T" + i))
        var item = make({ start: "s", plain: null, tags: tags, folded: 3 })
        compare(all("pathTag", item, []).length, 6)
        var more = all("pathFolded", item, [])[0]
        verify(more.visible)
        compare(more.text, "… +3")
    }

    function test_a_tag_that_cant_be_sent_is_red_with_its_reason() {
        var item = make({ start: "s", plain: null, folded: 0,
                          tags: [tag("vJoy 9 Button 1", { cant_send: "vJoy 9 is not installed." })] })
        var chip = all("pathTag", item, [])[0]
        compare(String(chip.border.color), String(Style.danger))
        compare(chip.why, "vJoy 9 is not installed.")
        var plain = make({ start: "s", plain: "vJoy 9 Button 1", plain_cant_send: "Not installed.",
                           tags: [], folded: 0 })
        var box = all("bindingBox", plain, [])[0]
        compare(String(box.border.color), String(Style.danger))
    }

    function test_a_nested_tag_that_cant_be_sent_shows_it_too() {
        var fork = [{ point: "true", tags: [tag("Key A", { cant_send: "No such key." })] }]
        var item = make({ start: "s", plain: null, folded: 0,
                          tags: [tag("Condition", { fork: fork })] })
        wait(50)
        var reds = all("pathTag", item, []).filter(function(c) {
            return String(c.border.color) === String(Style.danger) })
        compare(reds.length, 1)
    }
}
