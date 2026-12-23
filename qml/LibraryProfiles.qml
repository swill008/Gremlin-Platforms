// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The profiles a Copy, Swap or Change vJoy Output page works on (10 S23, S27, S30, S33, S34):
// one select each, Select All, the open one selected first. A profile that can't be read is named
// and left as it is.
//
//   LibraryProfiles { id: _profiles; heading: "..."; onChanged: replan() }
//   _profiles.take(res.profiles)   ...   _profiles.chosen()

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

ColumnLayout {
    id: _root

    property string heading: ""
    // [{name, path, open, problem, checked}]
    property var profiles: []
    // The checkboxes changed (by the user, or from "Select All").
    signal changed()
    // The notes for the profiles that can't be read (10 S34).
    // Selects every profile that can be read (10 S34); library.profiles.selectAll runs it.
    function selectAll() {
        // A profile that can't be read stays cleared (10 S34).
        _root.profiles = _root.profiles.map(p => Object.assign({}, p, { checked: p.problem.length === 0 }))
        _root.changed()
    }
    // library.page.profile: a profile's checkbox, by its shown name; {} or {error, code}.
    function names() { return profiles.map(p => p.name) }
    function setChecked(name, on) {
        var at = -1, n = 0
        for (var i = 0; i < profiles.length; i++)
            if (profiles[i].name.toLowerCase() === String(name).trim().toLowerCase()) { at = i; n++ }
        if (n === 0)
            return { error: "No profile called '" + name + "'.", code: "not_found" }
        if (n > 1)
            return { error: n + " profiles are called '" + name + "'.", code: "bad_args" }
        if (profiles[at].problem.length > 0)
            return { error: "That profile can't be read, so it stays as it is.", code: "refused" }
        var list = profiles.slice()
        list[at] = Object.assign({}, list[at], { checked: on })
        profiles = list
        changed()
        return {}
    }
    readonly property var notes: profiles.filter(p => p.problem.length > 0)
                                         .map(p => p.name + " can't be read, so it stays as it is.")

    spacing: Style.dp(2)

    // res.profiles of the model's "profiles" answer: the open profile starts selected.
    function take(list) {
        var out = []
        for (var i = 0; i < (list || []).length; i++) {
            var p = list[i]
            out.push({ name: p.name, path: p.path, open: p.open === true, problem: p.problem || "", checked: p.open === true })
        }
        profiles = out
    }
    function clear() {
        profiles = []
    }
    // The paths to work on; the open profile that was never saved has path "" (S33).
    function chosen() {
        var out = []
        for (var i = 0; i < profiles.length; i++)
            if (profiles[i].checked && (profiles[i].path.length || profiles[i].open))
                out.push(profiles[i].path)
        return out
    }

    RowLayout {
        Layout.fillWidth: true
        Label { text: _root.heading; color: Style.fgSoft; Layout.fillWidth: true }
        Button {
            objectName: "libraryProfilesSelectAll"
            actionId: "library.profiles.selectAll"
            text: "Select All"
            flat: true
            font.pixelSize: Style.dp(12)
            onClicked: Window.window.act(actionId)
        }
    }
    Repeater {
        model: _root.profiles
        delegate: CheckBox {
            actionId: "library.page.profile"
            required property var modelData
            required property int index
            Layout.fillWidth: true
            text: modelData.name + (modelData.open ? "  (open)" : "") + (modelData.problem.length > 0 ? "  (can't be read: left as it is)" : "")
            enabled: modelData.problem.length === 0
            ToolTip.visible: hovered && modelData.problem.length > 0
            ToolTip.text: modelData.problem
            checked: modelData.checked
            onToggled: Window.window.act(actionId, { profile: modelData.name, checked: checked })
        }
    }
    Label {
        visible: _root.profiles.length === 0
        text: "Reading the profiles…"
        font.pixelSize: Style.dp(12)
        color: Style.fgMuted
    }
    Label {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        text: "Profiles that aren't open are changed and saved, and History keeps each save."
        font.pixelSize: Style.dp(12)
        color: Style.fgMuted
    }
}
