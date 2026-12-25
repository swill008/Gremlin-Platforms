// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// What a Copy or a Make Active would do besides the stick's own settings, and what the user can
// choose about it (10 S69): outputs this PC doesn't have, modes it makes, what the actions do,
// programs and profiles with Link…, missing Logical Device inputs.
//
//   LibraryBefore { id: _before; title: "Before you copy"; onOutputsPicked: replan() }
//   _before.take(res)   ...   lib.copy(..., _before.choices())

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

ColumnLayout {
    id: _root

    objectName: "libraryBefore"

    property string title: ""
    // The answer of planCopy or planActive; null: none yet.
    property var plan: null
    // Also said in the box (a Restore has no list of its own for what won't come along).
    property var warnings: []
    // The outputs the user picked: "vJoy 2" -> "vJoy 1" (null: none).
    property var picked: null
    property var links: []

    readonly property var missing: plan ? (plan.missingLogical || []) : []
    // The outputs the bindings use that this PC doesn't have.
    readonly property var outputs: plan ? (plan.outputs || []).filter(o => !o.here) : []
    readonly property var lines: warnings.concat(linesOf(plan))

    // Another output was picked: what the plan says may change.
    signal outputsPicked()

    spacing: Style.dp(8)

    // library.page.create: the checkbox (shown only while inputs are missing).
    function setCreate(on) { _create.checked = on }

    function reset() {
        plan = null
        picked = null
        links = []
        _create.checked = true
    }

    function take(res) {
        plan = res
        // The same links again keep what the user linked already.
        var now = res && res.facts ? (res.facts.links || []) : []
        if (JSON.stringify(now) !== JSON.stringify(links))
            links = now
    }

    // For the next plan: only what changes it.
    function planChoices() {
        return { outputs: picked || {} }
    }

    function choices() {
        var to = {}
        for (var i = 0; i < outputs.length; i++)
            to[outputs[i].name] = outputs[i].to
        return {
            links: _links.chosen,
            outputs: Object.assign(to, picked || {}),
            createLogical: missing.length > 0 && _create.checked
        }
    }

    function linesOf(p) {
        if (!p)
            return []
        var out = []
        var made = p.makesModes || []
        for (var i = 0; i < made.length; i++) {
            var n = made[i].modes.length
            out.push("Makes " + n + (n === 1 ? " mode" : " modes")
                     + (made.length > 1 ? " in " + made[i].profile : "")
                     + ": " + made[i].modes.join(", "))
        }
        if ((p.otherDevices || []).length)
            out.push("Uses another device: " + p.otherDevices.join(", "))
        var osc = p.addsOsc || {}
        if ((osc.inputs || []).length)
            out.push("Will be added to OSC: " + osc.inputs.join(", "))
        if ((osc.targets || []).length)
            out.push("Send OSC targets that will be added: " + osc.targets.join(", "))
        return out.concat(p.facts ? (p.facts.does || []) : [])
    }

    function _pick(name, to) {
        var now = Object.assign({}, picked || {})
        now[name] = to
        picked = now
        outputsPicked()
    }

    Rectangle {
        objectName: "libraryBeforeBox"
        visible: _root.outputs.length + _root.lines.length > 0
        Layout.fillWidth: true
        implicitHeight: _box.implicitHeight + Style.dp(20)
        color: Style.bgWell
        border.color: Style.warn
        radius: Style.dp(4)

        ColumnLayout {
            id: _box
            anchors.fill: parent
            anchors.margins: Style.dp(10)
            spacing: Style.dp(4)

            Label {
                text: _root.title
                font.bold: true
                color: Style.fgStrong
            }
            Repeater {
                model: _root.outputs
                delegate: ColumnLayout {
                    id: _output
                    required property var modelData
                    // The last choice leaves the actions where they are.
                    readonly property var targets: modelData.choices.concat([modelData.name])
                    Layout.fillWidth: true
                    spacing: Style.dp(2)
                    Label {
                        objectName: "libraryBeforeOutputText"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: "•  " + _output.modelData.name + " isn't on this PC, and "
                              + (_output.modelData.actions === 1 ? "1 action sends" : _output.modelData.actions + " actions send")
                              + " to it."
                        color: Style.fg
                    }
                    RowLayout {
                        visible: _output.modelData.choices.length > 0
                        Layout.leftMargin: Style.dp(14)
                        spacing: Style.dp(10)
                        Label { text: "Send them to"; color: Style.fg }
                        ComboBox {
                            objectName: "libraryBeforeOutput:" + _output.modelData.name
                            id: _outputBox
                            // The names are the user's: never past this room (09 S196, T26);
                            // a longer one is cut with "…", the whole name in the tool tip.
                            Layout.maximumWidth: Style.dp(360)
                            ToolTip.visible: _outputHover.hovered && _outputShown.truncated
                            ToolTip.text: displayText
                            HoverHandler { id: _outputHover }
                            contentItem: Label {
                                id: _outputShown
                                leftPadding: Style.dp(12)
                                rightPadding: Style.dp(1)
                                text: _outputBox.displayText
                                elide: Text.ElideRight
                                verticalAlignment: Text.AlignVCenter
                                color: Style.fg
                            }
                            model: _output.targets.map(t => t === _output.modelData.name ? t + " (not on this PC)" : t)
                            currentIndex: _output.targets.indexOf(_output.modelData.to)
                            onActivated: (index) => _root._pick(_output.modelData.name, _output.targets[index])
                        }
                    }
                    Label {
                        objectName: "libraryBeforeShared"
                        visible: (_output.modelData.shared || 0) > 0
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(14)
                        wrapMode: Text.Wrap
                        text: "Other actions of this configuration use " + _output.modelData.to + " too, so two inputs may press the same button."
                        color: Style.fgMuted
                    }
                }
            }
            Repeater {
                model: _root.lines
                delegate: Label {
                    required property string modelData
                    objectName: "libraryBeforeLine"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: "•  " + modelData
                    color: Style.fg
                }
            }
        }
    }

    FileLinks {
        id: _links
        Layout.fillWidth: true
        links: _root.links
    }

    CheckBox {
        actionId: "library.page.create"
        onToggled: Window.window.act(actionId, { checked: checked })
        id: _create
        objectName: "libraryBeforeCreate"
        visible: _root.missing.length > 0
        checked: true
        text: _root.missing.length === 1
              ? "Create the Logical Device input that is missing here"
              : "Create the " + _root.missing.length + " Logical Device inputs that are missing here"
        ToolTip.visible: hovered
        ToolTip.text: _root.missing.join(", ")
    }
}
