// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowSetupPanel.qml, the Binding Flow Editor's Setup tree (16 S62, S105, S107, S112), over
// a stand-in window with the `editor.setupJson` and `foundJson` the Rust backend gives and a
// stand-in canvas whose `litControls` FlowLive.qml keeps. A press found (16 S105: a button, an
// axis or a hat) scrolls the tree to its row and edges it in green; a lit control's row lights
// green (D-16-LIGHTS-PER-CONTROL); its foot line says how a control is connected, in contract
// D24's words (16 S204). Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowSetupPanel"
    when: windowShown
    width: 100
    height: 100

    // One stick with 60 buttons and 3 axes, `selected` the editor's pick.
    function setup(selected) {
        var buttons = []
        for (var i = 1; i <= 60; i++)
            buttons.push({ id: "dev/button " + i, device: "dev", control: "button " + i,
                           label: "Button " + i, bound: true, kind: "button", index: i })
        var axes = []
        for (var a = 1; a <= 3; a++)
            axes.push({ id: "dev/axis " + a, device: "dev", control: "axis " + a,
                        label: "Axis " + a, bound: true, kind: "axis", index: a })
        return JSON.stringify({ filter: "all", find: "", selected: selected || "",
                                devices: [{ id: "dev/", name: "Stick", plugged: true,
                                            groups: [{ title: "Axes", rows: axes },
                                                     { title: "Buttons", rows: buttons }] }] })
    }

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 300
            height: 320
            visible: true
            Component.onDestruction: testCase.winGone = true
            property alias panel: _panel
            property var calls: []
            property var canvas: QtObject {
                property var litControls: ({})
            }
            property var editor: QtObject {
                property string setupJson: ""
                property string foundJson: "{}"
                property bool running: false
                signal found()
            }
            function act(id, args) { calls.push({ id: id, args: args }); return "" }
            FlowSetupPanel {
                id: _panel
                anchors.fill: parent
            }
        }
    }

    property var win: null
    property bool winGone: false

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win)
        win.editor.setupJson = setup("")
        waitForRendering(win.contentItem)
    }

    // A case ends with its window destroyed, here, and no animation of it left running. A window
    // left to the harness is torn down during the NEXT case; the tree's scroll bar (the style's
    // ScrollBar.qml fades in with a NumberAnimation when the tree has more rows than fit) may
    // still be animating then, and Qt warns "QUnifiedTimer::stopAnimationDriver: driver is not
    // running", which failed the foot line case (the last one) whenever the run timed it so.
    function cleanup() {
        if (!win) return
        winGone = false
        win.destroy()
        tryVerify(function() { return winGone }, 2000, "the window is destroyed")
        win = null
    }

    function tree() { return findChild(win.contentItem, "flowSetupTree") }

    function row(id) { return findChild(tree(), "flowSetupItem:" + id) }

    // The row is drawn whole inside the tree's view.
    function inView(id) {
        var item = row(id)
        if (!item || !item.visible)
            return false
        var p = item.mapToItem(tree(), 0, 0)
        return p.y >= -0.5 && p.y + item.height <= tree().height + 0.5
    }

    // A press found `control` as the editor tells it: `found` first, then `changed` with the
    // new pick (flow_editor_model.rs plays the rules' Out::Found before `changed`).
    function pressFound(control) {
        win.editor.foundJson = JSON.stringify({ device: "dev", control: control })
        win.editor.found()
        win.editor.setupJson = setup("dev/" + control)
    }

    // 16 S105 (FIX-LIST 51, the user, 2026-12-24: "when I press a button the list should go to
    // the button here", "it should highight it", "not just a button but any axis, button hat
    // etc"): a found row far down comes into view with a green edge, and comes back into view
    // when its control is pressed again after the tree was scrolled away, though it was the
    // pick already. Its control's lights light it (D-16-LIGHTS-PER-CONTROL). Fails on the old
    // code: the tree scrolled only when the pick changed, and no row was edged or lit.
    function test_a_found_press_scrolls_a_far_row_into_view_and_lights_it() {
        pressFound("button 50")
        tryVerify(function() { return inView("dev/button 50") }, 1000, "the found row is in view")
        var item = row("dev/button 50")
        verify(item.found, "the found row carries the edge")
        verify(Qt.colorEqual(item.border.color, Style.okBright))
        verify(item.border.width > 0)
        verify(!row("dev/axis 1") || !row("dev/axis 1").found)
        win.canvas.litControls = { "dev/button 50": true }
        verify(Qt.colorEqual(item.color, Style.okFill), "lit with its control")
        win.canvas.litControls = {}
        verify(Qt.colorEqual(item.color, Style.bgSelected), "the pick again once its lights are out")
        tree().positionViewAtBeginning()
        tryVerify(function() { return !inView("dev/button 50") }, 1000)
        pressFound("button 50")
        tryVerify(function() { return inView("dev/button 50") }, 1000, "pressed again: back in view")
        pressFound("axis 2")
        tryVerify(function() { return inView("dev/axis 2") }, 1000, "an axis is found the same way")
    }

    // 16 S105: a press opens the group that holds its row though it was folded by hand, and
    // the row comes into view. Fails on the old code: the folded group kept the row hidden.
    function test_a_found_press_opens_a_group_folded_by_hand() {
        win.editor.setupJson = setup("dev/button 2")
        tryVerify(function() { return row("dev/button 2") !== null })
        win.panel.toggleFold("dev/#Buttons", false)
        tryVerify(function() { return !inView("dev/button 2") }, 1000, "folded by hand")
        pressFound("button 40")
        tryVerify(function() { return inView("dev/button 40") }, 1000, "the group opened and the row is in view")
    }

    // 16 S204: the foot line says how a control is connected, in contract D24's words. Fails on
    // a panel with no foot line.
    function test_the_foot_line_says_how_a_control_is_connected() {
        var foot = findChild(win.contentItem, "flowSetupFoot")
        verify(foot !== null, "the foot line")
        compare(foot.text, "Drag a control onto an open end or a box's connection point.")
        verify(foot.visible)
    }
}
