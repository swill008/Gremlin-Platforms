// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

// Tidy Library (10 S38), as a page of the Library window: lists what it would remove
// (autosaves older than a number of months, deleted devices with no configurations) and
// removes only what is still ticked. The list is its own question (01 S140): a red Remove from
// Library. Enter in the months box only reads the box; it doesn't leave the page.
Item {
    id: _page
    objectName: "libraryPage_tidy"

    required property var lib
    property bool active: false
    property string title: "Tidy Library"
    property string crumb: ""
    property string mainText: "Remove from Library"
    property bool mainDanger: true
    readonly property bool mainEnabled: ticked.length > 0 && !!lib && !lib.busy
    property bool dirty: false
    signal done()

    property var items: []

    readonly property var ticked: items.filter(i => i.checked)
    readonly property int tickedBytes: ticked.reduce((n, i) => n + (i.bytes || 0), 0)

    // d is ignored: the Library as a whole is tidied.
    function openFor(d) {
        if (!lib)
            return
        dirty = false
        _months.value = 6
        preview()
    }
    function preview() {
        var list = lib.tidyPreview(_months.value)
        items = list.map(i => Object.assign({}, i, { checked: true }))
    }
    function accept() {
        lib.tidy(ticked.map(i => i.key))
    }
    // library.page.item (the window declares it): a line's tick, by its shown text.
    function itemNames() { return items.map(i => i.label) }
    function setItem(label, on) {
        var want = String(label).trim().toLowerCase()
        var hits = []
        for (var i = 0; i < items.length; i++)
            if (items[i].label.toLowerCase() === want)
                hits.push(i)
        if (hits.length === 0)
            return { error: "No line called '" + label + "'.", code: "not_found" }
        if (hits.length > 1)
            return { error: hits.length + " lines are called '" + label + "'.", code: "bad_args" }
        var list = items.slice()
        list[hits[0]] = Object.assign({}, list[hits[0]], { checked: on })
        items = list
        dirty = true
        return {}
    }
    function sizeText(n) {
        if (n < 1024 * 1024)
            return Math.max(1, Math.round(n / 1024)) + " KB"
        return (n / (1024 * 1024)).toFixed(1) + " MB"
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(8)

        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(10)
            Label { text: "Autosaved configurations older than"; color: Style.fg }
            SpinBox {
                id: _months
                objectName: "libraryTidyMonths"
                from: 1
                to: 60
                value: 6
                editable: true
                onValueModified: { _page.dirty = true; _page.preview() }
                // Enter commits the number and stays on the page.
                Keys.onReturnPressed: (event) => { event.accepted = true; _page.preview() }
                Keys.onEnterPressed: (event) => { event.accepted = true; _page.preview() }
            }
            Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "months, and deleted devices with no configurations"; color: Style.fg }
        }

        ListView {
            id: _list
            objectName: "libraryTidyList"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: Style.dp(160)
            clip: true
            model: _page.items
            ScrollBar.vertical: ScrollBar {
                policy: _list.contentHeight > _list.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
            }
            delegate: RowLayout {
                required property var modelData
                required property int index
                width: ListView.view.width - Style.dp(14)
                CheckBox {
                    property string actionId: "library.page.item"
                    Layout.fillWidth: true
                    text: modelData.label
                    checked: modelData.checked
                    onToggled: Window.window.act(actionId, { item: modelData.label, checked: checked })
                }
                Label { text: _page.sizeText(modelData.bytes || 0); font.pixelSize: Style.dp(12); color: Style.fgMuted }
            }
            EmptyState {
                objectName: "libraryTidyEmpty"
                anchors.fill: parent
                visible: _page.items.length === 0
                text: "Nothing to tidy. Autosaved configurations and deleted devices you can remove would be listed here."
            }
        }
        Label {
            objectName: "libraryTidySummary"
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: _page.ticked.length
                  ? _page.ticked.length + (_page.ticked.length === 1 ? " item" : " items") + " ticked ("
                    + _page.sizeText(_page.tickedBytes) + "). Nothing is removed until you press Remove from Library."
                  : "You haven't ticked anything."
            font.pixelSize: Style.dp(12)
            color: Style.fgMuted
        }
    }
}
