// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// What a Copy or a Make Active would do besides the stick's own settings, and what the user can
// choose about it (10 S69): outputs this PC doesn't have, modes it makes, what the actions do,
// programs and profiles with Link…, missing Logical Device inputs.
//
// The Binding Flow Editor's box Before you insert "<name>" (16 S194-S197, FlowInsertBefore.qml)
// is its insert form: a plan with `testsModes` (FlowPlan::before_json) also lists the outputs
// other actions of the profile already use, each mode the flow tests that the profile lacks with
// **Create the mode that is missing here**, and each missing Logical Device input, OSC input and
// OSC target with its own **Create** box; its choices go out as `outputPicked` and
// `createToggled`.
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
    // Whose other actions use an output (16 S195: "profile" in the insert form).
    property string whose: "configuration"

    // The insert form: the plan of a flow (it has testsModes).
    readonly property bool insertForm: !!plan && plan.testsModes !== undefined
    readonly property var testsModes: insertForm ? (plan.testsModes || []) : []
    // The insert form's Create rows (16 S197; words D20-D22): {kind, name, line, on}.
    readonly property var createRows: insertForm ? _createRows(plan) : []
    // The OSC targets the flow names and holds no address for (no Create).
    readonly property var lostTargets: insertForm ? (plan.lostOscTargets || []) : []

    readonly property var missing: plan ? (plan.missingLogical || []) : []
    // The outputs the bindings use that this PC doesn't have; in the insert form also those
    // other actions of the profile already send to (16 S195).
    readonly property var outputs: plan ? (plan.outputs || []).filter(o => !o.here || (insertForm && (o.inUse || 0) > 0)) : []
    readonly property var lines: warnings.concat(linesOf(plan))

    // Another output was picked: what the plan says may change.
    signal outputsPicked()
    // The insert form: Send them to picked `to` for `name`; a Create box selected or cleared.
    signal outputPicked(string name, string to)
    signal createToggled(string what, bool on)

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

    // The choices of Send them to: the plan's, then the output itself (it leaves the actions
    // where they are), each once; the output is "(not on this PC)" only when it isn't here.
    function targetsOf(output) {
        var all = (output.choices || []).slice()
        if (all.indexOf(output.name) < 0)
            all.push(output.name)
        return all
    }

    function shownTarget(output, target) {
        return target === output.name && !output.here ? target + " (not on this PC)" : target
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
        // The insert form lists these as Create rows of their own.
        var osc = p.testsModes !== undefined ? {} : (p.addsOsc || {})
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
        outputPicked(name, to)
    }

    function _createRows(p) {
        var on = p.create || {}
        var out = []
        function add(kind, names, chosen, line) {
            for (var i = 0; i < names.length; i++)
                out.push({ kind: kind, name: names[i], line: line(names[i]),
                           on: (chosen || []).indexOf(names[i]) >= 0 })
        }
        var osc = p.addsOsc || {}
        add("logical", p.missingLogical || [], on.logical, n => "The Logical Device has no " + n + ".")
        add("oscInput", osc.inputs || [], on.oscInputs, n => "OSC has no input " + n + ".")
        add("oscTarget", osc.targets || [], on.oscTargets, n => "OSC has no target " + n + ".")
        return out
    }

    Rectangle {
        objectName: "libraryBeforeBox"
        visible: _root.outputs.length + _root.lines.length + _root.testsModes.length
                 + _root.createRows.length + _root.lostTargets.length > 0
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
                    readonly property var targets: _root.targetsOf(modelData)
                    Layout.fillWidth: true
                    spacing: Style.dp(2)
                    Label {
                        objectName: "libraryBeforeOutputText"
                        // Only for an output this PC doesn't have (an output in use is here).
                        visible: !_output.modelData.here
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: "•  " + _output.modelData.name + " isn't on this PC, and "
                              + (_output.modelData.actions === 1 ? "1 action sends" : _output.modelData.actions + " actions send")
                              + " to it."
                        color: Style.fg
                    }
                    Label {
                        objectName: "libraryBeforeShared"
                        // 16 S195: other actions use where they go; for an output in use that
                        // stays on its own vJoy, that vJoy.
                        visible: (_output.modelData.shared || 0) > 0
                                 || ((_output.modelData.inUse || 0) > 0 && _output.modelData.to === _output.modelData.name)
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: (_output.modelData.here ? "•  " : "")
                              + "Other actions of this " + _root.whose + " use " + _output.modelData.to
                              + " too, so two inputs may press the same button."
                        color: _output.modelData.here ? Style.fg : Style.fgMuted
                        Layout.leftMargin: _output.modelData.here ? 0 : Style.dp(14)
                    }
                    RowLayout {
                        visible: (_output.modelData.choices || []).length > 0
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
                            model: _output.targets.map(t => _root.shownTarget(_output.modelData, t))
                            currentIndex: _output.targets.indexOf(_output.modelData.to)
                            onActivated: (index) => _root._pick(_output.modelData.name, _output.targets[index])
                        }
                    }
                }
            }
            // 16 S196: a mode the flow tests that the profile lacks.
            Repeater {
                model: _root.testsModes
                delegate: ColumnLayout {
                    id: _mode
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Style.dp(2)
                    Label {
                        objectName: "libraryBeforeTestsMode"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: "•  It tests the mode " + _mode.modelData.mode + ", which this profile doesn't have."
                        color: Style.fg
                    }
                    CheckBox {
                        actionId: "flowEditor.insert.create"
                        objectName: "libraryBeforeCreateMode:" + _mode.modelData.mode
                        Layout.leftMargin: Style.dp(14)
                        checked: !!_mode.modelData.create
                        text: "Create the mode that is missing here"
                        onToggled: _root.createToggled(_mode.modelData.mode, checked)
                    }
                    Label {
                        objectName: "libraryBeforeModeUnder"
                        visible: !!_mode.modelData.create
                        Layout.leftMargin: Style.dp(14)
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: _mode.modelData.under ? "It will be made under " + _mode.modelData.under + "."
                                                    : "It will be made at the top."
                        color: Style.fgMuted
                    }
                }
            }
            // 16 S197, 09 S200: a Logical Device input, OSC input or OSC target the flow names.
            Repeater {
                model: _root.createRows
                delegate: RowLayout {
                    id: _made
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    Label {
                        objectName: "libraryBeforeMissing"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: "•  " + _made.modelData.line
                        color: Style.fg
                    }
                    CheckBox {
                        actionId: "flowEditor.insert.create"
                        objectName: "libraryBeforeCreate:" + _made.modelData.name
                        checked: !!_made.modelData.on
                        text: "Create"
                        onToggled: _root.createToggled(_made.modelData.name, checked)
                    }
                }
            }
            Repeater {
                model: _root.lostTargets
                delegate: Label {
                    required property string modelData
                    objectName: "libraryBeforeLostTarget"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: "•  OSC has no target " + modelData + ", and the flow doesn't hold its address, so it can't be created. Choose another target for its boxes after inserting."
                    color: Style.fg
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
        visible: _root.missing.length > 0 && !_root.insertForm
        checked: true
        text: _root.missing.length === 1
              ? "Create the Logical Device input that is missing here"
              : "Create the " + _root.missing.length + " Logical Device inputs that are missing here"
        ToolTip.visible: hovered
        ToolTip.text: _root.missing.join(", ")
    }
}
