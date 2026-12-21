// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

Popup {
    required property var win
    readonly property var _model: win._model

    // The model says the capture is done (a press heard, or cancelled).
    Connections {
        target: _model
        function onCaptureDone(ok) {
            _pressPopup.close()
            if (ok)
                win._commit()
        }
    }
    id: _pressPopup
    objectName: "sensitivityPressPopup"
    parent: Overlay.overlay
    anchors.centerIn: Overlay.overlay
    width: Math.min(Style.dp(360), win.width - Style.dp(24))
    dim: true
    modal: true
    focus: true
    closePolicy: Popup.NoAutoClose
    onAboutToShow: win._model.startCapture()
    onOpened: _escCatcher.forceActiveFocus()
    // Closed some other way (the window closing): stop listening.
    onClosed: {
        _escHold.stop()
        if (win._model.capturing)
            win._model.cancelCapture()
    }

    // Esc held 1 s cancels (a tap does nothing; auto-repeat is ignored).
    // Read through the window's focus: the model hears only the input
    // modules' claimed buttons and keys.
    Timer {
        id: _escHold
        objectName: "sensitivityEscHold"
        interval: 1000
        repeat: false
        onTriggered: {
            if (win._model.capturing)
                win._model.cancelCapture()
            _pressPopup.close()
        }
    }

    contentItem: Item {
        id: _escCatcher
        objectName: "sensitivityEscCatcher"
        focus: true
        implicitWidth: _pressColumn.implicitWidth
        implicitHeight: _pressColumn.implicitHeight

        Keys.onPressed: function(event) {
            if (event.key !== Qt.Key_Escape)
                return
            event.accepted = true
            if (!event.isAutoRepeat && !_escHold.running)
                _escHold.start()
        }
        Keys.onReleased: function(event) {
            if (event.key !== Qt.Key_Escape)
                return
            event.accepted = true
            if (!event.isAutoRepeat)
                _escHold.stop()
        }
        ColumnLayout {
            id: _pressColumn
            width: parent.width
            Label {
                id: _prompt
                objectName: "sensitivityPressPrompt"
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: "Press a key or button. To stop, hold Esc."
            }
            Button {
                actionId: "sensitivity.press.cancel"
                objectName: "sensitivityPressCancel"
                text: "Cancel"
                Layout.alignment: Qt.AlignHCenter
                // Closing the popup stops the capture (onClosed).
                onClicked: win.act("press.cancel")
            }
        }
    }
}
