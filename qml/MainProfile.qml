// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's profile questions: the unsaved mark in the title, the
// edits a crash left, the unfinished actions a save leaves out and a Recent
// file that won't open (Main.qml keeps the load, save and quit steps,
// which other files call).
// Part of Main.qml (_mainProfile); names it uses are the window's, found through the window's context.

import QtQuick

QtObject {
    // Unsaved changes, checked while the window is in front (edits only
    // happen then) and right after a load or save. The cheap check: it
    // rebuilds the profile only after an edit (04 Q19); the questions use
    // the exact profileContainsUnsavedChanges.
    function refreshProfileDirty() {
        _root.profileDirty = !!(backend && backend.profileLooksUnsaved)
    }

    // Unsaved profile edits a crash left (04 S94): Restore / Discard /
    // Not now, as the Device Mapping Editor's Autosave. Not now keeps the copy for the
    // next open of the profile.
    function offerProfileRecovery() {
        if (!backend || typeof backend.takeRecoveryOffer !== "function")
            return
        var offer = backend.takeRecoveryOffer()
        if (!offer)
            return
        // What the checks said of copies kept aside (R2), each once: a paragraph each, at the
        // end; with no copy to offer, a notice of their own.
        var aside = []
        var said = offer.setAside || []
        for (var i = 0; i < said.length; ++i)
            aside.push(String(said[i]))
        if (offer.name === undefined) {
            if (aside.length)
                _profileRecoveryGate.inform(aside.length === 1 ? "Recovery Copy Kept" : "Recovery Copies Kept",
                                            aside.join("\n\n"))
            return
        }
        _profileRecoveryGate.recoveryPath = String(offer.path || "")
        var when = String(offer.savedAt || "").replace("T", " at ")
        // What the copy says of itself (a byte replaced to read it, R1): its own paragraph,
        // before what the buttons do.
        var warning = String(offer.warning || "")
        _profileRecoveryGate.choose("Unsaved Edits Found",
                                    "The profile " + offer.name + " has edits" + (when.length ? " from " + when : "")
                                    + " that you never saved, probably because the program closed unexpectedly.\n\n"
                                    + (warning.length ? warning + "\n\n" : "")
                                    + "Restore opens them, and you save to keep them. Discard deletes them."
                                    + (aside.length ? "\n\n" + aside.join("\n\n") : ""),
                                    "Restore", "Discard")
        _profileRecoveryGate.cancelText = "Not now"
    }

    function unfinishedMessage(list) {
        var shown = list.slice(0, 6).map(function(t) { return "• " + t }).join("\n")
        var more = list.length > 6 ? "\n…and " + (list.length - 6) + " more." : ""
        var head = list.length === 1 ? "1 action isn't finished. It" : list.length + " actions aren't finished. They"
        return head + " will be left out of the saved profile:\n\n" + shown + more
            + "\n\nCancel to go back and finish them."
    }

    // A Recent file that won't open (moved, deleted, damaged) offers
    // Forget It, as at start (04 Q15): backend.loadRecentProfile reports
    // it with recentProfileFailed instead of an error box.
    function offerForgetRecent(path, why) {
        _dialogs.lastProfileGate.confirmThen(
            "Recent Profile Didn't Open",
            "This profile didn't open:\n" + path + "\n\n" + why
            + "\n\nForget it, so it isn't listed under Recent or opened at start? "
            + "The file itself stays.",
            "Forget It",
            function() { backend.forgetProfile(path) })
        _dialogs.lastProfileGate.cancelText = "Keep"
    }
}
