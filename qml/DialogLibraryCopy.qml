// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// Copy to Another Stick (10 S22-S25): From, To (sticks plugged in now),
// What to copy, the profiles and modes, what won't copy, and what the copy does besides (S69).
Dialog {
    id: _dlg
    objectName: "libraryCopyDialog"
    title: "Copy to Another Stick"
    anchors.centerIn: Overlay.overlay
    width: Math.min(parent ? parent.width - Style.dp(40) : Style.dp(660), Style.dp(660))
    height: Math.min(implicitHeight, parent ? parent.height - Style.dp(20) : implicitHeight)
    modal: true

    property var lib: null
    property string sourceKey: ""
    property string sourceDevice: ""
    property string fromText: ""
    property string sourceGuid: ""
    // From a device's current settings (S22) rather than a saved setup.
    property bool isCurrent: false
    property var holds: []
    property var sticks: []
    // No {} here: a literal is a binding, and openFor() assigns it
    // (qt.qml.binding.removal). Set in Component.onCompleted; bindings
    // read it guarded.
    property var parts: null
    property var profiles: []
    property var modes: []
    property var warnings: []
    // 10 S34: the profiles that can't be read are named and left unchanged.
    readonly property var shownWarnings: profiles.filter(p => p.problem.length > 0)
                                                 .map(p => p.name + " can't be read, so it stays as it is.")
                                                 .concat(warnings)
    property bool planned: false
    // The setup came as a device file: what it does is read before Copy can be pressed.
    property bool fromFile: false
    readonly property bool running: typeof backend !== "undefined" && !!backend && backend.gremlinActive === true
    // Why it can't be copied now (S71, 08 S118).
    readonly property string refused: running ? "The profile is running."
        : _before.plan ? _before.plan.refused : ""
    onRunningChanged: replan()
    property int profileTicket: 0
    property int planTicket: 0

    readonly property var target: _to.currentIndex >= 0 && _to.currentIndex < sticks.length ? sticks[_to.currentIndex] : null

    // d: the window's details of a saved setup, or of a device (its
    // current settings: what it holds and its modes come with the plan).
    function openFor(d) {
        if (!lib)
            return
        isCurrent = d.kind === "device"
        sourceKey = d.key
        sourceDevice = d.deviceKey
        sourceGuid = d.guid || ""
        fromText = isCurrent ? d.name + "  ›  current settings" : d.deviceName + "  ›  " + d.name
        fromFile = d.origin === "pack"
        _before.reset()
        holds = isCurrent ? lib.partList.map(p => p.key) : (d.holds || [])
        var m = []
        for (var i = 0; i < (d.modes || []).length; i++)
            m.push({ name: d.modes[i], checked: true })
        modes = m
        var defaults = lib.settings().default_parts || []
        var p = {}
        for (var j = 0; j < lib.partList.length; j++) {
            var key = lib.partList[j].key
            p[key] = holds.indexOf(key) >= 0 && defaults.indexOf(key) >= 0
        }
        parts = p
        sticks = lib.copyTargets()
        // Another stick first; the same stick last (putting an older setup back).
        var pick = 0
        for (var k = 0; k < sticks.length; k++) {
            if (sticks[k].key !== sourceDevice) { pick = k; break }
        }
        _to.currentIndex = sticks.length ? pick : -1
        warnings = []
        planned = false
        askProfiles()
        open()
    }

    function askProfiles() {
        profiles = []
        var guids = [sourceGuid]
        if (target)
            guids.push(target.guid)
        // The open profile always, ticked (S23, D-10-PROFILES).
        profileTicket = lib.profilesUsing(guids, true)
    }

    function chosenParts() {
        var out = []
        for (var k in parts)
            if (parts[k])
                out.push(k)
        return out
    }
    function chosenProfiles() {
        var out = []
        for (var i = 0; i < profiles.length; i++)
            // The open profile that was never saved has path "" (S33).
            if (profiles[i].checked && (profiles[i].path.length || profiles[i].open))
                out.push(profiles[i].path)
        return out
    }
    function chosenModes() {
        var out = []
        for (var i = 0; i < modes.length; i++)
            if (modes[i].checked)
                out.push(modes[i].name)
        return out
    }
    // Current settings: what they hold and the modes with bindings in the
    // ticked profiles, from the plan. True when that added modes (planned
    // again with them).
    function takeCurrent(res) {
        if (res.holds) {
            holds = res.holds
            var p = Object.assign({}, parts)
            for (var k in p)
                p[k] = p[k] && holds.indexOf(k) >= 0
            parts = p
        }
        var list = modes.slice()
        var added = false
        var found = res.sourceModes || []
        for (var i = 0; i < found.length; i++) {
            if (!list.some(m => m.name === found[i])) {
                list.push({ name: found[i], checked: true })
                added = true
            }
        }
        if (!added)
            return false
        modes = list
        replan()
        return true
    }
    // The rows are made again after a tick: the list stays where it was scrolled.
    function keepModeScroll(at) {
        Qt.callLater(function() {
            _modeScroll.contentY = Math.max(0, Math.min(at, _modeScroll.contentHeight - _modeScroll.height))
        })
    }
    function replan() {
        if (!visible || !target || !lib)
            return
        planned = false
        planTicket = lib.planCopy(sourceKey, target.key, chosenParts(), chosenProfiles(), chosenModes(),
                                  _before.planChoices())
    }

    Connections {
        target: _dlg.lib
        function onResult(res) {
            if (res.op === "profiles" && res.ticket === _dlg.profileTicket) {
                var list = []
                for (var i = 0; i < (res.profiles || []).length; i++) {
                    var p = res.profiles[i]
                    list.push({ name: p.name, path: p.path, open: p.open === true, problem: p.problem || "", checked: p.open === true })
                }
                _dlg.profiles = list
                _dlg.replan()
            } else if (res.op === "planCopy" && res.ticket === _dlg.planTicket) {
                if (res.ok && _dlg.isCurrent && _dlg.takeCurrent(res))
                    return
                _dlg.warnings = res.ok ? (res.warnings || []) : [res.error]
                _before.take(res.ok ? res : null)
                _dlg.planned = true
            }
        }
    }

    ScrollView {
        anchors.fill: parent
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: parent.width
            spacing: Style.dp(8)

            GridLayout {
                columns: 2
                Layout.fillWidth: true
                columnSpacing: Style.dp(16)
                Label { text: "From"; color: Style.fgSoft }
                Label { objectName: "libraryCopyFrom"; text: _dlg.fromText; font.bold: true; color: Style.fgStrong }
                Label { text: "To"; color: Style.fgSoft }
                ComboBox {
                    id: _to
                    objectName: "libraryCopyTo"
                    Layout.fillWidth: true
                    model: _dlg.sticks.map(s => s.label)
                    onActivated: _dlg.askProfiles()
                }
            }
            Label {
                text: _dlg.sticks.length ? "Connected sticks come first. A copy onto one that isn't connected takes effect when it's reconnected." : "There's no stick to copy to yet. Plug one in and it appears here."
                font.pixelSize: Style.dp(12)
                color: _dlg.sticks.length ? Style.fgMuted : Style.warn
            }

            SectionHeading { text: "What to copy"; Layout.fillWidth: true; Layout.topMargin: Style.dp(4) }
            Flow {
                Layout.fillWidth: true
                spacing: Style.dp(12)
                Repeater {
                    model: _dlg.lib ? _dlg.lib.partList : []
                    delegate: CheckBox {
                        required property var modelData
                        objectName: "libraryCopyPart_" + modelData.key
                        text: modelData.label
                        enabled: _dlg.holds.indexOf(modelData.key) >= 0
                        checked: (_dlg.parts || {})[modelData.key] === true
                        onToggled: {
                            var p = Object.assign({}, _dlg.parts)
                            p[modelData.key] = checked
                            _dlg.parts = p
                            _dlg.replan()
                        }
                    }
                }
            }

            ColumnLayout {
                visible: (_dlg.parts || {})["bindings"] === true
                Layout.fillWidth: true
                Layout.leftMargin: Style.dp(24)
                spacing: Style.dp(2)
                RowLayout {
                    Layout.fillWidth: true
                    Label { text: "Bindings go into these profiles"; color: Style.fgSoft; Layout.fillWidth: true }
                    Button {
                        text: "Tick All"
                        flat: true
                        font.pixelSize: Style.dp(12)
                        onClicked: {
                            // A profile that can't be read stays unticked (10 S34).
                            _dlg.profiles = _dlg.profiles.map(p => Object.assign({}, p, { checked: p.problem.length === 0 }))
                            _dlg.replan()
                        }
                    }
                }
                Repeater {
                    model: _dlg.profiles
                    delegate: CheckBox {
                        required property var modelData
                        required property int index
                        text: modelData.name + (modelData.open ? "  (open)" : "") + (modelData.problem.length > 0 ? "  (can't be read: left as it is)" : "")
                        // Named and left unchanged when it can't be read (10 S34).
                        enabled: modelData.problem.length === 0
                        ToolTip.visible: hovered && modelData.problem.length > 0
                        ToolTip.text: modelData.problem
                        checked: modelData.checked
                        onToggled: {
                            var list = _dlg.profiles.slice()
                            list[index] = Object.assign({}, list[index], { checked: checked })
                            _dlg.profiles = list
                            _dlg.replan()
                        }
                    }
                }
                Label {
                    visible: _dlg.profiles.length === 0
                    text: "Reading the profiles…"
                    font.pixelSize: Style.dp(12)
                    color: Style.fgMuted
                }
                Label {
                    text: "Profiles that aren't open are changed and saved, and History keeps each save."
                    font.pixelSize: Style.dp(12)
                    color: Style.fgMuted
                }
                Label {
                    visible: _dlg.modes.length > 0
                    text: "Modes"
                    color: Style.fgSoft
                }
                // The modes wrap; above about four lines they scroll in a box of their
                // own (10 S23), so the window keeps its width and Copy stays in view.
                Rectangle {
                    objectName: "libraryCopyModeBox"
                    readonly property bool scrolls: _modeFlow.implicitHeight > Style.dp(122)
                    visible: _dlg.modes.length > 0
                    Layout.fillWidth: true
                    implicitHeight: Math.min(_modeFlow.implicitHeight, Style.dp(122)) + Style.dp(12)
                    color: "transparent"
                    border.width: scrolls ? 1 : 0
                    border.color: Style.line
                    Flickable {
                        id: _modeScroll
                        objectName: "libraryCopyModeScroll"
                        anchors.fill: parent
                        anchors.margins: Style.dp(6)
                        contentWidth: width
                        contentHeight: _modeFlow.implicitHeight
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar {
                            policy: _modeScroll.contentHeight > _modeScroll.height + 1
                                    ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
                        }
                        Flow {
                            id: _modeFlow
                            width: _modeScroll.width - Style.dp(14)
                            spacing: Style.dp(12)
                            Repeater {
                                model: _dlg.modes
                                delegate: CheckBox {
                                    required property var modelData
                                    required property int index
                                    objectName: "libraryCopyMode:" + modelData.name
                                    text: modelData.name
                                    // The spacing is the room between the lines.
                                    topPadding: 0
                                    bottomPadding: 0
                                    implicitHeight: Style.dp(20)
                                    checked: modelData.checked
                                    // A mode reached with Tab scrolls into view.
                                    onActiveFocusChanged: {
                                        if (!activeFocus)
                                            return
                                        if (y < _modeScroll.contentY)
                                            _modeScroll.contentY = y
                                        else if (y + height > _modeScroll.contentY + _modeScroll.height)
                                            _modeScroll.contentY = y + height - _modeScroll.height
                                    }
                                    onToggled: {
                                        var at = _modeScroll.contentY
                                        var list = _dlg.modes.slice()
                                        list[index] = Object.assign({}, list[index], { checked: checked })
                                        _dlg.modes = list
                                        _dlg.keepModeScroll(at)
                                        _dlg.replan()
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Label {
                objectName: "libraryCopyChecking"
                visible: _dlg.lib !== null && _dlg.lib.planning
                text: "Checking…"
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
            // What won't copy (S23).
            Rectangle {
                objectName: "libraryCopyWarnings"
                visible: _dlg.shownWarnings.length > 0
                Layout.fillWidth: true
                implicitHeight: _warn.implicitHeight + Style.dp(20)
                color: Style.bgWell
                border.color: Style.warn
                radius: Style.dp(4)
                ColumnLayout {
                    id: _warn
                    anchors.fill: parent
                    anchors.margins: Style.dp(10)
                    spacing: Style.dp(2)
                    RowLayout {
                        Text { text: ""; font.family: Style.iconFont; color: Style.warn }
                        Label {
                            text: _dlg.shownWarnings.length === 1 ? "1 thing won't copy" : _dlg.shownWarnings.length + " things won't copy"
                            font.bold: true
                            color: Style.fgStrong
                        }
                    }
                    Repeater {
                        model: _dlg.shownWarnings
                        delegate: Label {
                            required property var modelData
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            text: "•  " + modelData
                            font.pixelSize: Style.dp(12)
                            color: Style.fg
                        }
                    }
                }
            }
            LibraryBefore {
                id: _before
                Layout.fillWidth: true
                title: "Before you copy"
                onOutputsPicked: _dlg.replan()
            }
            Label {
                objectName: "libraryCopyRefused"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                visible: _dlg.refused.length > 0
                text: _dlg.refused
                color: Style.warn
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                visible: _dlg.target !== null
                text: (_dlg.target ? _dlg.target.name : "") + "'s settings are replaced. The program keeps an autosave of them first, and Undo puts everything back."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }

    footer: DialogButtonBox {
        Button { text: "Cancel"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
        Button {
            objectName: "libraryCopyGo"
            text: "Copy"
            highlighted: true
            enabled: _dlg.target !== null && _dlg.chosenParts().length > 0 && _dlg.lib && !_dlg.lib.busy
                     && _dlg.refused.length === 0 && (_dlg.planned || !_dlg.fromFile)
            DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
        }
    }
    onAccepted: lib.copy(sourceKey, target.key, chosenParts(), chosenProfiles(), chosenModes(), _before.choices())

    Component.onCompleted: {
        parts = {}
    }
}
