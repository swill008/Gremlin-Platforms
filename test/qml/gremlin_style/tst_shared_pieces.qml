// SPDX-License-Identifier: GPL-3.0-only
//
// 01 S143 (D-01-SHARED-PIECES): qml/SectionHeading.qml (bold title, thin
// rule), qml/EmptyState.qml (muted text, one button for the next step) and
// qml/UndoBar.qml (Undo / Redo with the last change beside it, as the Device
// Library's status bar, D-10-STATUS-LAST).
//
// Moved from test/unit/test_shared_pieces.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2); same steps, same expected values.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "SharedPieces"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 700
            height: 500
            visible: true

            property int undos: 0
            property int redos: 0
            property int actions: 0
            property alias heading: _heading
            property alias empty: _empty
            property alias bar: _bar
            // The overlay popups (tooltips) are shown in.
            readonly property var popupLayer: Overlay.overlay

            SectionHeading {
                id: _heading
                objectName: "heading"
                x: 10; y: 10; width: 300
                text: "Outputs"
            }

            EmptyState {
                id: _empty
                objectName: "empty"
                x: 10; y: 80; width: 400; height: 150
                text: "No devices to show."
                actionText: "Add Device…"
                onAction: _win.actions++
            }

            UndoBar {
                id: _bar
                objectName: "bar"
                x: 10; y: 300; width: 600
                undoTip: "Rename Stick"
                redoTip: "Swap Sticks"
                lastChange: "Last change: Rename Stick"
                onUndo: _win.undos++
                onRedo: _win.redos++
            }
        }
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)  // as the Python test failed on engine warnings
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
        wait(200)
    }

    function find(name, from) {
        var start = from || win.contentItem
        if (start.objectName === name)
            return start
        for (var i = 0; i < start.children.length; i++) {
            var found = find(name, start.children[i])
            if (found)
                return found
        }
        return null
    }

    function click(name) {
        mouseClick(find(name))
        wait(50)
    }

    function isShown(name) {
        var item = find(name)
        return item !== null && item.visible
    }

    // Every visible text in the scene, tooltips (in the overlay) included.
    function shownTexts() {
        var found = []
        function walk(item) {
            if (!item.visible)
                return
            // A Text (or Label): the only text items with an elide mode.
            if (typeof item.text === "string" && item.text !== "" && item.elide !== undefined)
                found.push(item.text)
            for (var i = 0; i < item.children.length; i++)
                walk(item.children[i])
        }
        walk(win.contentItem)
        if (win.popupLayer)
            walk(win.popupLayer)
        return found
    }

    function tipAfterHover(name, want) {
        mouseMove(win.contentItem, 690, 490)
        wait(100)
        var item = find(name)
        mouseMove(item, item.width / 2, item.height / 2)
        return tryVerify(function() { return shownTexts().indexOf(want) >= 0 },
                         5000, "the '" + want + "' tooltip")
    }

    function test_shared_pieces() {
        var _heading = win.heading
        var _empty = win.empty
        var _bar = win.bar

        // SectionHeading: bold title, thin rule in Style.line under it.
        compare(find("sectionHeadingText").text, "Outputs")
        compare(find("sectionHeadingText").font.bold, true)
        // 15 S11: no "help" text, no "?" mark.
        compare(find("sectionHeadingHelp").visible, false)
        var rule = find("sectionHeadingRule")
        var title = find("sectionHeadingText")
        compare(rule.height, 1)
        compare(rule.y >= title.y + title.height, true)
        compare(rule.width === 300, true)
        compare(Qt.colorEqual(_heading.children[1].color, Style.line), true)

        // EmptyState: centred muted text and its one button.
        compare(find("emptyStateText").text, "No devices to show.")
        compare(Qt.colorEqual(_empty.children[0].children[0].color, Style.fgMuted), true)
        var textItem = find("emptyStateText")
        var middle = textItem.mapToItem(win.contentItem, textItem.width / 2, 0).x
        compare(Math.abs(middle - (10 + 400 / 2)) <= 2, true)
        compare(isShown("emptyStateAction"), true)
        compare(find("emptyStateAction").text, "Add Device…")
        click("emptyStateAction")
        compare(win.actions, 1)
        _empty.actionText = ""
        tryVerify(function() { return !isShown("emptyStateAction") }, 5000, "the action hidden")
        compare(!isShown("emptyStateAction"), true)

        // UndoBar: nothing to undo or redo, both off; clicks do nothing.
        compare(find("undoBarText").text, "Last change: Rename Stick")
        compare(find("undoBarUndo").enabled, false)
        compare(find("undoBarRedo").enabled, false)
        click("undoBarUndo")
        click("undoBarRedo")
        compare(win.undos + "," + win.redos, "0,0")

        _bar.canUndo = true
        tryVerify(function() { return find("undoBarUndo").enabled }, 5000, "Undo on")
        compare(find("undoBarUndo").enabled, true)
        compare(find("undoBarRedo").enabled, false)
        click("undoBarUndo")
        compare(win.undos, 1)
        tipAfterHover("undoBarUndo", "Rename Stick")

        // The newest step was an Undo: the text says what Redo puts back.
        _bar.canRedo = true
        _bar.undone = "Undone: Swap Sticks"
        tryVerify(function() { return find("undoBarText").text === "Undone: Swap Sticks" },
                  5000, "the Undone text")
        compare(find("undoBarText").text, "Undone: Swap Sticks")
        click("undoBarRedo")
        click("undoBarRedo")
        compare(win.redos, 2)
        tipAfterHover("undoBarRedo", "Swap Sticks")
        _bar.undone = ""
        tryVerify(function() { return find("undoBarText").text !== "Undone: Swap Sticks" },
                  5000, "the Last change text back")
        compare(find("undoBarText").text, "Last change: Rename Stick")
        _bar.lastChange = ""
        tryVerify(function() { return !isShown("undoBarText") }, 5000, "the text hidden")
        compare(!isShown("undoBarText"), true)
    }

    // 05 S36: while a box's settings dialog holds Undo and Redo, the bar says why, in its
    // text and in the buttons' tool tip text, not "Last change: ..." or the step's name.
    function test_undo_bar_gives_the_reason_while_held() {
        var bar = find("bar")
        compare(find("undoBarText").text, "Last change: Rename Stick")
        bar.undoOffTip = "Close the box's settings to undo."
        bar.redoOffTip = "Close the box's settings to redo."
        tryVerify(function() { return find("undoBarText").text === "Close the box's settings to undo." },
                  5000, "the reason in the bar text")
        compare(find("undoBarUndo").ToolTip.text, "Close the box's settings to undo.")
        compare(find("undoBarRedo").ToolTip.text, "Close the box's settings to redo.")
        // The reason is lifted: the last change is back.
        bar.undoOffTip = ""
        bar.redoOffTip = ""
        tryVerify(function() { return find("undoBarText").text === "Last change: Rename Stick" },
                  5000, "the last change back")
        // A step Undo can take back (a move while running) keeps its words.
        bar.canUndo = true
        bar.undoOffTip = "Stop the profile to edit."
        compare(find("undoBarText").text, "Last change: Rename Stick")
        compare(find("undoBarUndo").ToolTip.text, "Rename Stick")
    }
}
