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
// The panel's item menu runs the Duplicate to Mine, Rename, Edit Description, Delete and Show in
// Folder ids here (B-Q6 a), through the panel's own Action Library element, so the window and the
// panel keep one set of rules; an answer is "" (done), a sentence (a refusal, 13 S121) or JSON
// ({row, key} after a duplicate, {error, code} for not_found, bad_args, failed).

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

    // A refusal sentence or {error, code} of a run made through the panel's Action Library element.
    function ran(text) {
        return FlowActions.answer(text)
    }
    function rowArg(about) {
        return arg("row", "string", true, about || "The row's key or shown name (a name two rows share is bad_args, naming the keys).")
    }

    return [
        // ---- The docked Action Library (13 S176, S177; 16 S157-S161, S171, S189) ------------
        a("library.select", "Select a Plain Action",
          function(args) { w.libraryPanel.selectRow(String(args.row)) },
          { args: [ rowArg() ] }),
        a("library.filter", "Filter the Action Library",
          function(args) {
              var r
              if (args.find !== undefined)
                  r = FlowActions.answer(w.editor.libraryFilter(String(args.find)))
              if (args.show !== undefined || args.level !== undefined) {
                  var view = FlowActions._json(w.editor.libraryView(args.show === undefined ? "" : String(args.show),
                                                                    args.level === undefined ? "" : String(args.level)))
                  if (view && view.error !== undefined)
                      return view
              }
              if (args.fits !== undefined) {
                  var now = FlowActions._json(w.editor.libraryJson) || {}
                  var on = !!(now.fits && now.fits.on)
                  if (on !== (String(args.fits) !== "any"))
                      r = FlowActions.answer(w.editor.fitsToggle())
              }
              return r
          },
          { args: [ arg("find", "string", false, "The text in Find."),
                    arg("fits", "choice", false, "any: every row; control: only what fits the shown control.", ["any", "control"]),
                    arg("show", "choice", false, "Which groups: all, only the Plain actions, or only the flows.", ["all", "actions", "flows"]),
                    arg("level", "choice", false, "Which flows: any, Simple or Advanced.", ["any", "simple", "advanced"]) ] }),
        a("library.open", "Open Library",
          function(args) { return ran(w.libraryPanel.openLibrary(args.row === undefined ? "" : String(args.row))) },
          { args: [ arg("row", "string", false, "The row to show in the window: its key or shown name.") ] }),
        a("library.duplicateToMine", "Duplicate to Mine",
          function(args) { return ran(w.libraryPanel.duplicateToMine(String(args.row))) },
          { args: [ rowArg() ] }),
        a("library.rename", "Rename...",
          function(args) {
              return ran(w.libraryPanel.rename(String(args.row), args.name === undefined ? undefined : String(args.name)))
          },
          { args: [ rowArg(), arg("name", "string", false, "The new name; left out, the row's name is typed over.") ] }),
        a("library.describe", "Edit Description...",
          function(args) {
              return ran(w.libraryPanel.describe(String(args.row), args.description === undefined ? undefined : String(args.description)))
          },
          { args: [ rowArg(), arg("description", "string", false, "The new description; left out, the Action Library window opens on the row to type it.") ] }),
        a("library.delete", "Delete...",
          function(args) { return ran(w.libraryPanel.askDelete(String(args.row))) },
          { destructive: true, undoable: false, args: [ rowArg() ] }),
        a("library.showInFolder", "Show in Folder",
          function(args) { return ran(w.libraryPanel.showInFolder(String(args.row))) },
          { args: [ rowArg() ] })
    ]
}
