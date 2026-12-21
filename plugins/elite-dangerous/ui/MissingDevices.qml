// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The missing-devices line (15, gripe list 2 item 8): an amber line "N devices these keybinds use
// are not plugged in: A, B" with a Details... button. Details shows which devices and how many
// commands use each, and what Elite itself wrote in BindingLoadingErrors.log, in plain words
// (the raw line is in a tooltip). Elite skips a keybinds file it can't fully load, which is why
// binds seem to vanish. Hidden when nothing is missing and the log has no lines.
//
//   MissingDevices { missing: [{name, vid, pid, perArea}]; log: [{raw, plain, kind, params}];
//                    check: the whole device_check result (missingNow, logPresent, logModified,
//                    keybindsModified, stale) }
//
// A "Missing devices" log line lists each device Elite did not find: what it is (joystick, Xbox-style
// controller), your own device that matches it, how many commands use it with up to 3 examples,
// and a Show in Hardware link (signal showInHardware(row); action
// plugin.eliteDangerous.missing.showInHardware {row}; 15 S43).
//
// detailsOpen is true while the Details window is open (the window's Esc must wait for it).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Item {
    id: _root
    objectName: "eliteMissingDevices"

    property var missing: []
    property var log: []
    // The whole device_check result: Gremlin's own check of the current keybinds (missingNow) and
    // the dates of Elite's report and of the keybinds.
    property var check: ({})
    onCheckChanged: _checkedAt = new Date()
    property var _checkedAt: new Date()
    readonly property bool detailsOpen: _popup.opened

    readonly property var _now: _asList((check || {}).missingNow)
    readonly property var _missing: _now.length > 0 ? _now : (missing || [])
    readonly property var _log: log || []
    // 15 S48: sticks behind vJoy that are not plugged in ({name, vjoys, commands, examples, row}),
    // and the names of what was checked and is there ("Keyboard, Mouse, vJoy 1 and vJoy 2").
    readonly property var _sticks: _asList((check || {}).missingSticks)
    readonly property var _present: _asList((check || {}).presentChecked)

    // How many commands use a device: a plain number, or per area ({area: n} / [{count}]).
    function commandsOf(device) {
        var pa = device.perArea
        if (pa === undefined || pa === null)
            return device.commands === undefined ? 0 : device.commands
        if (typeof pa === "number")
            return pa
        var total = 0
        if (typeof pa === "object" && typeof pa.length === "number") {
            for (var i = 0; i < pa.length; i++)
                total += typeof pa[i] === "number" ? pa[i] : (pa[i].count || 0)
        } else {
            for (var k in pa)
                total += typeof pa[k] === "number" ? pa[k] : (pa[k].count || 0)
        }
        return total
    }

    // S52: Elite's load report as its own line above or below the live warning: yellow with
    // Dismiss until it is dismissed, then grey and quiet ("(seen)") with Details only.
    readonly property bool _hasReport: _log.length > 0 || !!(check && check.logSignature)
    readonly property bool _seen: !!(check && check.logSeen)
    readonly property bool _live: _missing.length > 0 || _sticks.length > 0
    signal dismissReport()
    readonly property string _reportText: {
        var when = check && check.logModified
            ? Qt.formatDateTime(new Date(check.logModified * 1000), "d MMM yyyy") : ""
        if (_seen)
            return qsTr("Elite's last load report: %1 (seen).").arg(when)
        return when.length > 0
            ? qsTr("Elite reported problems loading your keybinds on %1.").arg(when)
            : qsTr("Elite reported problems loading your keybinds.")
    }

    readonly property string _summary: {
        var names = _missing.map(d => d.name).concat(_sticks.map(d => d.name))
        return (names.length === 1
            ? qsTr("1 device these keybinds use is not plugged in: %1")
            : qsTr("%1 devices these keybinds use are not plugged in: %2").arg(names.length))
            .arg(names.join(", "))
    }

    visible: _live || _hasReport || _now.length > 0
    Layout.fillWidth: true
    implicitHeight: _lines.implicitHeight

    // Show in Hardware: closes Details and asks the window to scroll to and highlight the row of
    // that device (its Elite name, e.g. "GamePad" or "231D0200") in the Hardware section.
    signal showInHardware(string row)
    onShowInHardware: _popup.close()

    // The Elite names of the devices the log says were not found (for the action's row list).
    /// A list from the program arrives as an array-like object, not a JS Array: Array.isArray
    /// is false for it, so copy it into one.
    function _asList(v) {
        return v && typeof v === "object" && typeof v.length === "number"
            ? Array.prototype.slice.call(v) : []
    }

    // Devices missing now, then the log's devices the keybinds still use; each once.
    function notFoundRows() {
        var rows = []
        function add(r) { if (r && rows.indexOf(r) < 0) rows.push(r) }
        for (var n = 0; n < _now.length; n++)
            add(_now[n].row)
        for (var m = 0; m < _sticks.length; m++)
            add(_sticks[m].row)
        for (var i = 0; i < _log.length; i++) {
            var ps = _log[i].kind === "missing_devices" ? _asList(_log[i].params) : []
            for (var j = 0; j < ps.length; j++)
                if (ps[j] && ps[j].row && ps[j].used_now !== false)
                    add(ps[j].row)
        }
        return rows
    }

    // Card title: your matching device with Elite's name, else what it is.
    function deviceTitle(d) {
        if (d.matched)
            return d.matched + "  (Elite: " + d.raw + ")"
        if (d.kind === "stick")
            return qsTr("A joystick (Elite: %1), not connected now").arg(d.raw)
        if (d.kind === "gamepad")
            return qsTr("Xbox-style controller")
        return d.name || d.raw
    }

    function examplesText(d) {
        var ex = _asList(d.examples)
        var n = d.count === undefined ? commandsOf(d) : d.count
        var head = n === 1 ? qsTr("1 command uses it") : qsTr("%1 commands use it").arg(n)
        return ex.length > 0 ? head + ": " + ex.join(", ") + (n > ex.length ? " \u2026" : "") : head
    }

    // "vJoy 1", "vJoy 1 and vJoy 2", "vJoy 1, vJoy 2 and vJoy 3".
    function joinAnd(items) {
        if (items.length < 2)
            return items.join("")
        return items.slice(0, -1).join(", ") + qsTr(" and ") + items[items.length - 1]
    }

    // A stick card's second line (S48): "42 Elite commands use it, through vJoy 1 and vJoy 2."
    function stickText(d) {
        var vj = _asList(d.vjoys).map(n => qsTr("vJoy %1").arg(n))
        var n = d.commands === undefined ? 0 : d.commands
        var head = n === 1 ? qsTr("1 Elite command uses it") : qsTr("%1 Elite commands use it").arg(n)
        return head + (vj.length > 0 ? qsTr(", through %1.").arg(joinAnd(vj)) : ".")
    }

    function _cap(t) { return t.length > 0 ? t.charAt(0).toUpperCase() + t.slice(1) : t }

    function dateText(secs, withYear) {
        return Qt.formatDateTime(new Date(secs * 1000), withYear ? "d MMM yyyy, hh:mm" : "d MMM, hh:mm")
    }

    // The log as plain bullets: [{text, sub}], the same line once.
    function logBullets() {
        var out = [], seen = {}
        function add(text, sub) {
            if (!text || seen[text + "\n" + sub])
                return
            seen[text + "\n" + sub] = true
            out.push({ text: text, sub: sub })
        }
        for (var i = 0; i < _log.length; i++) {
            var ln = _log[i]
            var ds = ln.kind === "missing_devices"
                ? _asList(ln.params).filter(d => d && typeof d === "object" && d.sentence) : []
            if (ds.length === 0) {
                add(ln.plain && ln.plain.length > 0 ? ln.plain : ln.raw, "")
                continue
            }
            for (var j = 0; j < ds.length; j++) {
                var d = ds[j]
                if (d.used_now === false) {
                    var who = d.kind === "stick" ? qsTr("A joystick (Elite: %1)").arg(d.raw) : _cap(d.kindText)
                    add(qsTr("%1 was missing.").arg(who), qsTr("Your keybinds no longer use it."))
                } else {
                    add(d.sentence, "")
                }
            }
        }
        return out
    }

    function showDetails() { _popup.open() }
    function hideDetails() { _popup.close() }

    ColumnLayout {
        id: _lines
        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(6)

        // The live warning: devices these keybinds use that are not plugged in now. No Dismiss.
        Rectangle {
            visible: _root._live
            Layout.fillWidth: true
            implicitHeight: _row.implicitHeight + Style.dp(20)
            color: Style.bgWell
            border.color: Style.warn
            border.width: 1
            radius: Style.dp(4)
            RowLayout {
                id: _row
                anchors.fill: parent
                anchors.margins: Style.dp(10)
                spacing: Style.dp(8)
                Text { text: "\uf33a"; font.family: Style.iconFont; color: Style.warn }
                Label {
                    objectName: "eliteMissingText"
                    Layout.fillWidth: true
                    text: _root._summary
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: Style.fgStrong
                }
                Button {
                    objectName: "eliteMissingDetails"
                    actionId: "plugin.eliteDangerous.missing.details"
                    text: qsTr("Details\u2026")
                    onClicked: _root.showDetails()
                }
            }
        }

        // Elite's load report (S52): yellow with Dismiss; grey and quiet once seen.
        Rectangle {
            objectName: _root._seen ? "eliteReportSeen" : "eliteReportNew"
            visible: _root._hasReport
            Layout.fillWidth: true
            implicitHeight: _reportRow.implicitHeight + Style.dp(20)
            color: Style.bgWell
            border.color: _root._seen ? Style.line : Style.warn
            border.width: 1
            radius: Style.dp(4)
            RowLayout {
                id: _reportRow
                anchors.fill: parent
                anchors.margins: Style.dp(10)
                spacing: Style.dp(8)
                Text {
                    visible: !_root._seen
                    text: "\uf33a"; font.family: Style.iconFont; color: Style.warn
                }
                Label {
                    objectName: "eliteReportText"
                    Layout.fillWidth: true
                    text: _root._reportText
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: _root._seen ? Style.fgMuted : Style.fgStrong
                }
                Button {
                    objectName: "eliteReportDetails"
                    actionId: "plugin.eliteDangerous.missing.details"
                    text: qsTr("Details\u2026")
                    onClicked: _root.showDetails()
                }
                Button {
                    objectName: "eliteReportDismiss"
                    visible: !_root._seen
                    actionId: "plugin.eliteDangerous.report.dismiss"
                    text: qsTr("Dismiss")
                    onClicked: _reload.dismissReport()
                }
            }
        }
    }

    Popup {
        id: _popup
        objectName: "eliteMissingPopup"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        padding: Style.dp(24)
        readonly property real _maxH: (parent ? parent.height : Style.dp(800)) - Style.dp(40)
        width: Math.min(Style.dp(720), (parent ? parent.width : Style.dp(760)) - Style.dp(40))
        height: Math.min(_maxH, _col.implicitHeight + _close.implicitHeight + Style.dp(16) + 2 * padding)
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: Rectangle { color: Style.background; border.color: Style.line; border.width: 1 }

        contentItem: ColumnLayout {
            spacing: Style.dp(16)

            ScrollView {
                id: _scroll
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true
                ListWheel { target: _scroll.contentItem }  // S44

                ColumnLayout {
                    id: _col
                    width: _scroll.availableWidth
                    spacing: Style.dp(12)

                    Label {
                        Layout.fillWidth: true
                        font.bold: true
                        font.pixelSize: Style.dp(20)
                        color: Style.fgStrong
                        text: qsTr("Missing devices")
                    }

                    // --- Not plugged in now ---
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: Style.dp(6)
                        Label {
                            Layout.fillWidth: true
                            font.bold: true
                            font.capitalization: Font.AllUppercase
                            color: Style.fgMuted
                            text: qsTr("Not plugged in now")
                        }
                        Label {
                            objectName: "eliteMissingChecked"
                            color: Style.fgMuted
                            text: qsTr("checked %1").arg(Qt.formatDateTime(_root._checkedAt, "hh:mm"))
                        }
                    }
                    Label {
                        visible: _root._now.length > 0 || _root._sticks.length > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fg
                        text: qsTr("Elite won't load these keybinds until these are plugged in or moved.")
                    }
                    Label {
                        objectName: "eliteMissingNone"
                        visible: _root._now.length === 0 && _root._sticks.length === 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fg
                        text: qsTr("Every device these keybinds use is plugged in.")
                    }
                    Repeater {
                        model: _root._now
                        delegate: Rectangle {
                            id: _card
                            required property var modelData
                            required property int index
                            objectName: "eliteMissingCard_" + index
                            Layout.fillWidth: true
                            implicitHeight: _cardRow.implicitHeight + Style.dp(28)
                            color: Style.bgWell
                            border.color: Style.line
                            border.width: 1
                            radius: Style.dp(6)
                            RowLayout {
                                id: _cardRow
                                anchors.fill: parent
                                anchors.margins: Style.dp(14)
                                spacing: Style.dp(14)
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: Style.dp(6)
                                    Label {
                                        objectName: "eliteNotFoundText_" + _card.index
                                        Layout.fillWidth: true
                                        text: _root.deviceTitle(_card.modelData)
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font.bold: true
                                        color: Style.fgStrong
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        text: _root.examplesText(_card.modelData)
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: Style.fgMuted
                                    }
                                }
                                Button {
                                    objectName: "eliteShowInHardware_" + _card.index
                                    Layout.alignment: Qt.AlignBottom
                                    actionId: "plugin.eliteDangerous.missing.showInHardware"
                                    text: qsTr("Show in Hardware")
                                    onClicked: _root.showInHardware(_card.modelData.row)
                                }
                            }
                        }
                    }
                    Repeater {
                        model: _root._sticks
                        delegate: Rectangle {
                            id: _stick
                            required property var modelData
                            required property int index
                            objectName: "eliteMissingStickCard_" + index
                            Layout.fillWidth: true
                            implicitHeight: _stickRow.implicitHeight + Style.dp(28)
                            color: Style.bgWell
                            border.color: Style.line
                            border.width: 1
                            radius: Style.dp(6)
                            RowLayout {
                                id: _stickRow
                                anchors.fill: parent
                                anchors.margins: Style.dp(14)
                                spacing: Style.dp(14)
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: Style.dp(6)
                                    Label {
                                        objectName: "eliteMissingStickText_" + _stick.index
                                        Layout.fillWidth: true
                                        text: qsTr("%1: not plugged in.").arg(_stick.modelData.name)
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font.bold: true
                                        color: Style.fgStrong
                                    }
                                    Label {
                                        objectName: "eliteMissingStickUse_" + _stick.index
                                        Layout.fillWidth: true
                                        text: _root.stickText(_stick.modelData)
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: Style.fgMuted
                                    }
                                }
                                Button {
                                    objectName: "eliteShowStickInHardware_" + _stick.index
                                    Layout.alignment: Qt.AlignBottom
                                    actionId: "plugin.eliteDangerous.missing.showInHardware"
                                    text: qsTr("Show in Hardware")
                                    onClicked: _root.showInHardware(_stick.modelData.row)
                                }
                            }
                        }
                    }
                    Label {
                        objectName: "eliteMissingPresent"
                        visible: _root._present.length > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        text: qsTr("%1: present.").arg(_root.joinAnd(_root._present))
                    }
                    Label {
                        visible: _root._now.length > 0 || _root._sticks.length > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        text: qsTr("Plug it in, or use Hardware to move its binds to another device.")
                    }

                    Rectangle { Layout.fillWidth: true; Layout.topMargin: Style.dp(6); height: 1; color: Style.line }

                    // --- Elite's last load report ---
                    RowLayout {
                        Layout.fillWidth: true
                        Label {
                            Layout.fillWidth: true
                            font.bold: true
                            font.capitalization: Font.AllUppercase
                            color: Style.fgMuted
                            text: qsTr("Elite's last load report")
                        }
                        Label {
                            objectName: "eliteMissingLogTime"
                            visible: !!(_root.check && _root.check.logModified)
                            color: Style.fgMuted
                            text: visible ? _root.dateText(_root.check.logModified, true) : ""
                        }
                    }
                    Rectangle {
                        objectName: "eliteMissingStale"
                        visible: !!(_root.check && _root.check.stale && _root.check.logModified)
                        Layout.fillWidth: true
                        implicitHeight: _staleText.implicitHeight + Style.dp(20)
                        color: "transparent"
                        border.color: Style.warn
                        border.width: 1
                        radius: Style.dp(6)
                        Label {
                            id: _staleText
                            anchors.fill: parent
                            anchors.margins: Style.dp(10)
                            wrapMode: Text.Wrap
                            color: Style.warn
                            text: qsTr("\u26a0  Older than your keybinds (changed %1). It may be out of date; Elite updates it the next time it loads them.")
                                .arg(_root.check && _root.check.keybindsModified ? _root.dateText(_root.check.keybindsModified, false) : "")
                        }
                    }
                    Label {
                        objectName: "eliteMissingStaleWhy"
                        visible: !!(_root.check && _root.check.stale && _root.check.logModified)
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        text: qsTr("Elite only writes this report when it rejects keybinds, and doesn't clear it afterwards. Nothing newer means it has loaded them since.")
                    }
                    Label {
                        objectName: "eliteMissingNoReport"
                        visible: _root._log.length === 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fg
                        text: qsTr("Elite hasn't reported a problem.")
                    }
                    Repeater {
                        model: _root.logBullets()
                        delegate: RowLayout {
                            id: _bullet
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            Layout.leftMargin: Style.dp(8)
                            spacing: Style.dp(10)
                            Label { Layout.alignment: Qt.AlignTop; text: "\u2022"; color: Style.fg }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: Style.dp(2)
                                Label {
                                    objectName: "eliteMissingLog_" + _bullet.index
                                    Layout.fillWidth: true
                                    text: _bullet.modelData.text
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: Style.fg
                                }
                                Label {
                                    visible: _bullet.modelData.sub.length > 0
                                    Layout.fillWidth: true
                                    text: _bullet.modelData.sub
                                    wrapMode: Text.Wrap
                                    color: Style.fgMuted
                                }
                            }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.topMargin: Style.dp(6); height: 1; color: Style.line }

                    // --- Why this matters ---
                    Label {
                        font.bold: true
                        font.capitalization: Font.AllUppercase
                        color: Style.fgMuted
                        text: qsTr("Why this matters")
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        text: qsTr("When one device is missing, Elite skips the whole keybinds file and uses its default keyboard and mouse controls instead.")
                    }
                }
            }

            RowLayout {
                id: _close
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                Button {
                    objectName: "eliteMissingClose"
                    actionId: "plugin.eliteDangerous.missing.close"
                    text: qsTr("Close")
                    onClicked: _root.hideDetails()
                }
            }
        }
    }
}
