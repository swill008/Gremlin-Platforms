// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's status-line messages: what just happened (plain or red, with
// an optional Undo), when it goes stale, and failures told in the right window.
// Part of DialogDeviceMappingEditor.qml (_dmMsg); names it uses are the editor's.

import QtQuick

QtObject {
    function showStatus(text, failed, undoText, onUndo) {
        statusText = text === undefined || text === null ? "" : String(text)
        statusFailed = failed === true
        statusUndoText = undoText ? String(undoText) : ""
        _statusUndo = typeof onUndo === "function" ? onUndo : null
        var e = _ed()
        _statusHistAt = e ? e.histAt : -1
    }

    function clearStatus() {
        showStatus("")
    }

    // The user did something: the message is old. A history step counts only
    // when it is not the one the message was made for.
    function statusActed(anyStep) {
        if (!statusText.length)
            return
        var e = _ed()
        if (anyStep || !e || e.histAt !== _statusHistAt)
            clearStatus()
    }

    function say(text, failed) {
        showStatus(text, failed === true)
    }

    // Something the user asked for did not happen: say so, in red. Asked
    // from the Templates window, it says so there.
    function tellFailure(title, message) {
        var text = message || (title + ".")
        if (_templatesDlg.opened)
            _templatesMessage.show(text, true)
        else
            say(text, true)
    }
}
