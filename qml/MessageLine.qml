// -*- coding: utf-8; -*-
//
// SPDX-License-Identifier: GPL-3.0-only

// The shared message line (01 S142, D-01-MESSAGE-LINE), taken from the
// Device Library's: what just happened, plain for done, red for failed, with
// an Undo link where the change can be taken back. A message stays until the
// next show() or clear() (or its × is clicked).
//
//   MessageLine { id: _message; Layout.fillWidth: true }
//   _message.show("Deleted.", false, "Undo", function() { lib.undo() })

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Rectangle {
    id: _root
    objectName: "messageLine"

    readonly property string text: _state.text
    readonly property bool failed: _state.failed
    readonly property string undoText: _state.undoText
    // While true the Undo link is hidden (e.g. the window is busy).
    property bool busy: false
    // The id of the hosting window's action that does what the Undo link
    // does (13 S120); the window declares it and names it here.
    property string undoActionId: ""

    function show(text, failed, undoText, onUndo) {
        _state.text = text === undefined || text === null ? "" : String(text)
        _state.failed = failed === true
        _state.undoText = undoText ? String(undoText) : ""
        _state.onUndo = typeof onUndo === "function" ? onUndo : null
    }

    function clear() {
        show("")
    }

    QtObject {
        id: _state
        property string text: ""
        property bool failed: false
        property string undoText: ""
        property var onUndo: null
    }

    // The text shows up to this height; a longer one (a report listing every missing
    // control) scrolls inside the bar, so the buttons below it stay in view (10 S2, gripe 67).
    // A window that needs more room for its other parts sets a smaller one.
    property real maxTextHeight: Style.dp(120)

    visible: _state.text.length > 0
    // The text and the close button both fit inside the bar (gripe 111: a 32 px bar cut the
    // 48 px close button off at the bottom).
    implicitHeight: visible ? Math.max(Math.min(_label.implicitHeight, maxTextHeight), _close.implicitHeight) + Style.dp(16) : 0
    color: _state.failed ? Style.alpha(Style.danger, 0.18) : Style.bgRaised

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Style.dp(12)
        anchors.rightMargin: Style.dp(6)
        Flickable {
            id: _flick
            objectName: "messageScroll"
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignVCenter
            Layout.preferredHeight: Math.min(_label.implicitHeight, _root.maxTextHeight)
            contentWidth: width
            contentHeight: _label.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            ScrollBar.vertical: ScrollBar {
                policy: _flick.contentHeight > _flick.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
            }
            Label {
                id: _label
                objectName: "messageText"
                // Room for the scroll bar, so it never covers the text.
                width: _flick.width - Style.dp(14)
                wrapMode: Text.Wrap
                // Names from a device file are shown as they are written.
                textFormat: Text.PlainText
                text: _state.text
                color: _state.failed ? Style.dangerText : Style.fg
            }
        }
        Label {
            objectName: "messageUndo"
            Layout.alignment: Qt.AlignVCenter
            visible: _state.undoText.length > 0 && _state.onUndo !== null && !_root.busy
            text: _state.undoText
            font.underline: true
            color: Style.accent
            MouseArea {
                property string actionId: _root.undoActionId
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    // Once: the link goes so a second click can't undo twice.
                    let run = _state.onUndo
                    _state.onUndo = null
                    if (run)
                        run()
                }
            }
        }
        ToolButton {
            id: _close
            objectName: "messageClose"
            noAction: "Only hides this message line; nothing else changes."
            Layout.alignment: Qt.AlignVCenter
            text: ""
            font.family: Style.iconFont
            // No taller than the text line: a taller button pushed the text out of the bar.
            topPadding: 0
            bottomPadding: 0
            implicitHeight: Style.dp(24)
            onClicked: _root.clear()
        }
    }
}
