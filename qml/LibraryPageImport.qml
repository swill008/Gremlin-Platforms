// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

// Import Device (10 S78-S79), as a page of the Library window: a device file is looked at
// first (the model's lookAtFile), and its name, who made it, its description and the stick it
// goes under are filled in for the user to change. It's only stored: nothing on the stick
// changes until the user chooses Make Active.
Item {
    id: _page
    objectName: "libraryPage_import"

    required property var lib
    property bool active: false
    property string title: "Import Device"
    property string crumb: ""
    property string mainText: "Import"
    property bool mainDanger: false
    readonly property bool mainEnabled: looked && !!lib && !lib.busy
    property bool dirty: false
    signal done()

    property string url: ""
    property bool looked: false
    property string problem: ""
    // The file's answer (PackLook); null until read.
    property var look: null
    property var sticks: []
    // The stick the file was made from, by its id (-1: none of them). Such a file always goes
    // under one of the user's sticks, so there is no separate device for it.
    property int ownStick: -1
    property int lookTicket: 0
    property string dateText: ""

    // d: {url}.
    function openFor(d) {
        if (!lib)
            return
        dirty = false
        url = String(d.url)
        looked = false
        problem = ""
        look = null
        ownStick = -1
        sticks = lib.ownSticks()
        dateText = Qt.formatDate(new Date(), "yyyy-MM-dd")
        crumb = decodeURIComponent(url.split("/").pop())
        _name.text = ""
        _madeBy.text = ""
        _description.text = ""
        _stick.currentIndex = sticks.length
        lookTicket = lib.lookAtFile(url)
    }
    // library.page.name / description / madeBy (the window declares them).
    function hasField(which) { return which === "name" || which === "description" || which === "madeBy" }
    function setField(which, text) {
        var f = which === "name" ? _name : which === "description" ? _description : which === "madeBy" ? _madeBy : null
        if (f === null)
            return { error: "This page has no such box.", code: "bad_args" }
        if (f.text !== text)
            f.text = text
        dirty = true
        return {}
    }
    function accept() {
        var stickKey = _stick.currentIndex >= 0 && _stick.currentIndex < sticks.length ? sticks[_stick.currentIndex].key : ""
        lib.importConfiguration(url, stickKey, _name.text, _madeBy.text, _description.text)
    }
    function plainId(text) { return String(text || "").toLowerCase().replace(/[{}-]/g, "") }
    // What the file holds, by the words of the parts (the same as Copy), with the bindings' modes.
    function holdLines() {
        var out = []
        var parts = lib ? lib.partList : []
        var info = look || {}
        var held = info.holds || []
        for (var i = 0; i < parts.length; i++) {
            if (held.indexOf(parts[i].key) < 0)
                continue
            var text = parts[i].label
            if (parts[i].key === "bindings") {
                var modes = info.modes || []
                if (modes.length)
                    text += " · " + (modes.length === 1 ? "mode " : "modes ") + modes.join(", ")
                if ((info.actions || 0) > 0)
                    text += " · " + info.actions + ((info.actions || 0) === 1 ? " action" : " actions")
            }
            out.push(text)
        }
        return out
    }

    Connections {
        target: _page.lib
        function onResult(res) {
            if (res.op !== "lookAtFile" || res.ticket !== _page.lookTicket)
                return
            if (!res.ok) {
                _page.problem = res.error || "That file can't be read."
                return
            }
            _page.look = res
            _name.text = String(res.name || "").substring(0, 40)
            _madeBy.text = res.madeBy || ""
            _description.text = res.description || ""
            // The stick set up here that it belongs under, else a separate device (last).
            var at = _page.sticks.length
            for (var i = 0; i < _page.sticks.length; i++)
                if (_page.sticks[i].key === (res.suggested || ""))
                    at = i
            var guid = _page.plainId(res.guid)
            if (at < _page.sticks.length && guid.length && guid === _page.plainId(_page.sticks[at].guid))
                _page.ownStick = at
            _stick.currentIndex = at
            _page.looked = true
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
            spacing: Style.dp(10)

            Label {
                objectName: "libraryImportProblem"
                Layout.fillWidth: true
                visible: _page.problem.length > 0
                wrapMode: Text.Wrap
                text: _page.problem
                color: Style.warn
            }
            Label {
                visible: !_page.looked && _page.problem.length === 0
                text: "Reading the file…"
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }

            GridLayout {
                visible: _page.looked
                columns: 2
                Layout.fillWidth: true
                columnSpacing: Style.dp(16)
                rowSpacing: Style.dp(10)

                Label { text: "Add it to"; font.bold: true; color: Style.fgStrong }
                ComboBox {
                    id: _stick
                    objectName: "libraryPageStick"
                    Layout.fillWidth: true
                    model: _page.sticks.map(s => s.label).concat(_page.ownStick < 0 ? ["A separate device"] : [])
                    onActivated: _page.dirty = true
                }
                Item { width: 1; height: 1 }
                Label {
                    Layout.fillWidth: true
                    objectName: "libraryImportHint"
                    text: _page.ownStick < 0 ? "Your own sticks, or “A separate device”."
                        : _stick.currentIndex === _page.ownStick ? "This file was made from this stick."
                        : "Your own sticks."
                    font.pixelSize: Style.dp(12)
                    color: Style.fgMuted
                }

                Label { text: "Name"; font.bold: true; color: Style.fgStrong }
                TextField {
                    id: _name
                    objectName: "libraryPageName"
                    property string actionId: "library.page.name"
                    Layout.fillWidth: true
                    maximumLength: 40
                    rightPadding: _count.implicitWidth + Style.dp(16)
                    onTextEdited: Window.window.act(actionId, { text: text })
                    Label {
                        id: _count
                        anchors.right: parent.right
                        anchors.rightMargin: Style.dp(10)
                        anchors.verticalCenter: parent.verticalCenter
                        text: _name.length + " / 40"
                        font.pixelSize: Style.dp(12)
                        color: Style.fgMuted
                    }
                }

                Label { text: "Made by"; font.bold: true; color: Style.fgStrong }
                TextField {
                    id: _madeBy
                    objectName: "libraryPageMadeBy"
                    property string actionId: "library.page.madeBy"
                    Layout.fillWidth: true
                    onTextEdited: Window.window.act(actionId, { text: text })
                }

                Label { text: "Description"; font.bold: true; color: Style.fgStrong; Layout.alignment: Qt.AlignTop; Layout.topMargin: Style.dp(10) }
                ScrollView {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Style.dp(110)
                    ScrollBar.vertical.policy: _description.implicitHeight > height
                        ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
                    TextArea {
                        id: _description
                        rightPadding: Style.dp(18)
                        objectName: "libraryPageDescription"
                        property string actionId: "library.page.description"
                        wrapMode: TextEdit.Wrap
                        onTextChanged: if (activeFocus) Window.window.act(actionId, { text: text })
                    }
                }

                Label { text: "Created"; font.bold: true; color: Style.fgStrong }
                Label { text: String((_page.look || {}).made || "").substring(0, 10); color: Style.fg }
                Label { text: "Imported"; font.bold: true; color: Style.fgStrong }
                Label { text: _page.dateText; color: Style.fg }
            }

            SectionHeading { visible: _page.looked; text: "What it holds"; Layout.fillWidth: true; Layout.topMargin: Style.dp(6) }
            Repeater {
                model: _page.looked ? _page.holdLines() : []
                delegate: Label {
                    required property string modelData
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: "✓  " + modelData
                    color: Style.fg
                }
            }
            Label {
                visible: _page.looked
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "It's only stored. Your stick doesn't change until you choose Make Active."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }
}
