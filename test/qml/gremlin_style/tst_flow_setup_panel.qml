// SPDX-License-Identifier: GPL-3.0-only
//
// qml/FlowSetupPanel.qml, the Binding Flow Editor's Setup panel (16 S62, S204; picture 09), over
// a stand-in window with the `editor.setupJson` the Rust backend gives: its foot line says how a
// control is connected, in contract D24's words. Fails on the base: the panel had no foot line.
// Any QML warning fails the case.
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

    readonly property string setup: JSON.stringify({
        filter: "all", selected: "",
        devices: [{ id: "dev", name: "Stick", groups: [{ title: "Buttons",
                    rows: [{ id: "dev/button 1", label: "Button 1", bound: false,
                             device: "dev", control: "button 1" }] }] }]
    })

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 300
            height: 500
            visible: true
            property var editor: QtObject {
                property string setupJson: testCase.setup
                property bool running: false
            }
            function act(id, args) { return "" }
            FlowSetupPanel {
                anchors.fill: parent
            }
        }
    }

    function test_the_foot_line_says_how_a_control_is_connected() {
        failOnWarning(/.*/)
        var win = createTemporaryObject(harness, testCase)
        verify(win)
        waitForRendering(win.contentItem)
        var foot = findChild(win.contentItem, "flowSetupFoot")
        verify(foot !== null, "the foot line")
        compare(foot.text, "Drag a control onto an open end or a box's connection point.")
        verify(foot.visible)
    }
}
