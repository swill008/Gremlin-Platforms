// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Menus
import Gremlin.Style

import "helpers.js" as Helpers

// The What's New window (01 S203-S203e): every version of the program as a
// fold-out section, newest first, like RecompLauncher's Changelog page. The
// list (versions, dates, tags, what is open, how far it is shown) is the
// model's (whatsNew.sectionsJson); it lasts while the program runs. The
// banner's What's New and Help > What's New… open it. The notes are styled
// as Check for Updates styles them (S133).
ApplicationWindow {
    id: _root

    EscapeCloses { host: _root }

    // Opens where it was left, first on the main window's screen.
    ToolWindowMemory {
        host: _root
        name: "whatsNew"
        defaultWidth: Style.fitWidth(Style.dp(620), Screen)
        defaultHeight: Style.fitHeight(Style.dp(560), Screen)
    }

    font.pixelSize: Style.fontSize
    minimumWidth: Style.fitWidth(Style.dp(420), Screen)
    minimumHeight: Style.fitHeight(Style.dp(240), Screen)

    color: Style.background
    U.Universal.theme: Style.theme

    title: qsTr("What's New")

    readonly property var sections: {
        try {
            return JSON.parse(whatsNew ? whatsNew.sectionsJson : "[]")
        } catch (e) {
            return []
        }
    }

    function _css(c) {
        return "rgba(" + Math.round(c.r * 255) + "," + Math.round(c.g * 255) + ","
            + Math.round(c.b * 255) + "," + c.a.toFixed(3) + ")"
    }
    // The same small headings as Check for Updates.
    function notesStyle() {
        return "<style>"
            + "p { margin-top: 0px; margin-bottom: " + Style.dp(4) + "px; }"
            + "p.kind { margin-top: " + Style.dp(8) + "px; margin-bottom: " + Style.dp(2) + "px; }"
            + "p.none { color: " + _css(Style.fgMuted) + "; }"
            + "ul { margin-top: 0px; margin-bottom: " + Style.dp(2) + "px; margin-left: -20px; }"
            + "li { margin-bottom: " + Style.dp(2) + "px; }"
            + "code { font-family: '" + Style.monoFont + "'; }"
            + "</style>"
    }

    // "YYYY-MM-DD" in the PC's own short date format; "" for no date.
    function localDate(iso) {
        var parts = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso || "")
        if (!parts)
            return ""
        var date = new Date(Number(parts[1]), Number(parts[2]) - 1, Number(parts[3]))
        return date.toLocaleDateString(Qt.locale(), Locale.ShortFormat)
    }

    // Get Update…: the Update window with the offer the check already
    // found; with none (yet) it is Help > Check for Updates (S203c).
    // The window's declared actions (13 S119); a version's row is its number.
    property string _actions: ""
    function _closeActions() {
        if (_actions !== "") { Commands.closeWindow(_actions); _actions = "" }
    }
    onClosing: _closeActions()
    Component.onDestruction: _closeActions()
    Component.onCompleted: {
        _actions = Commands.openWindow(_root, "whatsNew")
        Commands.defineActions(_actions, [
            { id: "whatsNew.checkForUpdates", text: qsTr("Check for Updates"),
              run: () => { Commands.trigger("help.updates") } },
            { id: "whatsNew.toggle", text: qsTr("Open or close a version"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The version number, for example 2.0.7.",
                        choices: () => _root.sections.map(s => s.version) } ],
              enabled: () => !!whatsNew,
              reason: () => qsTr("The change list is not loaded."),
              run: (a) => { whatsNew.toggleSection(String(a.row)) } },
            { id: "whatsNew.getUpdate", text: qsTr("Get Update…"),
              enabled: () => _root.sections.some(s => s.getUpdate),
              reason: () => qsTr("No newer version was found."),
              run: () => { _root.getUpdate() } },
            { id: "whatsNew.showMore", text: qsTr("Show more"),
              enabled: () => whatsNew ? whatsNew.hasMore : false,
              reason: () => qsTr("Every version is shown."),
              run: () => { whatsNew.showMore() } }
        ])
    }

    function getUpdate() {
        if (updater && updater.state === "available")
            Helpers.createComponent("DialogUpdate.qml")
        else
            Commands.trigger("help.updates")
    }

    // The banner's What's New on an open window: back to the top.
    Connections {
        target: whatsNew
        function onScrollToTop() { _list.contentY = 0 }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(16)
        spacing: Style.dp(8)

        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(8)

            Label {
                objectName: "whatsNewHeading"
                Layout.fillWidth: true
                text: qsTr("What's New")
                font.pixelSize: Math.round(Style.fontSize * 1.3)
                font.bold: true
                color: Style.fg
                elide: Text.ElideRight
            }

            // Exactly Help > Check for Updates (S114).
            Button {
                objectName: "whatsNewCheckForUpdates"
                actionId: "whatsNew.checkForUpdates"
                text: qsTr("Check for Updates")
                onClicked: Commands.runOwn(_root._actions, "whatsNew.checkForUpdates")
            }
        }

        Label {
            objectName: "whatsNewIntro"
            Layout.fillWidth: true
            text: qsTr("Every version of Gremlin-Platforms and what changed in it.")
            color: Style.fgMuted
            wrapMode: Text.WordWrap
        }

        Flickable {
            id: _list
            objectName: "whatsNewView"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: Style.dp(4)
            clip: true
            contentWidth: width
            contentHeight: _column.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            ColumnLayout {
                id: _column
                width: _list.width - Style.dp(12)
                spacing: Style.dp(6)

                Repeater {
                    model: _root.sections

                    // One version: the header opens or closes it.
                    Rectangle {
                        id: _section
                        objectName: "whatsNewSection_" + modelData.version
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: _sectionColumn.implicitHeight
                        color: Style.bgWell
                        border.color: Style.line
                        border.width: 1
                        radius: Style.dp(4)

                        ColumnLayout {
                            id: _sectionColumn
                            anchors.left: parent.left
                            anchors.right: parent.right
                            spacing: 0

                            Rectangle {
                                objectName: "whatsNewHeader"
                                Layout.fillWidth: true
                                implicitHeight: _headerRow.implicitHeight + Style.dp(16)
                                radius: Style.dp(4)
                                color: _headerHover.hovered ? Style.bgHover : Style.clear
                                Accessible.role: Accessible.Button
                                Accessible.name: _title.text

                                RowLayout {
                                    id: _headerRow
                                    anchors.fill: parent
                                    anchors.leftMargin: Style.dp(10)
                                    anchors.rightMargin: Style.dp(10)
                                    spacing: Style.dp(8)

                                    Label {
                                        id: _title
                                        objectName: "whatsNewTitle"
                                        Layout.fillWidth: true
                                        text: "Gremlin-Platforms " + _section.modelData.version
                                        font.bold: true
                                        color: Style.fg
                                        elide: Text.ElideRight
                                    }

                                    // "Latest version": the newest in the list.
                                    Rectangle {
                                        objectName: "whatsNewLatestTag"
                                        visible: _section.modelData.latest
                                        implicitWidth: _latestText.implicitWidth + Style.dp(12)
                                        implicitHeight: _latestText.implicitHeight + Style.dp(4)
                                        radius: Style.dp(4)
                                        color: Style.goldFill
                                        border.color: Style.goldLine
                                        border.width: 1
                                        Label {
                                            id: _latestText
                                            anchors.centerIn: parent
                                            text: qsTr("Latest version")
                                            color: Style.gold
                                            font.pixelSize: Math.round(Style.fontSize * 0.8)
                                        }
                                    }

                                    // "Installed": the version this program is.
                                    Rectangle {
                                        objectName: "whatsNewInstalledTag"
                                        visible: _section.modelData.installed
                                        implicitWidth: _installedText.implicitWidth + Style.dp(12)
                                        implicitHeight: _installedText.implicitHeight + Style.dp(4)
                                        radius: Style.dp(4)
                                        color: Style.clear
                                        border.color: Style.line
                                        border.width: 1
                                        Label {
                                            id: _installedText
                                            anchors.centerIn: parent
                                            text: qsTr("Installed")
                                            color: Style.fgMuted
                                            font.pixelSize: Math.round(Style.fontSize * 0.8)
                                        }
                                    }

                                    Label {
                                        objectName: "whatsNewDate"
                                        text: _root.localDate(_section.modelData.date)
                                        visible: text !== ""
                                        color: Style.fgMuted
                                    }

                                    // The arrow turns when the section opens.
                                    Label {
                                        objectName: "whatsNewArrow"
                                        text: "›"
                                        color: Style.fgMuted
                                        font.pixelSize: Math.round(Style.fontSize * 1.2)
                                        rotation: _section.modelData.open ? 90 : 0
                                        Behavior on rotation { NumberAnimation { duration: 120 } }
                                    }
                                }

                                TapHandler {
                                    property string actionId: "whatsNew.toggle"
                                    onTapped: Commands.runOwn(_root._actions, "whatsNew.toggle", {row: _section.modelData.version})
                                }
                                HoverHandler { id: _headerHover; cursorShape: Qt.PointingHandCursor }
                            }

                            TextEdit {
                                objectName: "whatsNewNotes"
                                visible: _section.modelData.open
                                Layout.fillWidth: true
                                Layout.leftMargin: Style.dp(10)
                                Layout.rightMargin: Style.dp(10)
                                Layout.bottomMargin: _getUpdate.visible ? 0 : Style.dp(10)
                                readOnly: true
                                selectByMouse: true
                                wrapMode: TextEdit.Wrap
                                textFormat: TextEdit.RichText
                                color: Style.fg
                                selectionColor: U.Universal.accent
                                font.pixelSize: Style.fontSize
                                text: visible ? _root.notesStyle() + _section.modelData.html : ""
                                onLinkActivated: (link) => {
                                    if (/^https:\/\//.test(link))
                                        Qt.openUrlExternally(link)
                                }
                                HoverHandler {
                                    cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor
                                }
                            }

                            // The newest version the update check found (S203c).
                            Button {
                                id: _getUpdate
                                objectName: "whatsNewGetUpdate"
                                actionId: "whatsNew.getUpdate"
                                visible: _section.modelData.open && _section.modelData.getUpdate
                                Layout.leftMargin: Style.dp(10)
                                Layout.topMargin: Style.dp(6)
                                Layout.bottomMargin: Style.dp(10)
                                text: qsTr("Get Update…")
                                onClicked: Commands.runOwn(_root._actions, "whatsNew.getUpdate")
                            }
                        }
                    }
                }

                // Ten more older versions each time (S203b).
                Button {
                    objectName: "whatsNewShowMore"
                    actionId: "whatsNew.showMore"
                    visible: whatsNew ? whatsNew.hasMore : false
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: Style.dp(4)
                    text: qsTr("Show more")
                    onClicked: Commands.runOwn(_root._actions, "whatsNew.showMore")
                }
            }
        }
    }
}
