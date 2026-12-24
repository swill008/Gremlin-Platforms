// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowLive.qml's press to find (16 S105) over a stand-in canvas and editor and the
// stand-in PairLiveThrottle (test/qml/stand_ins), whose values a case sets and whose stamps it
// moves as an input event does. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "FlowLive"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 400
            height: 300
            visible: true

            property alias live: _live
            // Each pressFound, as "device/control".
            property var found: []

            QtObject {
                id: _ed
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: JSON.stringify({ devices: [{ groups: [{ rows: [
                    { device: "dev", control: "button 3", kind: "button", index: 3 },
                    { device: "dev", control: "hat 1", kind: "hat", index: 1 }
                ] }] }] })
                property bool running: false
                signal found()
                function pressFound(device, control) { _win.found.push(device + "/" + control) }
            }

            Item {
                id: _canvas
                anchors.fill: parent
                property var editor: _ed
                property var drag: ({ kind: "" })
                property var chart: ({ lanes: [] })
                function bringIntoView(ids) {}

                FlowLive {
                    id: _live
                    anchors.fill: parent
                    canvas: _canvas
                }
            }
        }
    }

    property var win: null

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
        // The first read only notes each control (16 S105: a control read for the first time
        // is never a press).
        tryVerify(function() { return win.live._prev !== undefined })
    }

    // The one device's reader (the Instantiator's object).
    function reader() {
        var list = win.live.resources
        for (var i = 0; i < list.length; i++) {
            if (list[i].objectAt !== undefined && list[i].count === 1)
                return list[i].objectAt(0)
        }
        return null
    }

    // 16 S105 (CHECK-PF-VIEW should-fix 2): a button pressed and let go between two 50 ms reads
    // is still found, once. Fails on the old code: only the 50 ms read looked, and it saw the
    // button let go both times.
    function test_a_button_tap_shorter_than_one_read_is_found() {
        var stick = reader()
        verify(stick !== null)
        stick.buttons = { 3: 1 }
        stick.buttonStamp++
        stick.buttons = {}
        stick.buttonStamp++
        wait(150)
        compare(win.found, ["dev/button 3"])
    }

    // 16 S105: the same for a hat pushed and centred again between two reads. Fails on the old
    // code: nothing was found.
    function test_a_hat_tap_shorter_than_one_read_is_found() {
        var stick = reader()
        verify(stick !== null)
        stick.hats = { 1: 1 }
        stick.hatStamp++
        stick.hats = {}
        stick.hatStamp++
        wait(150)
        compare(win.found, ["dev/hat 1"])
    }

    // 16 S105: a press held across reads and other events' stamps is found once, at the event.
    function test_a_held_press_is_found_once() {
        var stick = reader()
        verify(stick !== null)
        stick.buttons = { 3: 1 }
        stick.buttonStamp++
        compare(win.found, ["dev/button 3"], "found at the event, before the next read")
        wait(150)
        stick.buttonStamp++
        wait(150)
        compare(win.found, ["dev/button 3"])
    }
}
