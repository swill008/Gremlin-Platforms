// SPDX-License-Identifier: GPL-3.0-only
//
// A name the user chose never runs past its room (01 S196, T26): the text is cut with "..."
// and the whole of it is the tool tip. Drives the three real pieces with a long name:
// Remove from <axis> (05 S159), the axis name in the Sensitivity window's header (05 S159),
// and Replace "X" with my edits on Make Active (10 S81). A short name is shown whole with no tip.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "LongNameCut"
    when: windowShown
    width: 1000
    height: 700
    visible: true

    readonly property string longName: "Throttle Left Hand Slider With A Very Long Name That Goes On And On And On Past Any Room The Window Has For It"
    readonly property string longTitle: "My configuration with a name that is far too long for the page it is shown on, and then some more and more and more and more and more and more and more and more and more and more and more and more and more"

    function init() { failOnWarning(/.*/) }

    // A real move from elsewhere onto the item, then a moment for the hover to arrive.
    function hoverOn(item) {
        // Qt turns hover off for a control when the platform has no pointer (offscreen).
        if (item.hasOwnProperty("hoverEnabled"))
            item.hoverEnabled = true
        mouseMove(testCase, 5, 650)
        wait(100)
        mouseMove(item, item.width / 2 - 5, item.height / 2)
        wait(50)
        mouseMove(item, item.width / 2, item.height / 2)
        wait(100)
    }

    function find(name, from) {
        for (var i = 0; i < from.children.length; i++) {
            if (from.children[i].objectName === name)
                return from.children[i]
            var found = find(name, from.children[i])
            if (found)
                return found
        }
        return null
    }

    // The Sensitivity window's own state, as far as the two pieces read it.
    Component {
        id: winMaker
        Item {
            id: fakeWin
            property string _axisName: ""
            property string _summary: "Sensitivity"
            property string _saveNote: ""
            property var _otherAxes: []
            property bool _canEdit: true
            property real _margin: 12
            property real _axisListWidth: 200
            property bool deviceWide: false
            property var _model: ({ hasSensitivity: true, running: false, canSave: true })
            property var acted: []
            function act(what) { acted = acted.concat([what]) }
            width: 900
            height: 120
        }
    }
    Component { id: barMaker; SensitivityBottomBar { win: null } }
    Component { id: headerMaker; SensitivityHeader { win: null } }

    function barFor(axis) {
        var w = createTemporaryObject(winMaker, testCase, { _axisName: axis })
        var bar = createTemporaryObject(barMaker, w, { win: w, width: 900 })
        return find("sensitivityRemove", bar)
    }
    function headerFor(axis) {
        var w = createTemporaryObject(winMaker, testCase, { _axisName: axis })
        var head = createTemporaryObject(headerMaker, w, { win: w, width: 900 })
        return find("sensitivityAxisName", head)
    }

    function test_remove_button_cuts_a_long_axis_name_and_keeps_it_in_the_tip() {
        var button = barFor(longName)
        verify(button, "the Remove button")
        compare(button.text, "Remove from " + longName)
        verify(button.width < button.implicitWidth, "the button is cut, not grown")
        verify(button.width <= Style.dp(300) + 1, "never wider than 300 dp")
        verify(button.implicitWidth > Style.dp(300), "the whole text needs more than the room")
        hoverOn(button)
        tryCompare(button.ToolTip, "visible", true, 3000)
        compare(button.ToolTip.text, "Remove from " + longName)
    }

    // Greyed, the tool tip is the reason first, then the whole name when it is cut.
    function greyedBarFor(axis) {
        var w = createTemporaryObject(winMaker, testCase,
            { _axisName: axis, _model: { hasSensitivity: false, running: false, canSave: true } })
        return createTemporaryObject(barMaker, w, { win: w, width: 900 })
    }
    function reasonOf(bar) {
        for (var i = 0; i < bar.data.length; i++)
            if (bar.data[i].hasOwnProperty("reason"))
                return bar.data[i].reason
        return null
    }

    function test_greyed_remove_tip_gives_the_reason_then_the_whole_cut_name() {
        var reason = reasonOf(greyedBarFor(longName))
        verify(reason !== null, "the greyed reason")
        var parts = reason.split("\n")
        compare(parts[0], "This axis has no saved sensitivity to remove.")
        compare(parts[1], "Remove from " + longName)
    }

    function test_greyed_remove_tip_with_a_short_name_is_the_reason_only() {
        compare(reasonOf(greyedBarFor("X Axis")), "This axis has no saved sensitivity to remove.")
    }

    function test_remove_button_with_a_short_axis_name_is_whole_and_has_no_tip() {
        var button = barFor("X Axis")
        compare(button.text, "Remove from X Axis")
        verify(button.width >= button.implicitWidth, "nothing is cut")
        hoverOn(button)
        wait(400)
        compare(button.ToolTip.visible, false)
    }

    function test_header_cuts_a_long_axis_name_and_keeps_it_in_the_tip() {
        var label = headerFor(longName)
        verify(label, "the axis name")
        compare(label.text, longName)
        compare(label.elide, Text.ElideRight)
        compare(label.truncated, true, "the bold name is cut")
        verify(label.width <= 900 * 0.5 + 1, "never more than half the row")
        hoverOn(label)
        tryCompare(label.ToolTip, "visible", true, 3000)
        compare(label.ToolTip.text, longName)
    }

    function test_header_shows_a_short_axis_name_whole() {
        var label = headerFor("X Axis")
        compare(label.truncated, false)
        hoverOn(label)
        wait(400)
        compare(label.ToolTip.visible, false)
    }

    // Make Active: the choice that names the edited configuration.
    QtObject {
        id: library
        signal result(var res)
        property bool busy: false
        property int revision: 0
        property var asked: []
        function _ask(what) { asked = asked.concat([what]); return asked.length }
        function planActive(key, choices) { return _ask("planActive") }
        function makeActive(key, choices, edits) { _ask("makeActive") }
        function ownSticks() { return [] }
        function contents(key) { return _ask("contents") }
        function profilesUsing(guids, open) { return _ask("profiles") }
    }
    Component { id: activeMaker; LibraryPageActive { width: 700; height: 500; lib: library } }

    function activePageEditing(title) {
        library.asked = []
        var page = createTemporaryObject(activeMaker, testCase)
        page.openFor({ key: "s", title: "Two-stage", deviceName: "Stick" })
        page.active = true
        library.result({ op: "planActive", ok: true, ticket: library.asked.length, notes: [],
                         edited: { setup: "a", title: title } })
        return find("libraryEdits_replace", page)
    }

    function test_make_active_cuts_the_long_name_in_replace_and_keeps_it_in_the_tip() {
        var radio = activePageEditing(longTitle)
        tryVerify(function() { return radio.parent.width > 100 }, 3000, "the page is laid out")
        verify(radio, "the Replace choice")
        var whole = "Replace \u201c" + longTitle + "\u201d with my edits"
        compare(radio.text, whole)
        compare(radio.contentItem.truncated, true, "the choice is cut at the page's edge")
        verify(radio.x + radio.width <= 700, "it stays inside the 700 px page")
        hoverOn(radio)
        tryCompare(radio.ToolTip, "visible", true, 3000)
        compare(radio.ToolTip.text, whole)
    }

    function test_make_active_shows_a_short_name_whole_with_no_tip() {
        var radio = activePageEditing("Hat layer")
        tryVerify(function() { return radio.parent.width > 100 }, 3000, "the page is laid out")
        compare(radio.text, "Replace \u201cHat layer\u201d with my edits")
        compare(radio.contentItem.truncated, false)
        hoverOn(radio)
        wait(400)
        compare(radio.ToolTip.visible, false)
    }
}
