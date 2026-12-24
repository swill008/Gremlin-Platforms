// SPDX-License-Identifier: GPL-3.0-only
//
// qml/ShortcutList.qml (07 S133, 16 S58): with enough rows to show the scroll bar, every
// row's key column ends before the bar and nothing is under it. Fails on the old code: the rows
// were as wide as the list, so the bar covered "Ctrl+W", "Delete" and the rest of the column.
import QtQuick
import QtQuick.Controls
import QtTest
import "../../../qml"

TestCase {
    id: testCase
    name: "ShortcutListBar"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 420
            height: 300
            visible: true
            property alias list: _list
            ShortcutList {
                id: _list
                anchors.fill: parent
                mouseRows: {
                    var out = []
                    for (var i = 0; i < 60; i++)
                        out.push({ group: "Mouse", text: "Row " + i, keys: i === 3 ? "Drag from a point to a box, or from a box to a point, to connect them; drop a box on a connection to put it between" : "Ctrl+W" })
                    return out
                }
            }
        }
    }

    function find(name, from) {
        if (from.objectName === name)
            return from
        var kids = from.children
        for (var i = 0; i < kids.length; i++) {
            var f = find(name, kids[i])
            if (f)
                return f
        }
        return null
    }

    function test_the_key_column_ends_before_the_scroll_bar() {
        var win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        tryVerify(function() { return win.visible })
        var view = find("shortcutsList", win.contentItem)
        var bar = find("shortcutsBar", win.contentItem)
        verify(view !== null && bar !== null)
        tryVerify(function() { return bar.visible })
        var keys = find("shortcutKeys", view.contentItem)
        verify(keys !== null)
        var right = keys.mapToItem(view, keys.width, 0).x
        var barLeft = bar.mapToItem(view, 0, 0).x
        verify(right <= barLeft, "the keys end at " + right + ", the bar starts at " + barLeft)
    }

    // A long key text wraps in a column of at most 55% of the row and its row grows; a short
    // one keeps the usual height (the text is long enough to pass 55% of the row in any font).
    // Fails on the old code: one unbroken line ran past the row.
    function test_a_long_key_text_wraps_and_the_row_grows() {
        var win = createTemporaryObject(harness, testCase)
        var view = find("shortcutsList", win.contentItem)
        tryVerify(function() { return find("shortcutKeys", view.contentItem) !== null })
        var longRow = null
        var shortRow = null
        for (var i = 0; i < view.contentItem.children.length; i++) {
            var row = view.contentItem.children[i]
            var k = find("shortcutKeys", row)
            if (!k || k.text === "")
                continue
            if (k.text.indexOf("Drag") === 0)
                longRow = { row: row, keys: k }
            else if (!shortRow)
                shortRow = { row: row, keys: k }
        }
        verify(longRow !== null && shortRow !== null)
        verify(longRow.keys.width <= longRow.row.width * 0.55 + 1)
        verify(longRow.keys.contentHeight > shortRow.keys.contentHeight)
        verify(longRow.row.height > shortRow.row.height)
    }

    // A short key text lays out on one line at the user's window width (07 S133): its column is
    // as wide as the text's own laid-out width. Fails on the old code: the column was the tight
    // bounding width, one character short, so "Ctrl+Z" wrapped as "Ctrl+" / "Z".
    function test_a_short_key_text_stays_on_one_line() {
        var win = createTemporaryObject(harness, testCase)
        var view = find("shortcutsList", win.contentItem)
        tryVerify(function() { return find("shortcutKeys", view.contentItem) !== null })
        var checked = 0
        for (var i = 0; i < view.contentItem.children.length; i++) {
            var k = find("shortcutKeys", view.contentItem.children[i])
            if (!k || k.text === "" || k.text.indexOf("Drag") === 0)
                continue
            compare(k.lineCount, 1, "'" + k.text + "' wrapped")
            verify(k.width >= k.implicitWidth, "'" + k.text + "' column " + k.width + " < text " + k.implicitWidth)
            checked++
        }
        verify(checked > 0)
    }
}
