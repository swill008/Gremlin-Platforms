// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// The Binding Flow Editor's save action (16 S394; the user, 2026-12-25: "when I hit save on the
// bindign flow editor I expect the renames to be saved then as well."): `flowEditor.profile.save`
// (File › Save Profile, Ctrl+S), written once; WindowBindingFlowEditor.qml joins it to the
// window's one list (13 S161). It runs the main window's own File › Save Profile
// (saveCurrentProfile), so the editor has no save of its own: renames, the Logical Device and OSC
// are written by the one save. It works while the profile runs, as the main window's does.
// A run answers as flow_actions.js does: undefined is done, a sentence is a refusal.
//
//   list(w): w is the window (its saveProfile(), "" or the reason it can't).

function list(w) {
    function a(id, text, run, o) {
        var s = { id: "flowEditor." + id, text: text, run: run }
        for (var k in (o || {}))
            s[k] = o[k]
        return s
    }
    return [
        a("profile.save", "Save Profile",
          function() {
              var why = String(w.saveProfile() || "")
              return why.length ? Menus.Commands.refused(why) : undefined
          },
          { shortcut: "Ctrl+S" })
    ]
}
