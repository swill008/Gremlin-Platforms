// SPDX-License-Identifier: GPL-3.0-only
//
// qml/MainWindows.qml openConfigureModule(): Module Setup belongs to the window that
// asked (16 S72, D-16-GATE-OPEN-OWN: a double-clicked Claim gate in the Binding Flow
// Editor), so it comes forward on its own and the main window is not raised with it;
// asked for from the main window (no opener) the main window owns it as before.
// (Failed before: Module Setup was always made as a child of the main window, so its
// transientParent was the main window whoever asked.)
import QtQuick
import QtTest
import "../../../qml"

TestCase {
    id: testCase
    name: "ModuleSetupOwner"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        Window {
            id: _root
            width: 300
            height: 200
            visible: true
            property var configureWin: null
            property var _setupRequest: null
            QtObject {
                id: _moduleModel
                function focusedCardMap() { return null }
                function firstCardMap(direction) { return null }
            }
            QtObject {
                id: _mainDevices
                function cardDeviceName(card) { return String(card.name) }
            }
            property alias windows: _windows
            MainWindows {
                id: _windows
                _configureModuleOverride: Qt.resolvedUrl("../stand_ins/ModuleSetupStandIn.qml")
            }
        }
    }

    Component {
        id: editor
        Window { width: 300; height: 200; visible: true }
    }

    function card() {
        return { slug: "stick", name: "Stick", guid: "{G}", direction: "source" }
    }

    function test_opened_by_the_editor_it_is_owned_by_the_editor() {
        var main = createTemporaryObject(harness, testCase)
        var ed = createTemporaryObject(editor, testCase)
        verify(main && ed)
        main.windows.openConfigureModule("source", card(), ed)
        verify(main.configureWin !== null)
        compare(main.configureWin.transientParent, ed)
        verify(main.configureWin.transientParent !== main)
        // Asked again for the same device: still the editor's, not the main window's.
        main.windows.openConfigureModule("source", card(), ed)
        compare(main.configureWin.transientParent, ed)
    }

    function test_opened_from_the_main_window_it_stays_the_main_windows() {
        var main = createTemporaryObject(harness, testCase)
        verify(main !== null)
        main.windows.openConfigureModule("source", card())
        verify(main.configureWin !== null)
        compare(main.configureWin.transientParent, main)
    }
}
