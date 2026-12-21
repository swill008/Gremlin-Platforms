// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

// Change vJoy Output (10 S30-S32), as a page of the Library window: a stick keeps its
// bindings; only the vJoy they send to changes, one row per vJoy it sends to.
Item {
    id: _page
    objectName: "libraryPage_output"

    required property var lib
    property bool active: false
    property string title: "Change vJoy Output"
    property string crumb: ""
    property string mainText: "Change"
    property bool mainDanger: false
    readonly property bool mainEnabled: anyChange && !!lib && !lib.busy
    property bool dirty: false
    signal done()

    property string key: ""
    property string name: ""
    property string guid: ""
    // From the plan: [{vjoy, inputs, to, changes}], the vJoy numbers to pick from, and the
    // stick that sends to a target vJoy now.
    property var rows: []
    property var vjoys: []
    // No {} for other and moves: a literal is a binding, and openFor() assigns them
    // (qt.qml.binding.removal). Set in Component.onCompleted; bindings read them guarded.
    property var other: null
    property var moves: null
    property var warnings: []
    property int profileTicket: 0
    property int planTicket: 0

    readonly property bool anyChange: rows.some(r => r.changes === true)

    onActiveChanged: if (active) replan()

    function openFor(d) {
        if (!lib)
            return
        dirty = false
        key = d.deviceKey
        name = d.kind === "setup" ? d.deviceName : d.name
        crumb = name
        guid = d.guid || ""
        rows = []
        vjoys = []
        other = {}
        moves = {}
        warnings = []
        _swapOther.checked = false
        _profiles.clear()
        // The open profile always, ticked (S30, D-10-PROFILES).
        profileTicket = lib.profilesUsing([guid], true)
    }

    function replan() {
        if (!active || !lib || key === "")
            return
        planTicket = lib.planOutput(key, moves, _swapOther.checked, _profiles.chosen())
    }
    function accept() {
        lib.changeOutput(key, moves, _swapOther.checked && _swapOther.visible, _profiles.chosen())
    }
    // A row's choices: the vJoys that exist, and the one it sends to now.
    function choices(vjoy) {
        var out = vjoys.slice()
        if (out.indexOf(vjoy) < 0)
            out.push(vjoy)
        return out.sort((a, b) => a - b)
    }
    function move(vjoy, to) {
        var m = Object.assign({}, moves)
        m[String(vjoy)] = to
        moves = m
        dirty = true
        replan()
    }

    Connections {
        target: _page.lib
        function onResult(res) {
            if (res.op === "profiles" && res.ticket === _page.profileTicket) {
                _profiles.take(res.profiles)
                _page.replan()
            } else if (res.op === "planOutput" && res.ticket === _page.planTicket) {
                if (!res.ok) {
                    _page.warnings = [res.error]
                    return
                }
                _page.rows = res.rows || []
                // S30: only the vJoy devices that exist.
                _page.vjoys = _page.lib.vjoyNumbers()
                // The sticks that send to a target vJoy now ([{guid, name, vjoy, to, inputs}]),
                // each with its own from and to (S30).
                _page.other = { text: _page.lib.alsoMoveText(res.others || []) }
                _page.warnings = res.warnings || []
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

            Label {
                objectName: "libraryOutputLead"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: _page.name + " keeps its bindings. Only where they send changes."
                color: Style.fg
            }

            LibraryProfiles {
                id: _profiles
                Layout.fillWidth: true
                heading: "Change it in these profiles"
                onChanged: { _page.dirty = true; _page.replan() }
            }

            ColumnLayout {
                objectName: "libraryOutputRows"
                spacing: Style.dp(6)
                RowLayout {
                    spacing: Style.dp(12)
                    Label { Layout.preferredWidth: Style.dp(150); text: "Sends to"; font.pixelSize: Style.dp(12); color: Style.fgMuted }
                    Item { Layout.preferredWidth: Style.dp(16) }
                    Label { text: "Send to"; font.pixelSize: Style.dp(12); color: Style.fgMuted }
                }
                Repeater {
                    model: _page.rows
                    delegate: RowLayout {
                        id: _vrow
                        required property var modelData
                        spacing: Style.dp(12)
                        Label {
                            Layout.preferredWidth: Style.dp(150)
                            text: "vJoy " + _vrow.modelData.vjoy + " (" + _vrow.modelData.inputs + " inputs)"
                            color: Style.fg
                        }
                        Label { Layout.preferredWidth: Style.dp(16); text: "→"; color: Style.fg }
                        ComboBox {
                            Layout.preferredWidth: Style.dp(150)
                            objectName: "libraryOutputTo_" + _vrow.modelData.vjoy
                            readonly property var numbers: _page.choices(_vrow.modelData.vjoy)
                            model: numbers.map(n => "vJoy " + n)
                            currentIndex: numbers.indexOf(_vrow.modelData.to)
                            onActivated: (i) => _page.move(_vrow.modelData.vjoy, numbers[i])
                        }
                        Label {
                            text: _vrow.modelData.changes ? "changes" : "stays"
                            font.pixelSize: Style.dp(12)
                            color: _vrow.modelData.changes ? Style.infoText : Style.fgMuted
                        }
                    }
                }
            }
            Label {
                visible: _page.rows.length === 0
                text: _profiles.profiles.length ? "None of the profiles you ticked use a vJoy for this stick." : "Reading the profiles…"
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }

            Label {
                objectName: "libraryOutputChecking"
                visible: _page.lib !== null && _page.lib.planning
                text: "Checking…"
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
            // Its text wraps: it can name several sticks (S30).
            RowLayout {
                Layout.fillWidth: true
                visible: ((_page.other || {}).text || "").length > 0
                spacing: 0
                CheckBox {
                    property string actionId: "library.page.swapOther"
                    id: _swapOther
                    objectName: "libraryOutputSwapOther"
                    Layout.alignment: Qt.AlignTop
                    // Read by screen readers; shown by the label beside it.
                    property string label: (_page.other || {}).text || ""
                    Accessible.name: label
                    onToggled: Window.window.act(actionId, { checked: checked })
                }
                Label {
                    objectName: "libraryOutputSwapOtherText"
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignVCenter
                    wrapMode: Text.Wrap
                    text: _swapOther.label
                    color: Style.fg
                    MouseArea {
                        property string noAction: "Its label toggles the check box beside it."
                        anchors.fill: parent
                        onClicked: { _swapOther.toggle(); _swapOther.toggled() }
                    }
                }
            }

            LibraryWarnings {
                objectName: "libraryOutputWarnings"
                title: "Check these"
                lines: _profiles.notes.concat(_page.warnings)
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "The program keeps an autosave of each stick that changes first, and Undo puts them back."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }

    // library.page.profile and library.page.swapOther (the window declares them).
    function profileNames() { return _profiles.names() }
    function setProfile(name, on) { return _profiles.setChecked(name, on) }
    function swapOtherShown() { return ((other || {}).text || "").length > 0 }
    function setSwapOther(on) {
        _swapOther.checked = on
        dirty = true
        replan()
        return {}
    }

    // library.profiles.tickAll (the window declares it, it asks the open page).
    function profilesTickAll() { _profiles.tickAll() }
    Component.onCompleted: {
        other = {}
        moves = {}
    }
}
