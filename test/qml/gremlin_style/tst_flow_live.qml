// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowLive.qml's press to find (16 S105) and each control's lights (16 S107, S112,
// D-16-LIGHTS-PER-CONTROL) over a stand-in canvas and editor and the stand-in PairLiveThrottle
// (test/qml/stand_ins), whose values a case sets and whose stamps it moves as an input event
// does. Any QML warning fails the case.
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
            property alias ed: _ed
            // Each pressFound, as "device/control".
            property var found: []

            QtObject {
                id: _ed
                property string lightsJson: ""
                property string foundJson: ""
                property string setupJson: JSON.stringify({ devices: [{ groups: [{ rows: [
                    { device: "dev", control: "button 3", kind: "button", index: 3 },
                    { device: "dev", control: "hat 1", kind: "hat", index: 1 },
                    { device: "dev", control: "axis 1", kind: "axis", index: 1 }
                ] }] }] })
                property bool running: false
                property bool fadeHighlights: true
                // A stand-in for the program's Significance (Rust's axisSignificant): an axis
                // counts when it moved more than a third from where it was last seen; the first
                // reading only starts the record.
                property var _last: ({})
                function axisSignificant(device, index, value) {
                    var key = device + "/" + index
                    var was = _last[key]
                    if (was === undefined) {
                        _last[key] = value
                        return false
                    }
                    if (Math.abs(was - value) > 0.33) {
                        _last[key] = value
                        return true
                    }
                    return false
                }
                signal found()
                function pressFound(device, control) { _win.found.push(device + "/" + control) }
            }

            Item {
                id: _canvas
                anchors.fill: parent
                property var editor: _ed
                property var drag: ({ kind: "" })
                property var chart: ({ modes: [], bindings: [] })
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

    // lights_json of these controls' records, [[key, n, box id], …], the newest last.
    function lightsOf(list) {
        var controls = []
        for (var i = 0; i < list.length; i++)
            controls.push({ key: list[i][0], n: list[i][1], event: "press", at_ms: 1,
                            boxes: [{ id: list[i][2] }] })
        return JSON.stringify({ status: "", controls: controls })
    }

    function isLit(key) { return !!win.live.litKeys[key] }

    // D-16-LIGHTS-PER-CONTROL (the user, 2026-12-24: "each control and rows should light up to
    // show both being activated, since button 1 and 2 are active"): two controls' lights show
    // together, and each goes out 2 s after its own last event. Fails on the old code: one
    // record was shown, the newest replaced the other's, and one fade ran for both.
    function test_two_controls_light_together_and_fade_on_their_own() {
        win.ed.running = true
        win.ed.lightsJson = lightsOf([["dev/button 3", 1, "b3"]])
        verify(isLit("dev/button 3"))
        wait(1200)
        win.ed.lightsJson = lightsOf([["dev/button 3", 1, "b3"], ["dev/hat 1", 2, "h1"]])
        verify(isLit("dev/button 3") && isLit("dev/hat 1"), "both lit")
        verify(!!win.live.shown.boxes["b3"] && !!win.live.shown.boxes["h1"], "both paths drawn")
        tryVerify(function() { return !isLit("dev/button 3") }, 1300, "button 3 goes out 2 s after its event")
        verify(isLit("dev/hat 1"), "the hat's own 2 s are not over")
        verify(!win.live.shown.boxes["b3"] && !!win.live.shown.boxes["h1"])
        tryVerify(function() { return !isLit("dev/hat 1") }, 1600)
        compare(win.live.shown, null)
    }

    // 16 S112 (the user, 2026-12-24: "the lit row should also stay highlighted while held"): a
    // button held down keeps its lights past the 2 s until it is let go, then they fade 2 s
    // after the release. Fails on the old code: they went out 2 s after the press, held or not.
    function test_a_held_control_stays_lit_until_its_release() {
        var stick = reader()
        verify(stick !== null)
        win.ed.running = true
        stick.buttons = { 3: 1 }
        stick.buttonStamp++
        win.ed.lightsJson = lightsOf([["dev/button 3", 1, "b3"]])
        wait(2400)
        verify(isLit("dev/button 3"), "held: still lit 2.4 s after the press")
        stick.buttons = {}
        stick.buttonStamp++
        wait(1500)
        verify(isLit("dev/button 3"), "1.5 s after the release")
        tryVerify(function() { return !isLit("dev/button 3") }, 1000, "out 2 s after the release")
    }

    // View › Fade Highlights off (the user, 2026-12-24: "I want to disable that 2 second
    // fade"): a control's lights stay until its next event, which replaces them; switched on
    // again, they fade 2 s after that event. Fails on the old code: there was no setting and
    // the lights went out after 2 s.
    function test_with_fade_highlights_off_the_lights_stay() {
        win.ed.running = true
        win.ed.fadeHighlights = false
        win.ed.lightsJson = lightsOf([["dev/button 3", 1, "b3"]])
        wait(2400)
        verify(isLit("dev/button 3"), "still lit 2.4 s after the event")
        win.ed.lightsJson = lightsOf([["dev/button 3", 2, "b4"]])
        verify(!!win.live.shown.boxes["b4"] && !win.live.shown.boxes["b3"], "its next event replaces them")
        win.ed.fadeHighlights = true
        verify(isLit("dev/button 3"), "the newest event is under 2 s old")
        tryVerify(function() { return !isLit("dev/button 3") }, 2300)
    }

    // 16 S105 (D-16-AXIS-ONE-RULE, the user 2026-12-24: "we need to have one rule and it should
    // be the Significance"): an axis that moved more than a third of its travel is found. Fails on
    // the old code: the editor counted an axis by its own percentage within a second, and asked
    // no Significance.
    function test_an_axis_moving_more_than_a_third_is_found() {
        var stick = reader()
        verify(stick !== null)
        stick.axes = { 1: 0.5 }
        tryVerify(function() { return win.found.length === 1 }, 1000)
        compare(win.found, ["dev/axis 1"])
    }

    // A small wobble is a resting axis under the same rule: not found, not lit.
    function test_a_small_wobble_is_not_found() {
        var stick = reader()
        verify(stick !== null)
        for (var i = 0; i < 10; i++) {
            stick.axes = { 1: (i % 2) * 0.2 }
            wait(60)
        }
        compare(win.found, [])
    }

    // 16 S112 (D-16-AXIS-ONE-RULE): an axis that stopped is let go at once, and its lights fade
    // 2 s after its last significant move. Fails on the old code: it stayed held for a second
    // (its window) after it stopped, so the lights went out later than 2 s.
    function test_an_axis_that_stopped_is_not_lit_after_its_fade() {
        var stick = reader()
        verify(stick !== null)
        win.ed.running = true
        stick.axes = { 1: 0.9 }
        win.ed.lightsJson = lightsOf([["dev/axis 1", 1, "a1"]])
        verify(isLit("dev/axis 1"))
        wait(1500)
        verify(isLit("dev/axis 1"), "1.5 s after the move: the 2 s of its event are not over")
        tryVerify(function() { return !isLit("dev/axis 1") }, 1000, "out 2 s after its last significant move")
    }
}
