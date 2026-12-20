// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The programs and profiles a device file brings, each with Link… (08 S137; 10 S69). Nothing
// is linked until the user does it.
//
//   FileLinks { links: plan.facts.links }   ...   choices.links = _links.chosen

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

ColumnLayout {
    id: _root

    objectName: "fileLinks"

    // [{kind, path, arguments, inputs}], see `device_pack::Facts`.
    property var links: []
    // The path in the file -> the file here the user picked.
    property var chosen

    onLinksChanged: chosen = {}
    Component.onCompleted: chosen = {}

    visible: links.length > 0
    spacing: Style.dp(6)

    function titleOf(link) {
        var where = (link.inputs || []).join(", ")
        if (link.kind === "profile")
            return where + " opens this profile"
        return where + " starts this program"
            + (link.arguments ? " with “" + link.arguments + "”" : "")
    }

    function _link(index, url) {
        var now = Object.assign({}, chosen)
        now[links[index].path] = _pick.localPath(url)
        chosen = now
    }

    FilePicker {
        id: _pick
        objectName: "fileLinkPicker"
        property int index: -1
        mode: "open"
        onPicked: (selected) => _root._link(index, selected)
    }

    Repeater {
        model: _root.links

        Rectangle {
            id: _row
            required property int index
            required property var modelData
            readonly property string here: (_root.chosen || {})[modelData.path] || ""

            Layout.fillWidth: true
            implicitHeight: _line.implicitHeight + Style.dp(16)
            color: Style.bgRaised
            border.color: Style.fgMuted
            radius: Style.dp(3)

            RowLayout {
                id: _line
                anchors.fill: parent
                anchors.margins: Style.dp(8)
                spacing: Style.dp(10)

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(2)
                    Label {
                        Layout.fillWidth: true
                        objectName: "fileLinkTitle"
                        textFormat: Text.PlainText
                        text: _root.titleOf(_row.modelData)
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                    }
                    Label {
                        Layout.fillWidth: true
                        objectName: "fileLinkPath"
                        textFormat: Text.PlainText
                        text: _row.here || _row.modelData.path
                        wrapMode: Text.WrapAnywhere
                    }
                }
                Label {
                    objectName: "fileLinkState"
                    text: _row.here ? "Linked" : "Not linked"
                    color: _row.here ? Style.fgMuted : Style.warn
                }
                Button {
                    noAction: "Only opens the file chooser; the chosen file is the link."
                    objectName: "fileLinkButton"
                    text: "Link…"
                    onClicked: {
                        var profile = _row.modelData.kind === "profile"
                        _pick.index = _row.index
                        _pick.kind = profile ? "profile" : "other"
                        _pick.title = profile ? "Link a Profile" : "Link a Program"
                        _pick.nameFilters = profile ? ["Profiles (*.xml)"] : ["Programs (*.exe *.bat *.cmd)", "All files (*)"]
                        _pick.startIn = _pick._memory.linkFolder(_row.modelData.path)
                        _pick.open()
                    }
                }
            }
        }
    }

    Label {
        Layout.fillWidth: true
        text: "A program does nothing until you link it. Link only programs you trust. You can also do it later in Health."
        wrapMode: Text.Wrap
        color: Style.fgMuted
    }
}
