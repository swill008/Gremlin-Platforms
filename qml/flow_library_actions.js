// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_actions.js" as FlowActions

// The docked Action Library panel's declared actions (13 S176; 16 S157-S160), under the Binding
// Flow Editor's key `flowEditor`: moved out of flow_actions.js, whose list the window still
// declares first (one file per panel, as the other stage 2 groups' action files are). The
// window adds this list with its own:
//
//   Commands.defineActions(_actions, FlowActions.list(_win).concat(FlowLibraryActions.list(_win)))
//
// w is the window (WindowBindingFlowEditor.qml): its `editor` (the FlowEditor) and
// `libraryPanel` (FlowLibraryPanel.qml). A run answers as flow_actions.js does (FlowActions.answer).

function list(w) {
    function a(id, text, run, o) {
        var s = { id: "flowEditor." + id, text: text, run: run }
        for (var k in (o || {}))
            s[k] = o[k]
        return s
    }
    function arg(name, type, required, about, choices) {
        var r = { name: name, type: type, required: required, about: about }
        if (choices !== undefined)
            r.choices = choices
        return r
    }

    return [
        // ---- The docked Action Library (13 S176, S177; 16 S157-S160, S189) ------------------
        a("library.select", "Select a Plain Action",
          function(args) { w.libraryPanel.selectRow(String(args.row)) },
          { args: [ arg("row", "string", true, "The row's shown name.") ] }),
        a("library.filter", "Filter the Action Library",
          function(args) {
              var r
              if (args.find !== undefined)
                  r = FlowActions.answer(w.editor.libraryFilter(String(args.find)))
              if (args.fits !== undefined) {
                  var now = FlowActions._json(w.editor.libraryJson) || {}
                  var on = !!(now.fits && now.fits.on)
                  if (on !== (String(args.fits) !== "any"))
                      r = FlowActions.answer(w.editor.fitsToggle())
              }
              return r
          },
          { args: [ arg("find", "string", false, "The text in Find."),
                    arg("fits", "choice", false, "any: every row; control: only what fits the shown control.", ["any", "control"]) ] })
    ]
}
