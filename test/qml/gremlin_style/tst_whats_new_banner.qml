// SPDX-License-Identifier: GPL-3.0-only
//
// qml/WhatsNewBanner.qml: the intro (fade and slide in) plays when the card first SHOWS, not
// when the model first says it should (W2-SYNC C cleanup 13). Main holds the card back while
// the Update your files window is open (visible: shown && ...); the intro used to be spent
// during that hold, because _playIn looked at `shown` and set _animated, and the later
// onVisibleChanged found it already set.
import QtQuick
import QtQuick.Controls
import QtTest
import "../../../qml"

TestCase {
    id: testCase
    name: "WhatsNewBanner"
    when: windowShown
    width: 100
    height: 100

    // The context property the program gives the banner (a stand-in here).
    property var whatsNew: QtObject {
        property bool bannerVisible: true
        property string bannerTitle: "Updated to 9.9"
        property string bannerMessage: "See what changed."
        function showBannerNotes() {}
        function dismissBanner() {}
    }

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 700
            height: 200
            visible: true

            property bool hold: true
            property alias banner: _banner

            WhatsNewBanner {
                id: _banner
                width: 700
                visible: shown && !_win.hold
            }
        }
    }

    // The item called `name` anywhere under `item`.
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

    function test_the_intro_waits_for_the_hold_to_end() {
        var win = createTemporaryObject(harness, testCase)
        verify(win)
        var banner = win.banner
        compare(banner.shown, true)
        compare(banner.visible, false)
        // Held back: nothing has played.
        compare(banner._animated, false)
        win.hold = false
        compare(banner.visible, true)
        compare(banner._animated, true)
        // The card ends fully shown.
        var stripe = named(banner, "whatsNewBannerStripe")
        verify(stripe)
        tryCompare(stripe.parent, "opacity", 1, 2000)
    }

    function test_an_unheld_banner_plays_its_intro_once() {
        var win = createTemporaryObject(harness, testCase, { hold: false })
        verify(win)
        compare(win.banner.visible, true)
        compare(win.banner._animated, true)
        win.hold = true
        win.hold = false
        compare(win.banner._animated, true)
    }
}
