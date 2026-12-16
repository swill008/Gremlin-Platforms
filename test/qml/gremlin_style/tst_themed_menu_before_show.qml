// SPDX-License-Identifier: GPL-3.0-only
//
// GC-TOOLS-2-1 / list number 41: a menu whose rows depend on what is picked
// (Health's right-click menu) must work the first time it opens. ThemedMenu
// hides the rows that cannot be used in its own onAboutToShow (compactNow); the
// state the rows depend on has to be read in `beforeShow`, which compactNow calls
// first. A handler of the instance's own onAboutToShow can run after it, so the
// first popup shows the rows of the state from before (none).
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Menus

TestCase {
    id: testCase
    name: "ThemedMenuBeforeShow"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            width: 400
            height: 300
            visible: true
            property alias menu: _menu
            // What the model would answer after the right-click's pick.
            property var answer: ({ remove: true, changeTarget: true })

            ThemedMenu {
                id: _menu
                property var fixes: ({})
                beforeShow: function() { fixes = answer }
                ThemedMenuItem {
                    objectName: "change"
                    text: "Change target…"
                    enabled: !!_menu.fixes.changeTarget
                }
                ThemedMenuItem {
                    objectName: "remove"
                    text: "Remove binding…"
                    enabled: !!_menu.fixes.remove
                }
            }
        }
    }

    function test_rows_show_from_the_first_popup() {
        failOnWarning(/.*/)
        var win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
        win.menu.popup()
        tryVerify(function() { return win.menu.opened })
        compare(win.menu.describe(), ["Change target…", "Remove binding…"])
    }
}
