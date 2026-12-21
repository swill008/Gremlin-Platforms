// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

// Swap with Another Stick (10 S26-S29), as a page of the Library window: two sticks plugged in
// now trade the ticked parts; warnings for both directions.
Item {
    id: _page
    objectName: "libraryPage_swap"

    required property var lib
    property bool active: false
    property string title: "Swap with Another Stick"
    property string crumb: ""
    property string mainText: "Swap"
    property bool mainDanger: false
    readonly property bool mainEnabled: second !== null && chosenParts().length > 0 && !!lib && !lib.busy
    property bool dirty: false
    signal done()

    property string firstKey: ""
    property string firstName: ""
    property string firstGuid: ""
    property var sticks: []
    // No {} here: a literal is a binding, and openFor() assigns it
    // (qt.qml.binding.removal). Set in Component.onCompleted; bindings read it guarded.
    property var parts: null
    property var warnings: []
    property int profileTicket: 0
    property int planTicket: 0

    readonly property var second: _other.currentIndex >= 0 && _other.currentIndex < sticks.length ? sticks[_other.currentIndex] : null

    onActiveChanged: if (active) replan()

    function openFor(d) {
        if (!lib)
            return
        dirty = false
        firstKey = d.deviceKey
        firstName = d.kind === "setup" ? d.deviceName : d.name
        crumb = firstName
        firstGuid = d.guid || ""
        // The other sticks plugged in now; never the same stick (S29).
        sticks = lib.connectedSticks().filter(s => s.key !== firstKey)
        _other.currentIndex = sticks.length ? 0 : -1
        var defaults = lib.settings().default_parts || []
        var p = {}
        for (var j = 0; j < lib.partList.length; j++)
            p[lib.partList[j].key] = defaults.indexOf(lib.partList[j].key) >= 0
        parts = p
        warnings = []
        askProfiles()
    }

    // The window's actions for this page (library.page.target / part / profile).
    function targetNames() { return sticks.map(s => s.label) }
    function setTarget(label) {
        var want = String(label).trim().toLowerCase()
        var at = targetNames().findIndex(n => n.toLowerCase() === want)
        if (at < 0)
            return { error: "No stick called '" + label + "'.", code: "not_found" }
        _other.currentIndex = at
        dirty = true
        askProfiles()
        return {}
    }
    function setPart(key, on) {
        var p = Object.assign({}, parts)
        p[key] = on
        parts = p
        dirty = true
        replan()
        return {}
    }
    function profileNames() { return _profiles.names() }
    function setProfile(name, on) { return _profiles.setChecked(name, on) }

    function askProfiles() {
        _profiles.clear()
        var guids = [firstGuid]
        if (second)
            guids.push(second.guid)
        // The open profile always, ticked (S27, D-10-PROFILES).
        profileTicket = lib.profilesUsing(guids, true)
    }
    function chosenParts() {
        var out = []
        for (var k in parts)
            if (parts[k])
                out.push(k)
        return out
    }
    function replan() {
        if (!active || !second || !lib || firstKey === "")
            return
        planTicket = lib.planSwap(firstKey, second.key, chosenParts(), _profiles.chosen())
    }
    function accept() {
        lib.swap(firstKey, second.key, chosenParts(), _profiles.chosen())
    }

    Connections {
        target: _page.lib
        function onResult(res) {
            if (res.op === "profiles" && res.ticket === _page.profileTicket) {
                _profiles.take(res.profiles)
                _page.replan()
            } else if (res.op === "planSwap" && res.ticket === _page.planTicket) {
                _page.warnings = res.ok ? (res.warnings || []) : [res.error]
            }
        }
    }

    ScrollView {
        anchors.fill: parent
        // The scroll bar stands beside the content, in sight while there is more below.
        rightPadding: Style.dp(14)
        contentWidth: availableWidth
        ScrollBar.vertical.policy: contentHeight > availableHeight ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
        clip: true

        ColumnLayout {
            width: parent.width
            spacing: Style.dp(8)

            RowLayout {
                Layout.fillWidth: true
                spacing: Style.dp(10)
                Label { objectName: "librarySwapFirst"; text: _page.firstName; font.bold: true; color: Style.fgStrong }
                Text { text: "\uf130"; font.family: Style.iconFont; font.pixelSize: Style.dp(16); color: Style.info }
                ComboBox {
                    id: _other
                    objectName: "librarySwapOther"
                    Layout.fillWidth: true
                    model: _page.sticks.map(s => s.label)
                    property string actionId: "library.page.target"
                    onActivated: (i) => Window.window.act(actionId, { value: model[i] })
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: _page.sticks.length ? "Both sticks must be plugged in. Each one gets the other's settings." : "There's no other stick plugged in right now."
                font.pixelSize: Style.dp(12)
                color: _page.sticks.length ? Style.fgMuted : Style.warn
            }

            SectionHeading { text: "What trades places"; Layout.fillWidth: true; Layout.topMargin: Style.dp(4) }
            Flow {
                Layout.fillWidth: true
                spacing: Style.dp(12)
                Repeater {
                    model: _page.lib ? _page.lib.partList : []
                    delegate: CheckBox {
                        property string actionId: "library.page.part"
                        required property var modelData
                        objectName: "librarySwapPart_" + modelData.key
                        text: modelData.label
                        checked: (_page.parts || {})[modelData.key] === true
                        onToggled: Window.window.act(actionId, { part: modelData.label, checked: checked })
                    }
                }
            }

            LibraryProfiles {
                id: _profiles
                visible: (_page.parts || {})["bindings"] === true
                Layout.fillWidth: true
                Layout.leftMargin: Style.dp(24)
                heading: "Swap bindings in these profiles"
                onChanged: { _page.dirty = true; _page.replan() }
            }

            Label {
                objectName: "librarySwapChecking"
                visible: _page.lib !== null && _page.lib.planning
                text: "Checking…"
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
            LibraryWarnings {
                objectName: "librarySwapWarnings"
                title: "Some settings have nowhere to go"
                lines: _profiles.notes.concat(_page.warnings)
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "The program keeps an autosave of each stick first, and Undo puts both back."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }

    Component.onCompleted: {
        parts = {}
    }
}
