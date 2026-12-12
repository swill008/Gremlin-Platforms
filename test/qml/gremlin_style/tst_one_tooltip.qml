// SPDX-License-Identifier: GPL-3.0-only
//
// One shared tooltip (01 S136, D-01-ONE-TOOLTIP): every tooltip shows after
// the program's one delay (Style.tooltipDelayMs) while the pointer rests on the
// item and wraps long text at Style.tooltipMaxWidth; no window sets its own
// delay.
//
// A small window in the program's control style (GremlinStyle) with plain
// tooltips (no delay set); the pointer rests on each item. Moved from
// test/unit/test_one_tooltip.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2). The scan for hand-set delays in the QML
// source files is text, not QML: it stays in Python (test_one_tooltip.py).
// The runner's wrapper also fails on "Overwriting binding" in the run's log.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style

TestCase {
    id: testCase
    name: "OneTooltip"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 900
            height: 600
            visible: true
            font.family: "Segoe UI"
            font.pixelSize: 15

            property string longText: "This tooltip text is long on purpose so that it has to "
                + "wrap onto more than one line at the program's one tooltip width, and "
                + "it keeps going for a while longer to make sure of it, well past any "
                + "reasonable single line of text in a small box."
            property alias shortItem: _short
            property alias longItem: _long
            property alias objItem: _obj

            // A plain attached tooltip: no delay set.
            Rectangle {
                id: _short
                x: 50; y: 200; width: 80; height: 40
                color: "grey"
                HoverHandler { id: _shortHover }
                ToolTip.visible: _shortHover.hovered
                ToolTip.text: "Short tip"
            }

            // A plain attached tooltip with long text.
            Rectangle {
                id: _long
                x: 300; y: 200; width: 80; height: 40
                color: "grey"
                HoverHandler { id: _longHover }
                ToolTip.visible: _longHover.hovered
                ToolTip.text: _win.longText
            }

            // A tooltip object with no delay set.
            Rectangle {
                id: _obj
                x: 600; y: 200; width: 80; height: 40
                color: "grey"
                HoverHandler { id: _objHover }
                property alias tip: _objTip
                ToolTip {
                    id: _objTip
                    visible: _objHover.hovered
                    text: _win.longText
                }
            }
        }
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)  // as the Python test failed on engine warnings
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        wait(300)
    }

    function restOn(x, y) {
        mouseMove(win.contentItem, x, y)
    }

    // Rest the pointer on an item, look at ~0.3 s and ~0.85 s, then leave.
    function rest(x, tipOf) {
        var out = {}
        restOn(10, 10)
        wait(200)
        restOn(x, 220)
        wait(300)
        var tip = tipOf()
        out.early = !!tip && tip.visible
        wait(550)
        tip = tipOf()
        out.late = !!tip && tip.visible
        out.width = Math.round(tip.width)
        out.lines = tip.contentItem.lineCount
        restOn(10, 10)
        wait(200)
        return out
    }

    function test_plain_tooltip_waits_and_wraps() {
        compare(String(Style.tooltipDelayMs), "500")
        var maxWidth = Number(String(Style.tooltipMaxWidth))
        var results = {
            "attached": rest(90, function() { return win.shortItem.ToolTip.toolTip }),
            "attached-long": rest(340, function() { return win.longItem.ToolTip.toolTip }),
            "object": rest(640, function() { return win.objItem.tip })
        }
        var names = ["attached", "attached-long", "object"]
        for (var i = 0; i < names.length; i++) {
            var r = results[names[i]]
            // Not before ~0.3 s of resting, shown by ~0.85 s.
            compare(String(r.early), "false", names[i])
            compare(String(r.late), "true", names[i])
        }
        compare(String(results["attached"].lines), "1")
        var longs = ["attached-long", "object"]
        for (var j = 0; j < longs.length; j++) {
            var l = results[longs[j]]
            verify(l.width <= maxWidth, longs[j] + " width " + l.width)
            verify(l.width >= maxWidth * 0.8, longs[j] + " width " + l.width)
            verify(l.lines > 1, longs[j] + " lines " + l.lines)
        }
    }
}
