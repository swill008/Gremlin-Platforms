// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style

Popup {
    id: root

    property string title: ""
    property string text: ""
    property string detailedText: ""

    signal accepted()

    // 13 S117: a box with a message; OK and Copy Details are the actions message.ok
    // and message.copyDetails of the window it shows in while it is open (S123).
    readonly property string popupKind: "message"
    property string _messageOwner: ""

    function _copyDetails() {
        _details.selectAll()
        _details.copy()
        _details.deselect()
    }

    onOpened: {
        var specs = [ { id: "message.ok", text: "OK", run: function() { root.close() } } ]
        if (root.detailedText.length > 0)
            specs.push({ id: "message.copyDetails", text: "Copy Details",
                         run: function() { root._copyDetails() } })
        _messageOwner = Commands.defineMessage(_column.Window.window, specs)
    }
    onClosed: {
        if (_messageOwner.length)
            Commands.removeOwner(_messageOwner)
        _messageOwner = ""
    }

    // As tall as its text, never taller than the window; long details scroll (108).
    width: Math.min(Style.dp(800), parent ? parent.width - Style.dp(20) : Style.dp(800))
    height: Math.min(_column.implicitHeight + 2 * Style.dp(10) + topPadding + bottomPadding,
                     parent ? parent.height - Style.dp(20) : Style.dp(500))
    anchors.centerIn: parent

    popupType: Popup.Item
    // Esc closes it, as OK does (01 S74).
    closePolicy: Popup.CloseOnEscape
    focus: true
    modal: true
    dim: false

    ColumnLayout {
        id: _column
        anchors.fill: parent
        anchors.margins: Style.dp(10)

        Label {
            Layout.fillWidth: true

            text: root.title

            font.bold: true
            font.pixelSize: Style.dp(16)
        }

        // As tall as its text; when the box is capped by the window the text scrolls
        // and OK stays in view (87, 108).
        ScrollView {
            id: _textView
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: _text.implicitHeight
            contentWidth: availableWidth
            clip: true

            Label {
                id: _text
                width: _textView.availableWidth

                text: root.text

                wrapMode: Text.WordWrap
            }
        }

        ScrollView {
            id: _detailsView
            Layout.fillWidth: true
            Layout.fillHeight: true
            // Only when there is something to show; as tall as the details, up to
            // 300 dp, then it scrolls.
            visible: root.detailedText.length > 0
            Layout.preferredHeight: Math.min(_details.implicitHeight, Style.dp(300))

            // Fix scrollbar behavior.
            ScrollBar.vertical.interactive: true
            ScrollBar.horizontal.interactive: true
            Component.onCompleted: () => {
                contentItem.boundsMovement = Flickable.StopAtBounds
            }

            TextArea {
                id: _details
                U.Universal.theme: Style.theme

                text: root.detailedText
                selectByMouse: true
                font.family: Style.monoFont
                // Long traceback lines wrap instead of running off the side.
                wrapMode: TextEdit.WrapAnywhere

                readOnly: true
            }
        }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)

            // For a bug report: the details as text.
            Button {
                actionId: "message.copyDetails"
                text: "Copy Details"
                visible: root.detailedText.length > 0
                onClicked: () => { root._copyDetails() }
            }

            Button {
                actionId: "message.ok"
                text: "OK"

                onClicked: () => { root.close() }
            }
        }
    }
}
