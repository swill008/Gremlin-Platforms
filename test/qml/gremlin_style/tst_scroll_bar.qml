// SPDX-License-Identifier: GPL-3.0-only
//
// The scroll bar style shows the bar whenever there is something to scroll (09 S195, T8): with no
// hover and no scrolling, never only while in use. A view that fits draws nothing, and the policy
// AlwaysOff hides it. Runs under the Gremlin style (the runner selects it), like tst_scroll_room.
import QtQuick
import QtQuick.Controls
import QtTest

TestCase {
    id: testCase
    name: "ScrollBarShows"
    when: windowShown
    width: 400
    height: 300
    visible: true

    function init() { failOnWarning(/.*/) }

    Component {
        id: flickMaker
        Flickable {
            property int tall: 800
            property int policy: ScrollBar.AsNeeded
            property alias bar: _bar
            width: 300
            height: 200
            contentWidth: width
            contentHeight: tall
            ScrollBar.vertical: ScrollBar { id: _bar; policy: parent.policy }
            Rectangle { width: 300; height: parent.tall; color: "gray" }
        }
    }

    function test_bar_shows_for_tall_content_with_no_hover_and_no_scrolling() {
        var f = createTemporaryObject(flickMaker, testCase)
        compare(f.contentY, 0, "nothing scrolled")
        compare(f.bar.hovered, false, "no hover")
        tryVerify(function() { return f.bar.visible }, 3000, "the bar shows")
        verify(f.bar.size < 1.0, "there is something to scroll")
    }

    function test_bar_is_hidden_when_the_content_fits() {
        var f = createTemporaryObject(flickMaker, testCase, { tall: 100 })
        waitForRendering(f)
        tryCompare(f.bar, "size", 1.0, 3000, "the bar knows everything fits")
        compare(f.bar.visible, false)
    }

    function test_bar_with_content_exactly_the_height_is_hidden() {
        var f = createTemporaryObject(flickMaker, testCase, { tall: 200 })
        waitForRendering(f)
        tryCompare(f.bar, "size", 1.0, 3000, "the bar knows everything fits")
        compare(f.bar.visible, false)
    }

    function test_always_off_hides_the_bar_for_tall_content() {
        var f = createTemporaryObject(flickMaker, testCase, { policy: ScrollBar.AlwaysOff })
        waitForRendering(f)
        tryVerify(function() { return f.bar.size < 1.0 }, 3000, "there is something to scroll")
        compare(f.bar.visible, false)
    }

    function test_always_on_policy_still_hides_a_view_that_fits() {
        var f = createTemporaryObject(flickMaker, testCase, { tall: 100, policy: ScrollBar.AlwaysOn })
        waitForRendering(f)
        tryCompare(f.bar, "size", 1.0, 3000, "the bar knows everything fits")
        compare(f.bar.visible, false)
    }
}
