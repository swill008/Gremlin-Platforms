// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import "confirm.js" as Confirm

// The question before an import (Import as a New Device? / Replace with This File?). `_win` is
// the window (DialogDevicePack.qml); it reads the texts and the checkboxes through the aliases.

Dialog {
    required property var _win
    property alias links: _links
    property alias createLogical: _createLogical
    property alias warnFoot: _warnFoot
    property alias warnText: _warnText
    id: _warn
    objectName: "packWarning"
    // S123: the open question action.run answers with asked (Confirm's list).
    onOpened: Confirm.noteOpen(_warn, _win, title)
    onClosed: Confirm.noteClosed(_warn)
    title: _win.importTarget === "new" ? "Import as a New Device?" : "Replace with This File?"
    modal: true
    // Closes at once: the button must not stay under the pointer for a second click.
    exit: null
    anchors.centerIn: Overlay.overlay
    width: Math.min(Style.dp(560), _win.width - Style.dp(32))
    standardButtons: Dialog.NoButton
    background: Rectangle {
        color: Style.bgCard
        border.color: _win.importTarget === "new" ? Style.line : Style.danger
        radius: 4
    }
    contentItem: ColumnLayout {
        spacing: Style.dp(12)
        // A long list scrolls (a line per mode, what the file brings); what follows it
        // stays in view.
        Flickable {
            id: _warnScroll
            objectName: "packWarningScroll"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(_warnList.implicitHeight, _win.height * 0.45)
            contentWidth: width
            contentHeight: _warnList.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {
                policy: _warnScroll.contentHeight > _warnScroll.height + 1
                        ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
            }
            ColumnLayout {
                id: _warnList
                readonly property var facts: (_win.preview || {}).facts || {}
                // Room for the scroll bar, also when it isn't shown.
                width: _warnScroll.width - Style.dp(14)
                spacing: Style.dp(8)
                // The texts name things of the file: never read as markup.
                Label {
                    id: _warnText
                    objectName: "packWarningText"
                    Layout.fillWidth: true
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    color: Style.fg
                }
                Label {
                    objectName: "packLinksTitle"
                    visible: _links.links.length > 0
                    text: _win.linksTitle(_links.links)
                    font.bold: true
                    color: Style.fg
                }
                FileLinks {
                    id: _links
                    Layout.fillWidth: true
                    links: _warnList.facts.links || []
                }
                Label {
                    objectName: "packFactsTitle"
                    visible: _facts.text.length > 0
                    text: "Also in this file"
                    font.bold: true
                    color: Style.fg
                }
                Label {
                    id: _facts
                    objectName: "packFacts"
                    visible: text.length > 0
                    Layout.fillWidth: true
                    textFormat: Text.PlainText
                    text: (_warnList.facts.does || []).map(function(line) {
                        return "\u2022 " + line
                    }).join("\n")
                    wrapMode: Text.WordWrap
                    color: Style.fg
                }
            }
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 1
            color: Style.line
        }
        Label {
            id: _warnFoot
            objectName: "packWarningFoot"
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            color: Style.fg
        }
        CheckBox {
            noAction: "A checkbox that chooses what goes in the file."
            id: _createLogical
            objectName: "packCreateLogical"
            visible: ((_win.preview || {}).missingLogical || []).length > 0
            text: "Create the missing Logical Device inputs"
        }
        RowLayout {
            Item { Layout.fillWidth: true }
            Button {
                actionId: "devicePack.warn.cancel"
                text: "Cancel"
                onClicked: _win.act(actionId)
            }
            // The one go-ahead button, for both targets.
            Button {
                objectName: "packReplace"
                actionId: "devicePack.warn.confirm"
                text: _win.importTarget === "new" ? "Import" : "Replace"
                enabled: !_win._importing
                highlighted: true
                U.Universal.accent: _win.importTarget === "new" ? Style.accent : Style.danger
                onClicked: _win.act(actionId)
            }
        }
    }
}
