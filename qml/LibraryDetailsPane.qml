// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI
import Gremlin.Menus

// The Device Library's right pane: what is selected (S78), or the open page (S77) with
// its Back link, title and main/Cancel buttons. Its place in the split is set by the window.
Pane {
    required property var _lib
    readonly property alias detailsView: _details
    readonly property alias savePage: _savePage
    readonly property alias importPage: _importPage
    readonly property alias activePage: _activePage
    readonly property alias copyPage: _copyPage
    readonly property alias swapPage: _swapPage
    readonly property alias outputPage: _outputPage
    readonly property alias tidyPage: _tidyPage
    readonly property alias settingsPage: _settingsPage
    padding: Style.dp(16)
    bottomPadding: Style.dp(10)
    background: Rectangle { color: Style.bgPage }

    Label {
        anchors.centerIn: parent
        visible: !_lib.hasSel && !_lib.pageOpen
        color: Style.fgMuted
        text: "Select a device or a configuration."
    }

    LibraryDetails {
        id: _details
        anchors.fill: parent
        lib: _lib.lib
        active: _lib.hasSel && !_lib.pageOpen
        visible: active
        single: !_lib.several
        glyph: _lib._glyphOf(_lib._rowOf(_lib.details.deviceKey || ""))
        buttons: _lib.detailButtons
        moreButtons: _lib.detailMore
        onChosen: (id) => _lib.runButton(id)
    }

    ColumnLayout {
        anchors.fill: parent
        visible: _lib.pageOpen
        spacing: Style.dp(10)

        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(12)
            AbstractButton {
                id: _back
                objectName: "libraryPageBack"
                text: "Back"
                focusPolicy: Qt.StrongFocus
                padding: Style.dp(4)
                contentItem: Row {
                    spacing: Style.dp(6)
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "\uF284"
                        font.family: Style.iconFont
                        font.pixelSize: Style.dp(13)
                        color: Style.fg
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        text: _back.text
                        font.underline: _back.hovered || _back.visualFocus
                        color: Style.fg
                    }
                }
                property string actionId: "library.page.back"
                onClicked: _lib.act(actionId)
            }
            Label {
                objectName: "libraryPageCrumb"
                Layout.fillWidth: true
                text: _lib.page ? _lib.page.crumb : ""
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
        Label {
            objectName: "libraryPageTitle"
            Layout.fillWidth: true
            text: _lib.page ? _lib.page.title : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: Style.dp(19)
            font.bold: true
            color: Style.fgStrong
        }
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            LibraryPageSave { id: _savePage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "save"; visible: active }
            LibraryPageImport { id: _importPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "import"; visible: active }
            LibraryPageActive { id: _activePage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "active"; visible: active }
            LibraryPageCopy { id: _copyPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "copy"; visible: active }
            LibraryPageSwap { id: _swapPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "swap"; visible: active }
            LibraryPageOutput { id: _outputPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "output"; visible: active }
            LibraryPageTidy { id: _tidyPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "tidy"; visible: active }
            LibraryPageSettings { id: _settingsPage; anchors.fill: parent; lib: _lib.lib; active: _lib.pageKey === "settings"; visible: active }
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 1
            color: Style.line
        }
        LibraryButtons {
            Layout.fillWidth: true
            items: !_lib.page ? [] : [
                { id: "main", text: _lib.page.mainText, kind: _lib.page.mainDanger ? "danger" : "main",
                  enabled: _lib.page.mainEnabled && !_lib.busy, tip: _lib.busy ? _lib.busyReason : "" },
                { id: "cancel", text: "Cancel", kind: "plain" }
            ]
            onChosen: (id) => _lib.runButton(id)
        }
    }
}
