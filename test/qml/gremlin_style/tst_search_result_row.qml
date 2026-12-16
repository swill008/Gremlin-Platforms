// SPDX-License-Identifier: GPL-3.0-only
//
// Gripe 42 (01 S159): the matched letters of a Search result are lit, in the
// results and in the headings. The old rows marked them with a style that
// Text.StyledText does not know, so nothing was ever lit.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml/search"

TestCase {
    id: testCase
    name: "SearchResultRow"
    when: windowShown
    width: 700
    height: 100

    Component {
        id: row
        SearchResultRow {
            width: 700
            index: 0
        }
    }

    function find(name, start) {
        if (start.objectName === name)
            return start
        for (var i = 0; i < start.children.length; i++) {
            var found = find(name, start.children[i])
            if (found)
                return found
        }
        return null
    }

    function make(model) {
        failOnWarning(/.*/)
        var item = createTemporaryObject(row, testCase, { model: model })
        verify(item !== null)
        wait(50)
        return item
    }

    function test_the_matched_letters_of_a_result_are_lit() {
        var item = make({ rowKind: "result", inputLabel: "Button 5", mode: "Default",
                          text: "Map to vJoy: vJoy 1 Button 5",
                          highlights: { inputLabel: [[0, 6]], text: [[20, 26]] } })
        var input = find("searchRowInput:0", item)
        var lit = find("lit:0", input)
        verify(lit !== null)
        compare(String(lit.color), String(Style.findMatch))
        compare(lit.x, 0)
        verify(lit.width > 10 && lit.width < input.contentWidth)
        verify(input.text.indexOf("<font color=") === 0, input.text)
        var action = find("lit:0", find("searchRowAction:0", item))
        verify(action !== null && action.x > 0)
        compare(find("lit:0", find("searchRowMode:0", item)), null)
    }

    function test_a_headings_matched_letters_are_lit() {
        var item = make({ rowKind: "device", title: "VKBsim Gladiator", count: 2,
                          highlights: { title: [[7, 16]] } })
        var lit = find("lit:0", find("searchHeading:0", item))
        verify(lit !== null)
        verify(lit.x > 0 && lit.width > 10)
    }

    function test_nothing_is_lit_without_a_match() {
        var item = make({ rowKind: "result", inputLabel: "A <b> & c", mode: "Default", text: "x" })
        compare(find("lit:0", item), null)
        compare(find("searchRowInput:0", item).text, "A <b> & c")
    }
}
