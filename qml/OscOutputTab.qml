// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Config
import Gremlin.Device
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm
import "control_menu.js" as ControlMenu

// OSC Module Setup's "Output" tab (D-09-OSC-OUTPUT, D-09-OSC-TABS,
// D-09-OSC-COMPANION): OSC output, Reply to sender and the targets Send OSC
// and feedback send to, with Add Companion and the Companion setup check
// (09 S144). Each change is written to OSC's file at once.
Flickable {
    id: _root
    objectName: "oscOutputTab"

    required property OscServerModel server

    // Companion setup check (09 S144): only reads and reports.
    // The Rust OscCompanionCheck (Gremlin.Backend); lives as long as this tab.
    readonly property OscCompanionCheck _check: OscCompanionCheck {}

    // The action list (13 S119): this part's actions, declared under the
    // window's token (the window sets `_actions`); gone when it unloads.
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_root.Window.window, "moduleSetup.osc.output", [
            { id: "moduleSetup.osc.output.enable", text: "OSC output", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "Output on or off." }],
              checked: function() { return !!server.outputEnabled },
              run: function(a) { server.setValue("output_enabled", !!a.on) } },
            { id: "moduleSetup.osc.output.replyToSender", text: "Reply to sender", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              checked: function() { return !!server.replyToSender },
              run: function(a) { server.setValue("reply_to_sender", !!a.on) } },
            { id: "moduleSetup.osc.output.addCompanion", text: "Add Companion", page: "moduleSetup",
              run: function() { server.addCompanionTarget() } },
            { id: "moduleSetup.osc.output.checkCompanion", text: "Check Companion setup", page: "moduleSetup",
              run: function() { _check.run() } },
            { id: "moduleSetup.osc.output.editTarget", text: "Edit", page: "moduleSetup",
              args: [_targetArg()],
              run: function(a) { _targetForm.edit(_targetNamed(a.target)) } },
            { id: "moduleSetup.osc.output.removeTarget", text: "Remove", page: "moduleSetup",
              args: [_targetArg()], destructive: true, undoable: true,
              run: function(a) { _askRemoveTarget(_targetNamed(a.target)) } },
            { id: "moduleSetup.osc.output.saveTarget", text: "Save Target", page: "moduleSetup",
              args: [{ name: "name", type: "string", required: false, about: "The target's name (else the box's text)." },
                     { name: "host", type: "string", required: false, about: "IP address or computer name (else the box's text)." },
                     { name: "port", type: "string", required: false, about: "The port (else the box's text)." }],
              run: function(a) {
                  if (a.name !== undefined) _targetName.text = String(a.name)
                  if (a.host !== undefined) _targetHost.text = String(a.host)
                  if (a.port !== undefined) _targetPort.text = String(a.port)
                  _targetForm.submit()
              } },
            { id: "moduleSetup.osc.output.cancelTarget", text: "Cancel", page: "moduleSetup",
              enabled: function() { return _targetForm.editId.length > 0 },
              reason: function() { return "No target is being edited." },
              run: function() { _targetForm.reset() } }
        ])
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }

    function _targetArg() {
        return { name: "target", type: "string", required: true, about: "The target's name.",
                 choices: function() { return (server.targets || []).map(function(t) { return t.name }) } }
    }

    function _targetNamed(name) {
        var all = (server.targets || []).filter(function(t) { return t.name === String(name) })
        if (all.length !== 1)
            throw new Error((all.length ? "bad_args" : "not_found") + ": No single target called '" + name + "'.")
        return all[0]
    }

    // The Remove question for one target (the Remove button and its action).
    function _askRemoveTarget(target) {
        // The callback runs from the question's context: take the form along.
        var form = _targetForm
        Confirm.ask(_root, {
            title: "Remove target " + target.name + "?",
            text: "Any Send OSC actions and feedback rows that "
                  + "use it will be left without a target.",
            undoable: true,
            action: "Remove Target",
            onAccept: function() {
                _root.server.removeTarget(target.id)
                if (form.editId === target.id)
                    form.reset()
            }
        })
    }

    Component.onCompleted: _declareActions()
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    clip: true
    contentWidth: width
    contentHeight: _column.implicitHeight + Style.dp(24)
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar {
        policy: _root.contentHeight > _root.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
    }

    // The Device Mapping Editor's small outline button.
    component SmallButton: Rectangle {
        id: _small
        property alias text: _smallText.text
        // The action this button runs (13 S119); the user of the button sets it.
        property string actionId: ""
        readonly property alias hovered: _smallArea.containsMouse
        signal clicked()
        implicitWidth: _smallText.implicitWidth + Style.dp(14)
        implicitHeight: Style.dp(24)
        radius: Style.dp(4)
        color: _smallArea.containsMouse ? Style.bgSelected : Style.clear
        border.color: Style.line
        Label {
            id: _smallText
            anchors.centerIn: parent
            font.pixelSize: Style.dp(12)
            color: Style.fg
        }
        MouseArea {
            id: _smallArea
            property string actionId: _small.actionId
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: _small.clicked()
        }
    }

    ColumnLayout {
        id: _column
        x: Style.dp(14)
        y: Style.dp(12)
        width: _root.width - Style.dp(28)
        spacing: Style.dp(10)

        SectionHeading {
            text: "Output"
            Layout.fillWidth: true
        }

        CheckBox {
            actionId: "moduleSetup.osc.output.enable"
            objectName: "oscOutputEnabled"
            text: "OSC output (Send OSC actions and feedback)"
            checked: _root.server.outputEnabled
            onClicked: _root.server.setValue("output_enabled", checked)
        }

        CheckBox {
            actionId: "moduleSetup.osc.output.replyToSender"
            objectName: "oscReplyToSender"
            text: "Reply to sender"
            checked: _root.server.replyToSender
            onClicked: _root.server.setValue("reply_to_sender", checked)
            PointerTip {
                text: "The \"Reply\" target sends to the computer that "
                      + "sent the last OSC message."
                show: parent.hovered
            }
        }

        // The targets, in a card with its header row.
        Rectangle {
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(8)
            color: Style.bgCard
            border.color: Style.lineStrong
            border.width: 1
            radius: Style.dp(8)
            implicitHeight: _targets.implicitHeight + Style.dp(16)

            ColumnLayout {
                id: _targets
                anchors {
                    left: parent.left
                    right: parent.right
                    top: parent.top
                    margins: Style.dp(8)
                }
                spacing: Style.dp(4)

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(6)
                    Label {
                        text: "Targets"
                        font.pixelSize: Style.dp(13)
                        font.bold: true
                        color: Style.fgStrong
                        Layout.fillWidth: true
                    }
                    SmallButton {
                        actionId: "moduleSetup.osc.output.addCompanion"
                        objectName: "oscAddCompanion"
                        text: "Add Companion"
                        onClicked: _root.server.addCompanionTarget()
                        PointerTip {
                            text: "Adds the target \"Companion\" (127.0.0.1:12321), "
                                  + "Bitfocus Companion on this PC."
                            show: parent.hovered
                        }
                    }
                    SmallButton {
                        actionId: "moduleSetup.osc.output.checkCompanion"
                        objectName: "oscCheckCompanion"
                        text: "Check Companion setup"
                        onClicked: _check.run()
                        PointerTip {
                            text: "Checks, line by line, what Companion needs "
                                  + "from OSC here. It doesn't change anything."
                            show: parent.hovered
                        }
                    }
                }

                // The check's result: one line each, OK or what to change.
                Repeater {
                    model: _check.lines
                    delegate: RowLayout {
                        id: _checkRow
                        required property var modelData
                        required property int index
                        objectName: "oscCheckLine" + index
                        Layout.fillWidth: true
                        spacing: Style.dp(6)
                        Label {
                            objectName: "oscCheckMark" + _checkRow.index
                            text: !_checkRow.modelData.ok ? "Fix"
                                  : _checkRow.modelData.warn ? "Check" : "OK"
                            font.bold: true
                            color: !_checkRow.modelData.ok ? Style.dangerText
                                   : _checkRow.modelData.warn ? Style.warn : Style.okText
                            Layout.preferredWidth: Style.dp(44)
                            Layout.alignment: Qt.AlignTop
                        }
                        Label {
                            objectName: "oscCheckText" + _checkRow.index
                            text: _checkRow.modelData.fix
                                  ? _checkRow.modelData.label + " " + _checkRow.modelData.fix
                                  : _checkRow.modelData.label
                            color: Style.fg
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                    }
                }

                EmptyState {
                    objectName: "oscTargetsEmpty"
                    visible: _root.server.targets.length === 0
                    text: "No targets yet. Fill in the form below and choose Add Target."
                    Layout.fillWidth: true
                }

                Repeater {
                    model: _root.server.targets
                    delegate: Rectangle {
                        id: _row
                        required property var modelData
                        required property int index
                        objectName: "oscTarget" + index
                        Layout.fillWidth: true
                        implicitHeight: Style.dp(34)
                        radius: Style.dp(4)
                        color: _rowHover.hovered ? Style.bgRaised : Style.clear
                        HoverHandler { id: _rowHover }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Style.dp(6)
                            anchors.rightMargin: Style.dp(4)
                            spacing: Style.dp(6)
                            Label {
                                objectName: "oscTargetName" + _row.index
                                text: _row.modelData.name
                                font.bold: true
                                color: Style.fg
                                Layout.preferredWidth: Style.dp(140)
                                elide: Text.ElideRight
                            }
                            Label {
                                objectName: "oscTargetAddress" + _row.index
                                text: _row.modelData.host + ":" + _row.modelData.port
                                font.family: Style.monoFont
                                color: Style.fgMuted
                                Layout.fillWidth: true
                                elide: Text.ElideMiddle
                            }
                            Button {
                                actionId: "moduleSetup.osc.output.editTarget"
                                objectName: "oscTargetEdit" + _row.index
                                text: "Edit"
                                implicitHeight: Style.dp(28)
                                onClicked: _targetForm.edit(_row.modelData)
                            }
                            DangerButton {
                                actionId: "moduleSetup.osc.output.removeTarget"
                                objectName: "oscTargetRemove" + _row.index
                                text: "Remove"
                                implicitHeight: Style.dp(28)
                                onClicked: _root._askRemoveTarget(_row.modelData)
                            }
                        }
                    }
                }

                // Add a target, or change the one being edited.
                RowLayout {
                    id: _targetForm
                    property string editId: ""
                    spacing: Style.dp(6)
                    Layout.fillWidth: true
                    Layout.topMargin: Style.dp(4)

                    function edit(target) {
                        editId = target.id
                        _targetName.text = target.name
                        _targetHost.text = target.host
                        _targetPort.text = String(target.port)
                        _targetName.forceActiveFocus()
                    }
                    function reset() {
                        editId = ""
                        _targetName.text = ""
                        _targetHost.text = ""
                        _targetPort.text = "8000"
                    }
                    function submit() {
                        var done = editId.length
                            ? _root.server.editTarget(editId, _targetName.text,
                                                      _targetHost.text, _targetPort.text)
                            : _root.server.addTarget(_targetName.text, _targetHost.text,
                                                     _targetPort.text)
                        if (done)
                            reset()
                    }

                    JGTextField {
                        id: _targetName
                        objectName: "oscTargetNameField"
                        placeholderText: "Name"
                        selectByMouse: true
                        Layout.preferredWidth: Style.dp(140)
                        onAccepted: _targetForm.submit()
                    }
                    JGTextField {
                        id: _targetHost
                        objectName: "oscTargetHostField"
                        placeholderText: "IP address or computer name"
                        selectByMouse: true
                        Layout.fillWidth: true
                        onAccepted: _targetForm.submit()
                    }
                    JGTextField {
                        id: _targetPort
                        objectName: "oscTargetPortField"
                        text: "8000"
                        selectByMouse: true
                        inputMethodHints: Qt.ImhDigitsOnly
                        Layout.preferredWidth: Style.dp(90)
                        onAccepted: _targetForm.submit()
                    }
                    Button {
                        actionId: "moduleSetup.osc.output.saveTarget"
                        objectName: "oscTargetSave"
                        text: _targetForm.editId.length ? "Save Target" : "Add Target"
                        implicitHeight: Style.dp(28)
                        onClicked: _targetForm.submit()
                    }
                    Button {
                        actionId: "moduleSetup.osc.output.cancelTarget"
                        objectName: "oscTargetCancel"
                        visible: _targetForm.editId.length > 0
                        text: "Cancel"
                        implicitHeight: Style.dp(28)
                        onClicked: _targetForm.reset()
                    }
                }
            }
        }
    }
}
