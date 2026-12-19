// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Overview in the Library's details (10 S78): small cards, two beside each other where there is
// room, then Activity. To look only.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

ListView {
    id: _view
    objectName: "libraryOverview"

    property var details: null
    // The model's contents(key) answer; null until it is there.
    property var contents: null
    property bool narrow: false

    // "compare" or "save": what a row's link asks for.
    signal linkClicked(string what)

    readonly property var _d: details || ({})
    readonly property bool isDevice: _d.kind === "device"
    readonly property var activity: _d.activity || []

    function _count(n, one, many) { return n + " " + (n === 1 ? one : many) }
    // A count, or yes / no as 1 / 0.
    function _number(v) { return v === true ? 1 : (Number(v) || 0) }

    function _bindingWords(counts) {
        var b = counts.bindings || {}
        return ["changed", "added", "removed"].filter(kind => _number(b[kind]) > 0)
            .map(kind => _number(b[kind]) + " " + kind).join(" · ")
    }

    function _diffRows(counts) {
        var curves = _number(counts.curves)
        var names = _number(counts.names)
        var out = [
            { text: "Bindings", detail: _bindingWords(counts) || "Same" },
            { text: "Sensitivity curves", detail: curves ? curves + " changed" : "Same" }
        ]
        if (names)
            out.push({ text: "Setup", detail: names + " changed" })
        out.push({ text: "Device Map", detail: _number(counts.map) ? "Changed" : "Same" })
        if (_number(counts.calibration))
            out.push({ text: "Calibration", detail: "Changed" })
        return out
    }

    // "4 bindings, 1 curve": how much was edited since the active configuration was saved.
    function _editedWords(counts) {
        var b = counts.bindings || {}
        var bindings = _number(b.changed) + _number(b.added) + _number(b.removed)
        var curves = _number(counts.curves)
        var names = _number(counts.names)
        var out = []
        if (bindings)
            out.push(_count(bindings, "binding", "bindings"))
        if (curves)
            out.push(_count(curves, "curve", "curves"))
        if (names)
            out.push(_count(names, "setup change", "setup changes"))
        if (_number(counts.map))
            out.push("Device Map")
        if (_number(counts.calibration))
            out.push("calibration")
        return out.join(", ")
    }

    function _deviceCards(c) {
        var out = []
        var active = _d.active || null
        var rows = []
        if (active) {
            rows.push({ text: active.title, pill: "Active", tone: "ok" })
            if (active.edited === true) {
                rows.push({ text: "Edited since saved", detail: c.diff ? _editedWords(c.diff.counts || {}) : "" })
                rows.push({ text: "Save these edits", link: "Save Configuration…", what: "save" })
            }
        } else {
            rows.push({ text: "None" })
        }
        out.push({ title: "Active configuration", rows: rows })
        out.push({ title: "Sends to", rows: _sendsRows(c) })
        out.push({ title: "Used in these profiles", rows: (c.profiles || []).map(p => ({
            text: p.name + (p.open ? "  (open)" : ""),
            detail: _count(p.modes, "mode", "modes") + " · " + _count(p.actions, "action", "actions")
        })) })
        out.push({ title: "Needs attention", rows: (c.attention || []).map(a => ({ text: a.text })) })
        return out
    }

    function _configurationCards(c) {
        var out = []
        if (c.diff) {
            var rows = _diffRows(c.diff.counts || {})
            rows.push({ text: "See every difference", link: "Compare…", what: "compare" })
            out.push({ title: _d.active === true ? "Edited since you saved it"
                                                 : "Different from the active one, " + c.diff.title,
                       rows: rows })
        }
        var holds = (c.holds || []).map(h => ({ text: h.label, detail: h.detail }))
        out.push({ title: "What it holds",
                   rows: holds.length || !contents || c.ok === false ? holds : [{ text: "It holds nothing." }] })
        out.push({ title: "Sends to", rows: _sendsRows(c) })
        out.push({ title: "What it needs on this PC", rows: (c.needs || []).map(n => ({
            text: n.text,
            pill: n.state === "ready" ? "Ready" : n.state === "unlinked" ? "Not linked" : "Missing",
            tone: n.state === "ready" ? "ok" : n.state === "unlinked" ? "warn" : "danger"
        })) })
        return out
    }

    function _sendsRows(c) {
        return (c.sends || []).map(s => ({ text: s.name, detail: _count(s.inputs, "input", "inputs") }))
    }

    // A card with nothing in it isn't shown.
    readonly property var _cards: (isDevice ? _deviceCards(contents || {}) : _configurationCards(contents || {}))
        .filter(card => card.rows.length > 0)

    clip: true
    boundsBehavior: Flickable.StopAtBounds
    spacing: -1
    model: activity
    // In sight while there is more to see: the style hides a bar that isn't used.
    ScrollBar.vertical: ScrollBar {
        policy: _view.contentHeight > _view.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
    }

    // The cards fill in when the contents arrive: a list that was at its top stays there.
    property bool _atTop: true
    property string _for: ""
    onMovementEnded: _atTop = atYBeginning
    onDetailsChanged: {
        if (_for === String(_d.key || ""))
            return
        _for = String(_d.key || "")
        _atTop = true
        Qt.callLater(_keepTop)
    }
    function _keepTop() {
        if (_atTop)
            positionViewAtBeginning()
    }

    header: ColumnLayout {
        width: _view.width - Style.dp(14)
        spacing: Style.dp(14)
        onHeightChanged: Qt.callLater(_view._keepTop)

        // An internal input with nothing saved yet (S6), or nothing set up on the device.
        Label {
            objectName: "libraryNothingSaved"
            visible: text.length > 0
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: _view._d.emptyText || (_view.contents && _view.contents.nothing) || ""
            color: Style.fgMuted
        }
        Label {
            objectName: "libraryContentsError"
            visible: text.length > 0
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: _view.contents && _view.contents.ok === false ? (_view.contents.error || "") : ""
            color: Style.dangerText
        }
        GridLayout {
            Layout.fillWidth: true
            columns: _view.narrow ? 1 : 2
            columnSpacing: Style.dp(10)
            rowSpacing: Style.dp(16)
            uniformCellWidths: true
            Repeater {
                model: _view._cards
                delegate: LibraryCard {
                    required property var modelData
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    title: modelData.title
                    rows: modelData.rows
                    onLinkClicked: (row) => _view.linkClicked(row.what)
                }
            }
        }
        // "Activity", not "History": Tools › History is the saved-changes window.
        LibraryCard.CardHeading {
            visible: _view.activity.length > 0
            Layout.fillWidth: true
            Layout.bottomMargin: Style.dp(5)
            text: "Activity"
            note: "newest first"
        }
    }

    delegate: LibraryCard.CardRow {
        required property var modelData
        required property int index
        width: _view.width - Style.dp(14)
        height: implicitHeight
        first: index === 0
        last: index === _view.count - 1
        text: modelData.text || ""
        detail: modelData.at || ""
    }
}
