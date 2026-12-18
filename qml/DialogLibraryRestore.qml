// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style

// Restore to This Stick (10 S48, S69): where the bindings go, what else it does, and the
// question. Not a delete: the shared red question is for deletes (01 S140).
Dialog {
    id: _dlg
    objectName: "libraryRestoreDialog"
    anchors.centerIn: Overlay.overlay
    width: Math.min(parent ? parent.width - Style.dp(40) : Style.dp(620), Style.dp(620))
    height: Math.min(implicitHeight, parent ? parent.height - Style.dp(20) : implicitHeight)
    modal: true

    property var lib: null
    property string sourceKey: ""
    property int planTicket: 0
    // The plan's answer; null while it is worked out.
    property var plan: null
    readonly property bool running: typeof backend !== "undefined" && !!backend && backend.gremlinActive === true
    readonly property string refused: running ? "The profile is running."
        : !plan ? "" : !plan.ok ? plan.error : plan.refused

    // d: the window's details of a saved setup.
    function openFor(d) {
        if (!lib)
            return
        sourceKey = d.key
        title = "Restore “" + d.name + "” to " + d.deviceName + "?"
        _before.reset()
        open()
        replan()
    }

    function replan() {
        if (!visible || !lib)
            return
        plan = null
        planTicket = lib.planRestore(sourceKey, _before.planChoices())
    }

    onRunningChanged: replan()

    Connections {
        target: _dlg.lib
        function onResult(res) {
            if (res.op !== "planRestore" || res.ticket !== _dlg.planTicket)
                return
            _dlg.plan = res
            _before.take(res.ok ? res : null)
        }
    }

    ScrollView {
        anchors.fill: parent
        contentWidth: availableWidth
        clip: true

        Column {
            width: parent.width
            spacing: Style.dp(8)

            Label {
                objectName: "libraryRestoreText"
                width: parent.width
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: !_dlg.plan ? "Checking…" : _dlg.plan.ok ? (_dlg.plan.notes || []).join(" ") : ""
                visible: text.length > 0
                color: Style.fg
            }
            LibraryBefore {
                id: _before
                width: parent.width
                title: "Before you restore"
                warnings: _dlg.plan && _dlg.plan.ok ? (_dlg.plan.warnings || []) : []
                onOutputsPicked: _dlg.replan()
            }
            Label {
                objectName: "libraryRestoreRefused"
                width: parent.width
                visible: _dlg.refused.length > 0
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: _dlg.refused
                color: Style.warn
            }
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                text: "The program keeps an autosave of the stick first, and Edit › Undo puts everything back."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }

    footer: DialogButtonBox {
        Button { text: "Cancel"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
        Button {
            objectName: "libraryRestoreDialogGo"
            text: "Restore"
            enabled: !!_dlg.plan && !_dlg.refused.length && !!_dlg.lib && !_dlg.lib.busy
            DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
        }
    }
    onAccepted: lib.restoreToStick(sourceKey, _before.choices())
}
