// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style
import "value_helpers.js" as ValueHelpers
import "helpers.js" as Helpers

// Copy to Another Stick (10 S22-S25), as a page of the Library window: From, To (sticks
// plugged in now), What to copy, the profiles and modes, what won't copy, and what the copy
// does besides (S69).
Item {
    id: _page
    objectName: "libraryPage_copy"

    required property var lib
    property bool active: false
    property string title: "Copy to Another Stick"
    property string crumb: ""
    property string mainText: "Copy"
    property bool mainDanger: false
    readonly property bool mainEnabled: target !== null && ValueHelpers.trueKeys(parts).length > 0 && !!lib && !lib.busy
                                        && refused.length === 0 && (planned || !fromFile)
    property bool dirty: false
    signal done()

    property string sourceKey: ""
    // The source the old-layout sentence was said for (once, 16 S304).
    property string _saidFor: ""
    property string sourceDevice: ""
    property string fromText: ""
    property string sourceGuid: ""
    // From a device's current settings (S22) rather than a saved configuration.
    property bool isCurrent: false
    property var holds: []
    property var sticks: []
    // No {} here: a literal is a binding, and openFor() assigns it
    // (qt.qml.binding.removal). Set in Component.onCompleted; bindings read it guarded.
    property var parts: null
    property var modes: []
    property var warnings: []
    property bool planned: false
    // The configuration came as a device file: what it does is read before Copy can be pressed.
    property bool fromFile: false
    readonly property bool running: typeof backend !== "undefined" && !!backend && backend.gremlinActive === true
    // Why it can't be copied now (S71, 08 S118).
    readonly property string refused: running ? "The profile is running."
        : _before.plan ? _before.plan.refused : ""
    onRunningChanged: replan()
    onActiveChanged: if (active) replan()
    property int profileTicket: 0
    property int planTicket: 0

    readonly property var target: _to.currentIndex >= 0 && _to.currentIndex < sticks.length ? sticks[_to.currentIndex] : null

    // d: the window's details of a configuration, or of a device (its current settings: what
    // it holds and its modes come with the plan).
    function openFor(d) {
        if (!lib)
            return
        dirty = false
        isCurrent = d.kind === "device"
        sourceKey = d.key
        sourceDevice = d.deviceKey
        sourceGuid = d.guid || ""
        var label = isCurrent ? d.name : (d.title || d.name)
        fromText = isCurrent ? d.name + "  ›  current settings" : d.deviceName + "  ›  " + label
        crumb = isCurrent ? d.name : d.deviceName + " › " + label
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
        // Another stick first; the same stick last (putting an older configuration back).
        var pick = 0
        for (var k = 0; k < sticks.length; k++) {
            if (sticks[k].key !== sourceDevice) { pick = k; break }
        }
        _to.currentIndex = sticks.length ? pick : -1
        warnings = []
        planned = false
        askProfiles()
    }

    function askProfiles() {
        _profiles.clear()
        var guids = [sourceGuid]
        if (target)
            guids.push(target.guid)
        // The open profile always, selected (S23, D-10-PROFILES).
        profileTicket = lib.profilesUsing(guids, true)
    }

    // The window's actions for this page (library.page.target / part / mode / profile / create).
    function targetNames() { return sticks.map(s => s.label) }
    function setTarget(label) {
        var want = String(label).trim().toLowerCase()
        var at = targetNames().findIndex(n => n.toLowerCase() === want)
        if (at < 0)
            return { error: "No stick called '" + label + "'.", code: "not_found" }
        _to.currentIndex = at
        dirty = true
        askProfiles()
        return {}
    }
    function setPart(key, on) {
        if (holds.indexOf(key) < 0)
            return { error: "This configuration doesn't hold that part.", code: "refused" }
        var p = Object.assign({}, parts)
        p[key] = on
        parts = p
        dirty = true
        replan()
        return {}
    }
    function modeNames() { return modes.map(m => m.name) }
    function setMode(name, on) {
        var at = modes.findIndex(m => m.name === name)
        if (at < 0)
            return { error: "No mode called '" + name + "'.", code: "not_found" }
        var scroll = _modeScroll.contentY
        var list = modes.slice()
        list[at] = Object.assign({}, list[at], { checked: on })
        modes = list
        dirty = true
        keepModeScroll(scroll)
        replan()
        return {}
    }
    function profileNames() { return _profiles.names() }
    function setProfile(name, on) { return _profiles.setChecked(name, on) }
    function createShown() { return _before.missing.length > 0 }
    function setCreate(on) { _before.setCreate(on); return {} }

    function chosenModes() {
        var out = []
        for (var i = 0; i < modes.length; i++)
            if (modes[i].checked)
                out.push(modes[i].name)
        return out
    }
    // Current settings: what they hold and the modes with bindings in the selected profiles,
    // from the plan. True when that added modes (planned again with them).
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
    // The rows are made again after a checkbox: the list stays where it was scrolled.
    function keepModeScroll(at) {
        Qt.callLater(function() {
            _modeScroll.contentY = Math.max(0, Math.min(at, _modeScroll.contentHeight - _modeScroll.height))
        })
    }
    function replan() {
        if (!active || !target || !lib || sourceKey === "")
            return
        planned = false
        planTicket = lib.planCopy(sourceKey, target.key, ValueHelpers.trueKeys(parts), _profiles.chosen(), chosenModes(),
                                  _before.planChoices())
    }
    function accept() {
        lib.copy(sourceKey, target.key, ValueHelpers.trueKeys(parts), _profiles.chosen(), chosenModes(), _before.choices())
    }

    Connections {
        target: _page.lib
        function onResult(res) {
            if (res.op === "profiles" && res.ticket === _page.profileTicket) {
                _profiles.take(res.profiles)
                _page.replan()
            } else if (res.op === "copy" && !res.ok && res.old_layout) {
                // ONE-TIME (OT-8): the source configuration is in the old layout (Copy and
                // Restore, 10 S69, S85): the update window opens with it, and the plan is made
                // again once it is converted (16 S303, S304).
                var main = Helpers.mainWindow()
                if (main) {
                    main.convertOne(res.path || "", function(done) {
                        if (done)
                            _page.replan()
                        else
                            main.sayOldLayout(res.path || "", _page.Window.window)
                    })
                }
            } else if (res.op === "planCopy" && res.ticket === _page.planTicket) {
                if (res.ok && _page.isCurrent && _page.takeCurrent(res))
                    return
                if (!res.ok && res.old_layout && _page._saidFor !== _page.sourceKey) {
                    // The plan refuses an old source (10 S69, S85): said once, with Update Files…
                    // (16 S304).
                    _page._saidFor = _page.sourceKey
                    var said = Helpers.mainWindow()
                    if (said)
                        said.sayOldLayout(res.path || "", _page.Window.window)
                }
                _page.warnings = res.ok ? (res.warnings || []) : [res.error]
                _before.take(res.ok ? res : null)
                _page.planned = true
            }
        }
    }

    ScrollView {
        anchors.fill: parent
        // The scroll bar stands beside the content, in sight while there is more below.
        rightPadding: Style.dp(14)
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
                Label { objectName: "libraryCopyFrom"; text: _page.fromText; font.bold: true; color: Style.fgStrong }
                Label { text: "To"; color: Style.fgSoft }
                ComboBox {
                    id: _to
                    objectName: "libraryCopyTo"
                    Layout.fillWidth: true
                    model: _page.sticks.map(s => s.label)
                    property string actionId: "library.page.target"
                    onActivated: (i) => Window.window.act(actionId, { value: model[i] })
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: _page.sticks.length ? "Connected sticks come first. A copy onto one that isn't connected takes effect when it's reconnected." : "There's no stick to copy to yet. Plug one in and it appears here."
                font.pixelSize: Style.dp(12)
                color: _page.sticks.length ? Style.fgMuted : Style.warn
            }

            SectionHeading { text: "What to copy"; Layout.fillWidth: true; Layout.topMargin: Style.dp(4) }
            Flow {
                Layout.fillWidth: true
                spacing: Style.dp(12)
                Repeater {
                    model: _page.lib ? _page.lib.partList : []
                    delegate: CheckBox {
                        actionId: "library.page.part"
                        required property var modelData
                        objectName: "libraryCopyPart_" + modelData.key
                        text: modelData.label
                        enabled: _page.holds.indexOf(modelData.key) >= 0
                        checked: (_page.parts || {})[modelData.key] === true
                        onToggled: Window.window.act(actionId, { part: modelData.label, checked: checked })
                    }
                }
            }

            ColumnLayout {
                visible: (_page.parts || {})["bindings"] === true
                Layout.fillWidth: true
                Layout.leftMargin: Style.dp(24)
                spacing: Style.dp(2)
                LibraryProfiles {
                    id: _profiles
                    Layout.fillWidth: true
                    heading: "Bindings go into these profiles"
                    onChanged: { _page.dirty = true; _page.replan() }
                }
                Label {
                    visible: _page.modes.length > 0
                    text: "Modes"
                    color: Style.fgSoft
                }
                // The modes wrap; above about four lines they scroll in a box of their own
                // (10 S23), so the page keeps its width and Copy stays in view.
                Rectangle {
                    objectName: "libraryCopyModeBox"
                    readonly property bool scrolls: _modeFlow.implicitHeight > Style.dp(122)
                    visible: _page.modes.length > 0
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
                        ScrollBar.vertical: ScrollBar {}
                        Flow {
                            id: _modeFlow
                            width: _modeScroll.width - Style.dp(14)
                            spacing: Style.dp(12)
                            Repeater {
                                model: _page.modes
                                delegate: CheckBox {
                                    actionId: "library.page.mode"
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
                                    onToggled: Window.window.act(actionId, { mode: modelData.name, checked: checked })
                                }
                            }
                        }
                    }
                }
            }

            Label {
                objectName: "libraryCopyChecking"
                visible: _page.lib !== null && _page.lib.planning
                text: "Checking…"
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
            // What won't copy (S23, S34).
            LibraryWarnings {
                objectName: "libraryCopyWarnings"
                readonly property var all: _profiles.notes.concat(_page.warnings)
                lines: all
                title: all.length === 1 ? "1 thing won't copy" : all.length + " things won't copy"
            }
            LibraryBefore {
                id: _before
                Layout.fillWidth: true
                title: "Before you copy"
                onOutputsPicked: { _page.dirty = true; _page.replan() }
            }
            Label {
                objectName: "libraryCopyRefused"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                visible: _page.refused.length > 0
                text: _page.refused
                color: Style.warn
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                visible: _page.target !== null
                text: (_page.target ? _page.target.name : "") + "'s settings are replaced. The program keeps an autosave of them first, and Undo puts everything back."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }

    // library.profiles.selectAll (the window declares it, it asks the open page).
    function profilesSelectAll() { _profiles.selectAll() }
    Component.onCompleted: {
        parts = {}
    }
}
