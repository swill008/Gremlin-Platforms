// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style
import "window_actions.js" as WindowActions

// Asks whether a setup imported as a new device is for the stick plugged in now
// (03 S153). It waits until the main window shows, no profile runs and no other
// popup is open. Esc is Not Now.
Dialog {
    id: _dlg
    objectName: "importedSetupDialog"
    title: "Apply the imported setup?"
    anchors.centerIn: Overlay.overlay
    width: Math.min(parent ? parent.width - Style.dp(40) : Style.dp(560), Style.dp(560))
    modal: true
    closePolicy: Popup.CloseOnEscape

    // ImportedSetup: next(), answer(apply), changed.
    property var setups: null
    property bool windowShown: false
    property bool running: false

    property string question: ""
    property string fileLine: ""

    // The devices may have changed since the last look.
    property bool _look: true
    readonly property bool _free: windowShown && !running
                                  && !(Overlay.overlay && Overlay.overlay.visible)
    on_FreeChanged: Qt.callLater(_ask)
    Component.onCompleted: Qt.callLater(_ask)

    function _ask() {
        if (!_look || !_free || !setups)
            return
        _look = false
        var found = setups.next()
        if (found.length !== 2)
            return
        question = found[0]
        fileLine = found[1]
        open()
    }

    // Another stick may wait too. A setup that couldn't be applied is asked about
    // again only after the devices change.
    function _answer(apply) {
        Qt.callLater(function() {
            if (_dlg.setups.answer(apply)) {
                _dlg._look = true
                _dlg._ask()
            }
        })
    }
    onAccepted: _answer(true)
    onRejected: _answer(false)

    // | The question's actions (13 S118-S127), declared while it is open.
    property string _actions: ""
    function act(id) { return Commands.runOwn(_actions, id, ({})) }
    onOpened: {
        _actions = Commands.openWindow(_dlg, "importedSetup")
        Commands.defineActions(_actions, [
            { id: "importedSetup.apply", text: "Apply", args: [], enabled: function() { return true },
              reason: function() { return "" }, run: function() { _dlg.accept(); return {} } },
            { id: "importedSetup.notNow", text: "Not Now", args: [], enabled: function() { return true },
              reason: function() { return "" }, run: function() { _dlg.reject(); return {} } }
        ])
    }
    onClosed: _actions = WindowActions.closeWindow(_actions)
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)

    Connections {
        target: _dlg.setups
        function onChanged() {
            _dlg._look = true
            Qt.callLater(_dlg._ask)
        }
    }

    contentItem: ColumnLayout {
        spacing: Style.dp(8)

        Label {
            objectName: "importedSetupQuestion"
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: _dlg.question
            color: Style.fg
        }
        Label {
            objectName: "importedSetupFile"
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: _dlg.fileLine
            font.pixelSize: Style.dp(12)
            color: Style.fgMuted
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: "The program keeps an autosave in the Device Library first."
            font.pixelSize: Style.dp(12)
            color: Style.fgMuted
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            Layout.topMargin: Style.dp(12)
            spacing: Style.dp(8)

            Button {
                objectName: "importedSetupNotNow"
                actionId: "importedSetup.notNow"
                text: "Not Now"
                onClicked: _dlg.act(actionId)
            }
            Button {
                objectName: "importedSetupApply"
                actionId: "importedSetup.apply"
                text: "Apply"
                highlighted: true
                onClicked: _dlg.act(actionId)
            }
        }
    }
}
