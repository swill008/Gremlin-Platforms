// SPDX-License-Identifier: GPL-3.0-only
//
// 16 S121: hovering a control row shows a small picture of each binding's
// chart with its Mode and Claim gates, the whole paths, the button Edit in
// Flow Editor and the line telling how else to open it. Fails on today's
// tree: BindingHoverPicture.qml does not exist.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "BindingHoverPicture"
    when: windowShown
    width: 700
    height: 500

    Component {
        id: picture
        BindingHoverPicture {}
    }

    SignalSpy { id: spy; signalName: "editRequested" }

    function all(name, start, out) {
        if (start.objectName === name)
            out.push(start)
        var kids = start.children
        for (var i = 0; i < kids.length; i++)
            all(name, kids[i], out)
        return out
    }

    readonly property var hoverRole: ({ bindings: [{
        start: "s1",
        gates: { mode: { text: "Mode: Default (active)", state: "active" },
                 claim: { text: "Claim: vJoy 1", state: "active" }, pause: false },
        boxes: [{ id: "a", kind: "map", name: "Map to vJoy", place: { x: 0, y: 0 } },
                { id: "b", kind: "tempo", name: "Tempo", place: { x: 200, y: 0 } }],
        connections: [{ id: "c", from: "a", point: "out", to: "b", order: 1 }]
    }] })

    function make(hover, paths) {
        failOnWarning(/.*/)
        var item = createTemporaryObject(picture, testCase, { hover: hover, paths: paths || null })
        verify(item !== null)
        item.open()
        wait(30)
        return item
    }

    function test_each_binding_is_drawn_with_its_gates() {
        var item = make(hoverRole)
        compare(all("hoverBox", item.contentItem, []).length, 2)
        compare(all("hoverModeGate", item.contentItem, [])[0].text, "Mode: Default (active)")
        var claim = all("hoverClaimGate", item.contentItem, [])[0]
        verify(claim.visible)
        compare(claim.text, "Claim: vJoy 1")
        verify(!all("hoverPauseGate", item.contentItem, [])[0].visible)
    }

    function test_an_xbox_only_path_draws_no_claim_gate() {
        var role = JSON.parse(JSON.stringify(hoverRole))
        delete role.bindings[0].gates.claim
        var item = make(JSON.stringify(role))
        verify(!all("hoverClaimGate", item.contentItem, [])[0].visible)
    }

    function test_the_whole_paths_are_listed() {
        var paths = { paths: [], more: 0, all: [
            { start: "s1", plain: null, folded: 0, tags: [{ box_id: "a", kind: "map", text: "One",
              cant_send: null, warning: null, fork: [], joins: false, repeats: false }] },
            { start: "s2", plain: "vJoy 1 Button 2", tags: [], folded: 0 }] }
        var item = make(hoverRole, paths)
        compare(all("hoverPath", item.contentItem, []).length, 2)
    }

    function test_the_button_and_the_line_are_there_and_the_button_asks_to_open() {
        var item = make(hoverRole)
        var hint = all("hoverHint", item.contentItem, [])[0]
        compare(hint.text, "Double-click the row or press Enter to open it in the Binding Flow Editor.")
        var button = all("hoverEditButton", item.contentItem, [])[0]
        compare(button.text, "Edit in Flow Editor")
        spy.target = item
        spy.clear()
        button.clicked()
        compare(spy.count, 1)
    }
}
