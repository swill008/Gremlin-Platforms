// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

// Save Configuration to Library (10 S12, S72-S75), as a page of the Library window: name,
// description, which profile the bindings come from, the date, and what it will hold. On an
// autosaved configuration (Keep) there is no profile choice: it keeps what it holds.
Item {
    id: _page
    objectName: "libraryPage_save"

    required property var lib
    property bool active: false
    property string title: "Save Configuration to Library"
    property string crumb: ""
    property string mainText: "Save"
    property bool mainDanger: false
    // Not before the profiles are read: without them it would be saved with no bindings.
    readonly property bool mainEnabled: key !== "" && (keeping || choices.length > 0) && !!lib && !lib.busy
    property bool dirty: false
    signal done()

    // A device key (save its settings now), or an autosaved configuration's key (keep it).
    property string key: ""
    property bool keeping: false
    property string guid: ""
    // [{text, path}]: the profiles that use the device, then "No bindings" last.
    property var choices: []
    readonly property bool becomesActive: {
        var chosen = choices[_profile.currentIndex]
        return !keeping && !!chosen && (chosen.open === true || chosen.path === "")
    }
    property var skipped: []
    // Why the profiles couldn't be read ("": they could, or aren't yet).
    property string problem: ""
    // [{label, detail}] from the model's contents(key): the stick with the open profile.
    property var holds: []
    // The same with the bindings of the profile chosen here.
    readonly property var willHold: {
        var chosen = choices[_profile.currentIndex]
        if (keeping || !chosen || chosen.open === true)
            return holds
        var rest = holds.filter(h => h.label !== "Bindings")
        if (chosen.path !== "" && chosen.actions > 0)
            rest.push({ label: "Bindings", detail: chosen.actions + (chosen.actions === 1 ? " action" : " actions") })
        return rest
    }
    property string dateText: ""
    property int profileTicket: 0
    property int contentsTicket: 0

    // d: the window's details of a device, or of an autosaved configuration.
    function openFor(d) {
        if (!lib)
            return
        dirty = false
        keeping = d.kind === "setup"
        key = keeping ? d.key : d.deviceKey
        guid = d.guid || ""
        crumb = keeping ? d.deviceName : d.name
        // The program's own "Autosave: ..." name isn't a name for a kept one.
        _name.text = ""
        _description.text = keeping ? (d.description || d.note || "") : ""
        dateText = Qt.formatDate(new Date(), "yyyy-MM-dd")
        choices = []
        skipped = []
        problem = ""
        holds = []
        _profile.currentIndex = -1
        contentsTicket = lib.contents(key)
        if (keeping)
            return
        // The open profile always (S12, D-10-PROFILES).
        profileTicket = lib.profilesUsing([guid], true)
    }
    // library.page.name / description (the window declares them).
    function hasField(which) { return which === "name" || which === "description" }
    function setField(which, text) {
        var f = which === "name" ? _name : which === "description" ? _description : null
        if (f === null)
            return { error: "This page has no such box.", code: "bad_args" }
        if (f.text !== text)
            f.text = text
        dirty = true
        return {}
    }
    function accept() {
        var path = ""
        if (!keeping && _profile.currentIndex >= 0 && _profile.currentIndex < choices.length)
            path = choices[_profile.currentIndex].path
        lib.saveConfiguration(key, path, _name.text, _description.text)
    }

    Connections {
        target: _page.lib
        function onResult(res) {
            if (res.op === "profiles" && res.ticket === _page.profileTicket) {
                if (res.ok === false) {
                    _page.problem = res.error || "Your profiles can't be read. Close this page and try again."
                    return
                }
                var list = []
                var open = -1
                var skip = []
                for (var i = 0; i < (res.profiles || []).length; i++) {
                    var p = res.profiles[i]
                    // A profile that can't be read can't be saved from: not offered, but named (10 S34).
                    if ((p.problem || "").length > 0) {
                        skip.push(p.name + " can't be read, so it stays as it is.")
                        continue
                    }
                    if (p.open === true)
                        open = list.length
                    // The open profile that was never saved is ".".
                    list.push({ text: p.name + (p.open === true ? "  (open)" : ""),
                                path: p.open === true && !p.path.length ? "." : p.path,
                                open: p.open === true, actions: p.actions || 0 })
                }
                list.push({ text: "No bindings", path: "" })
                _page.skipped = skip
                _page.choices = list
                _profile.currentIndex = open >= 0 ? open : 0
            } else if (res.op === "contents" && res.ticket === _page.contentsTicket) {
                _page.holds = res.ok ? (res.holds || []) : []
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
            spacing: Style.dp(10)

            GridLayout {
                columns: 2
                Layout.fillWidth: true
                columnSpacing: Style.dp(16)
                rowSpacing: Style.dp(10)

                Label { text: "Name"; font.bold: true; color: Style.fgStrong; Layout.alignment: Qt.AlignTop; Layout.topMargin: Style.dp(10) }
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

                Label { visible: !_page.keeping; text: "Bindings from"; font.bold: true; color: Style.fgStrong }
                ComboBox {
                    id: _profile
                    objectName: "libraryPageProfile"
                    visible: !_page.keeping
                    Layout.fillWidth: true
                    model: _page.choices.map(c => c.text)
                    onActivated: _page.dirty = true
                }

                Label { text: "Date"; font.bold: true; color: Style.fgStrong }
                Label { text: _page.dateText; color: Style.fg }
            }

            Label {
                objectName: "librarySaveProblem"
                Layout.fillWidth: true
                visible: text.length > 0
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: _page.problem
                color: Style.warn
            }
            Repeater {
                model: _page.skipped
                delegate: Label {
                    required property string modelData
                    objectName: "librarySaveSkipped"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: modelData
                    color: Style.warn
                    font.pixelSize: Style.dp(12)
                }
            }

            SectionHeading { text: _page.keeping ? "What it holds" : "What it will hold"; Layout.fillWidth: true; Layout.topMargin: Style.dp(6) }
            Repeater {
                model: _page.willHold
                delegate: Label {
                    required property var modelData
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: "✓  " + modelData.label + (modelData.detail ? " · " + modelData.detail : "")
                    color: Style.fg
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                // Another profile's bindings aren't what the stick has now (S75).
                text: "Name and description are optional."
                      + (_page.becomesActive ? " It becomes the active configuration." : "")
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }
}
