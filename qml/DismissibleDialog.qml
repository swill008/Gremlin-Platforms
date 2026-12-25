// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Controls.Universal as U

import Gremlin.Menus
import Gremlin.Style

import "confirm.js" as Confirm

Popup {
    id: _root

    property string titleText: ""
    property string messageText: ""
    property string detail: ""
    property string confirmText: "OK"
    property string discardText: ""
    property string cancelText: ""
    property bool destructive: false
    property bool holdOpen: false
    // Fill color for the confirm button. Empty keeps the normal look.
    property string confirmColor: ""

    // 13 S117: a box with a message or question; its buttons are the window's actions
    // message.save / message.discard / message.yes / message.ok / message.cancel while it
    // is open (S123). The control API's confirm: true answers a question without opening
    // it: Save for Save / Discard (the safe choice), Yes otherwise; Discard only when the
    // caller asked for it (Confirm.autoYes(host, "discard")).
    readonly property string popupKind: "message"
    property string _messageOwner: ""

    signal confirmed()
    signal cancelled()
    signal discarded()
    signal saveChosen()
    signal discardChosen()
    signal acknowledged()

    property string _choice: ""
    property string _mode: ""
    property bool _resultOk: false

    // discardLabel: another word for the middle button, for a window whose leaving keeps the
    // changes in the open profile (the Binding Flow Editor's close, 16 S366); it still answers
    // as the Discard button does (message.discard).
    function ask(message, discardLabel) {
        _onYes = null
        _onNo = null
        if (message !== undefined && message !== null && String(message).length)
            detail = String(message)
        _mode = "ask"
        _resultOk = false
        titleText = "Unsaved Changes"
        messageText = detail
        confirmText = "Save"
        discardText = discardLabel && String(discardLabel).length ? String(discardLabel) : "Discard"
        cancelText = "Cancel"
        destructive = false
        holdOpen = true
        _openOrAnswer()
    }

    function confirm(title, message, acceptLabel) {
        _setUpConfirm(title, message, acceptLabel)
        _openOrAnswer()
    }

    // Everything confirm() does before the question opens or is answered.
    function _setUpConfirm(title, message, acceptLabel) {
        _onYes = null
        _onNo = null
        _mode = "confirm"
        _choice = ""
        _resultOk = false
        titleText = title
        messageText = message ? String(message) : ""
        confirmText = acceptLabel && String(acceptLabel).length ? String(acceptLabel) : "OK"
        discardText = ""
        cancelText = "Cancel"
        destructive = false
        holdOpen = true
    }

    // confirm() with its follow-up as functions: onYes runs after the
    // confirm button, onNo (optional) after Cancel. destructive: a red
    // confirm button, for deletes.
    property var _onYes: null
    property var _onNo: null

    function confirmThen(title, message, acceptLabel, onYes, onNo, isDestructive) {
        // The follow-up is stored before the question opens: an answer armed by the
        // control API (13 S123) runs it at once.
        _setUpConfirm(title, message, acceptLabel)
        destructive = !!isDestructive
        _onYes = onYes || null
        _onNo = onNo || null
        _openOrAnswer()
    }

    function _runThen(yes) {
        var fn = yes ? _onYes : _onNo
        _onYes = null
        _onNo = null
        if (typeof fn === "function")
            fn()
    }

    onConfirmed: _runThen(true)
    onCancelled: _runThen(false)

    // Three choices: confirmed(), discarded() for the middle button, cancelled().
    function choose(title, message, acceptLabel, middleLabel) {
        _onYes = null
        _onNo = null
        _mode = "choice"
        _choice = ""
        _resultOk = false
        titleText = title
        messageText = message ? String(message) : ""
        confirmText = String(acceptLabel)
        discardText = String(middleLabel)
        cancelText = "Cancel"
        destructive = true
        holdOpen = true
        _openOrAnswer()
    }

    // A question opens, unless the control API armed its answer (13 S123): then it is
    // answered at once, as its button would, and nothing opens.
    function _openOrAnswer() {
        var answer = Confirm.takeAutoYes(titleText)
        if (!answer.length) {
            open()
            return
        }
        if (answer === "discard" && discardText.length) {
            discarded()
            discardChosen()
        } else if (_mode === "ask") {
            saveChosen()
        } else {
            confirmed()
        }
    }

    function _pickCancel() {
        close()
    }

    function _pickMiddle() {
        _choice = "discard"
        close()
        Qt.callLater(function() {
            _root.discarded()
            _root.discardChosen()
        })
    }

    function _pickConfirm() {
        var mode = _mode
        if (mode === "ask")
            _choice = "save"
        else if (mode === "result")
            _choice = "ack"
        else
            _choice = "confirm"
        close()
        Qt.callLater(function() {
            if (mode === "ask")
                _root.saveChosen()
            else if (mode === "result")
                _root.acknowledged()
            else
                _root.confirmed()
        })
    }

    readonly property string _confirmActionId: _mode === "ask" ? "message.save"
        : _mode === "result" ? "message.ok" : "message.yes"

    function _declareActions() {
        var specs = [ { id: _confirmActionId, text: confirmText,
                        run: function() { _root._pickConfirm() } } ]
        if (discardText.length)
            specs.push({ id: "message.discard", text: discardText,
                         run: function() { _root._pickMiddle() } })
        if (cancelText.length)
            specs.push({ id: "message.cancel", text: cancelText,
                         run: function() { _root._pickCancel() } })
        _messageOwner = Commands.defineMessage(_body.Window.window, specs)
        if (_mode !== "result")
            Confirm.noteOpen(_root, _body, titleText)
    }

    function _forgetActions() {
        if (_messageOwner.length)
            Commands.removeOwner(_messageOwner)
        _messageOwner = ""
        Confirm.noteClosed(_root)
    }

    onOpened: _declareActions()

    // A notice with one OK button (message.ok); its title is the caller's.
    function inform(title, message) {
        _onYes = null
        _onNo = null
        _mode = "result"
        _resultOk = true
        titleText = title
        messageText = message ? String(message) : ""
        confirmText = "OK"
        discardText = ""
        cancelText = ""
        destructive = false
        holdOpen = false
        open()
    }

    function announce(ok, message) {
        _onYes = null
        _onNo = null
        _mode = "result"
        _resultOk = !!ok
        titleText = ok ? "Saved" : "Save Failed"
        messageText = message ? String(message) : ""
        confirmText = "OK"
        discardText = ""
        cancelText = ""
        destructive = !ok
        holdOpen = !ok
        open()
    }

    // A question bigger than the window it opens in (a small tool window)
    // would be cut off, its buttons out of reach: the window grows to show
    // it whole while it is open, and goes back after if left that size.
    property var _grown: null

    function _fitWindow() {
        var host = _body.Window.window
        if (!host || !visible)
            return
        var room = Style.dp(20)
        var wantWidth = Style.fitWidth(implicitWidth + room, _body.Screen)
        var wantHeight = Style.fitHeight(implicitHeight + room, _body.Screen)
        if (host.width >= wantWidth && host.height >= wantHeight)
            return
        if (!_grown)
            _grown = { host: host, width: host.width, height: host.height }
        if (host.width < wantWidth)
            host.width = wantWidth
        if (host.height < wantHeight)
            host.height = wantHeight
        _grown.setWidth = host.width
        _grown.setHeight = host.height
    }

    function _restoreWindow() {
        var g = _grown
        _grown = null
        if (!g || !g.host)
            return
        // Not if the person resized it meanwhile.
        if (g.host.width === g.setWidth && g.host.height === g.setHeight) {
            g.host.width = g.width
            g.host.height = g.height
        }
    }

    onAboutToShow: Qt.callLater(_fitWindow)
    onImplicitHeightChanged: if (visible) Qt.callLater(_fitWindow)
    onImplicitWidthChanged: if (visible) Qt.callLater(_fitWindow)

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    // Esc always closes (01 S74); a click outside only when nothing is held open.
    closePolicy: holdOpen ? Popup.CloseOnEscape : (Popup.CloseOnEscape | Popup.CloseOnPressOutside)
    padding: Style.dp(16)

    onClosed: {
        _forgetActions()
        _restoreWindow()
        var choice = _choice
        var mode = _mode
        var ok = _resultOk
        _choice = ""
        if (choice === "confirm" || choice === "save" || choice === "discard" || choice === "ack")
            return
        if (mode === "result") {
            // Esc on a failed save acts as OK, so acknowledged() fires either way.
            acknowledged()
            return
        }
        cancelled()
    }

    background: Rectangle {
        color: Style.background
        border.color: destructive ? Style.danger : Style.accent
        border.width: Style.dp(1)
        radius: Style.dp(4)
    }

    contentItem: ColumnLayout {
        id: _body

        spacing: Style.dp(12)

        Label {
            objectName: "dismissibleTitle"
            text: _root.titleText
            // Callers pass file names and other outside text: never read it as formatting.
            textFormat: Text.PlainText
            font.bold: true
            font.pixelSize: Style.dp(16)
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            Layout.preferredWidth: Style.dp(420)
        }

        Label {
            objectName: "dismissibleMessage"
            text: _root.messageText
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            Layout.preferredWidth: Style.dp(420)
            Layout.fillWidth: true
            visible: text.length > 0
        }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)

            Button {
                actionId: "message.cancel"
                visible: _root.cancelText.length > 0
                text: _root.cancelText
                onClicked: _root._pickCancel()
            }

            Button {
                actionId: "message.discard"
                visible: _root.discardText.length > 0
                text: _root.discardText
                onClicked: _root._pickMiddle()
            }

            Button {
                actionId: _root._confirmActionId
                text: _root.confirmText
                highlighted: !_root.destructive || _root.confirmColor.length > 0
                U.Universal.accent: _root.confirmColor.length > 0 ? _root.confirmColor : _root.U.Universal.accent
                onClicked: _root._pickConfirm()
            }
        }
    }
}
