// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import QtQml.StateMachine as DSM

import Gremlin.Backend
import Gremlin.Compact as Compact
import Gremlin.Style
import Gremlin.UI
import "control_menu.js" as ControlMenu


Item {
    id: _root

    // Passed on to the listener (set only from QML, notified only on change).
    property var eventTypes: []
    property bool multipleInputs: false
    property alias text: _name.text
    property var callback
    signal listenFinished()

    // The action list (13 S119): "<actionKey>.cancel" stops the listening.
    // Set actionKey where more than one listener sits in a window. The
    // Record button is its own component (Compact.RecordButton) and not
    // declared here.
    property string actionKey: "listener"
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_root.Window.window, actionKey, [
            { id: actionKey + ".cancel", text: "Cancel", page: actionKey,
              enabled: function() { return _popup.opened },
              reason: function() { return "Nothing is listening." },
              run: function() { _popup.close() } }
        ])
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onCompleted: _declareActions()
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    implicitWidth: _button.implicitWidth
    implicitHeight: _button.implicitHeight

    // The Rust model (Gremlin.Backend); it goes with this item. Its recorded inputs
    // reach the callback as plain maps (deviceGuid, eventType, identifier).
    readonly property InputListenerModel _listener: InputListenerModel {}
    Binding { target: _listener; property: "eventTypes"; value: _root.eventTypes }
    Binding { target: _listener; property: "multipleInputs"; value: _root.multipleInputs }
    Connections {
        target: _listener

        function onListeningTerminated(inputs) {
            if (_root.callback) {
                _root.callback(inputs)
            }
            _root.listenFinished()
        }
    }

    DSM.StateMachine {
        id: _stateMachine

        initialState: disabled
        running: true

        DSM.State {
            id: disabled

            DSM.SignalTransition {
                targetState: enabled
                signal: _popup.aboutToShow
            }

            onEntered: function() {
                if (_listener) {
                    _listener.enabled = false
                }
                _popup.close()
            }
        }

        DSM.State {
            id: enabled

            DSM.SignalTransition {
                targetState: disabled
                signal: _popup.closed
            }

            DSM.SignalTransition {
                targetState: disabled
                signal: _root.listenFinished
            }

            onEntered: function() {
                if (_listener) {
                    _listener.enabled = true
                }
            }
        }
    }

    RowLayout {
        id: _button

        anchors.left: parent.left
        anchors.right: parent.right

        Compact.RecordButton {
            noAction: "Only opens the listener, which waits for a real input press."
            description: "Record Input"
            onClicked: () => { _popup.open() }
        }

        Label {
            id: _name

            Layout.fillWidth: true
            text: "Record Inputs"

            ToolTip {
                text: _name.text
                visible: _hoverHandler.hovered
                x: _hoverHandler.point.position.x - width / 2
                y: _hoverHandler.point.position.y - height - Style.dp(8)
            }

            HoverHandler {
                id: _hoverHandler
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            }
        }
    }

    Popup {
        id: _popup

        parent: Overlay.overlay

        anchors.centerIn: Overlay.overlay

        dim: true
        modal: true
        focus: true
        closePolicy: Popup.NoAutoClose

        ColumnLayout {
            id: _layout
            anchors.fill: parent

            RowLayout {
                Label {
                    text: "Press a key or button. Hold Esc to stop."
                }
                Label {
                    text: _listener ? _listener.currentInput : ""
                }
            }
            Button {
                actionId: _root.actionKey + ".cancel"
                objectName: "inputListenerCancel"
                text: "Cancel"
                Layout.alignment: Qt.AlignHCenter
                // The mouse hook hears a click before this button does; while the
                // pointer is on it the program holds the mouse stream back.
                HoverHandler { onHoveredChanged: _listener.setPointerOnCancel(hovered) }
                // Closing the popup ends the listening (the state machine
                // switches the listener off); nothing is recorded.
                onClicked: _popup.close()
            }
        }
    }
}
