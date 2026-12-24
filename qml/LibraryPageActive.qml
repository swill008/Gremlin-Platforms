// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style
import "helpers.js" as Helpers

// Make Active (10 S48, S69, S76-S77), as a page of the Library window: where the bindings go,
// what they replace, what to do with the user's edits of the active configuration, what else
// it does, and the question. Not a delete: the shared red question is for deletes (01 S140).
Item {
    id: _page
    objectName: "libraryPage_active"

    required property var lib
    property bool active: false
    property string title: "Make Active"
    property string crumb: ""
    property string mainText: "Make Active"
    property bool mainDanger: false
    readonly property bool mainEnabled: !!plan && plan.ok === true && refused.length === 0 && !!lib && !lib.busy
    property bool dirty: false
    signal done()

    property string sourceKey: ""
    // The configuration the old-layout sentence was said for (once, 16 S304).
    property string _saidFor: ""
    property int planTicket: 0
    // The plan's answer; null while it is worked out.
    property var plan: null
    // What to do with the user's edits: "new" | "replace" | "drop" (asked only when `edited`).
    property string edits: "new"
    readonly property var edited: plan && plan.ok && plan.edited ? plan.edited : null
    readonly property bool running: typeof backend !== "undefined" && !!backend && backend.gremlinActive === true
    readonly property string refused: running ? "The profile is running."
        : !plan ? "" : !plan.ok ? plan.error : (plan.refused || "")
    // The Library's data was read again: the stick may have been edited meanwhile.
    readonly property int revision: lib ? (lib.revision || 0) : 0
    onRevisionChanged: replan()
    onRunningChanged: replan()
    onActiveChanged: if (active) replan()

    // library.page.edits, library.page.create (the window declares them).
    function setEdits(what) {
        if (["new", "replace", "drop"].indexOf(what) < 0)
            return { error: "'" + what + "' isn't new, replace or drop.", code: "bad_args" }
        edits = what
        dirty = true
        return {}
    }
    function createShown() { return _before.missing.length > 0 }
    function setCreate(on) { _before.setCreate(on); return {} }

    // d: the window's details of a configuration.
    function openFor(d) {
        if (!lib)
            return
        dirty = false
        sourceKey = d.key
        var label = d.title || d.name
        title = "Make “" + label + "” active?"
        crumb = d.deviceName + " › " + label
        edits = "new"
        _changing = false
        plan = null
        _before.reset()
        replan()
    }

    // From the main button to its answer: the refresh in between is this change's own.
    property bool _changing: false

    function replan() {
        if (!active || !lib || sourceKey === "" || _changing)
            return
        // The plan shown stays until the new one is here, so a click on the main button is
        // never lost; the core refuses edits that weren't asked about.
        planTicket = lib.planActive(sourceKey, _before.planChoices())
    }
    function accept() {
        _changing = true
        lib.makeActive(sourceKey, _before.choices(), edited ? edits : "")
    }
    Connections {
        target: _page.lib
        function onResult(res) {
            if (res.op === "makeActive") {
                _page._changing = false
                if (!res.ok && res.old_layout) {
                    // ONE-TIME (OT-8): the configuration is in the old layout (10 S85): the update
                    // window opens with it, and the plan is made again once it is converted; after
                    // Not Now it is said once (16 S303, S304).
                    var main = Helpers.mainWindow()
                    if (main) {
                        main.convertOne(res.path || "", function(done) {
                            if (done)
                                _page.replan()
                            else
                                main.sayOldLayout(res.path || "", _page.Window.window)
                        })
                    }
                } else if (!res.ok) {
                    _page.replan()
                }
            }
            if (res.op !== "planActive" || res.ticket !== _page.planTicket)
                return
            if (!res.ok && res.old_layout && _page._saidFor !== _page.sourceKey) {
                // The plan refuses an old configuration before the button can be pressed (10 S85):
                // the sentence and Update Files… are said once for it (16 S304).
                _page._saidFor = _page.sourceKey
                var said = Helpers.mainWindow()
                if (said)
                    said.sayOldLayout(res.path || "", _page.Window.window)
            }
            _page.plan = res
            _before.take(res.ok ? res : null)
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

            Label {
                objectName: "libraryActiveText"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: !_page.plan ? "Checking…" : _page.plan.ok ? (_page.plan.notes || []).join(" ") : ""
                visible: text.length > 0
                color: Style.fg
            }
            // The user's edits since the active configuration was saved (S76).
            Rectangle {
                objectName: "libraryActiveEdited"
                visible: _page.edited !== null
                Layout.fillWidth: true
                implicitHeight: _editsCol.implicitHeight + Style.dp(24)
                color: Style.bgWell
                border.color: Style.warn
                border.width: 2
                radius: Style.dp(4)
                ColumnLayout {
                    id: _editsCol
                    anchors.fill: parent
                    anchors.margins: Style.dp(12)
                    spacing: Style.dp(4)
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: "You edited “" + (_page.edited ? _page.edited.title : "") + "” since you saved it"
                        font.bold: true
                        color: Style.fgStrong
                    }
                    RadioButton {
                        actionId: "library.page.edits"
                        objectName: "libraryEdits_new"
                        text: "Save my edits as a new configuration"
                        checked: _page.edits === "new"
                        onClicked: Window.window.act(actionId, { value: "new" })
                    }
                    RadioButton {
                        actionId: "library.page.edits"
                        objectName: "libraryEdits_replace"
                        // The title is the user's: never past the page (09 S196, T26).
                        // Cut with "…", the whole text in the tool tip.
                        Layout.fillWidth: true
                        ToolTip.visible: hovered && contentItem.truncated
                        ToolTip.text: text
                        text: "Replace “" + (_page.edited ? _page.edited.title : "") + "” with my edits"
                        checked: _page.edits === "replace"
                        onClicked: Window.window.act(actionId, { value: "replace" })
                    }
                    RadioButton {
                        actionId: "library.page.edits"
                        objectName: "libraryEdits_drop"
                        text: "Don't save my edits"
                        checked: _page.edits === "drop"
                        onClicked: Window.window.act(actionId, { value: "drop" })
                    }
                }
            }

            LibraryBefore {
                id: _before
                Layout.fillWidth: true
                title: "Before you make it active"
                warnings: _page.plan && _page.plan.ok ? (_page.plan.warnings || []) : []
                onOutputsPicked: { _page.dirty = true; _page.replan() }
            }
            Label {
                objectName: "libraryActiveRefused"
                Layout.fillWidth: true
                visible: _page.refused.length > 0
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: _page.refused
                color: Style.warn
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "The program keeps an autosaved configuration first, and Edit › Undo puts everything back."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }
}
