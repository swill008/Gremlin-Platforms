// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus
.import "confirm.js" as Confirm

// The Action Library window's declared actions (13 S179; 16 S210): one list, written once, that
// the window declares under its key `actionLibrary` when it opens. Every button, filter, row,
// menu row and key of the window runs one of these through the window's act(id, args), and the
// control API's action.run runs the same function, so a click and an agent can't drift (R2). A
// run calls the window's ActionLibrary element and answers with what it gives (R3): "" is done;
// a sentence is a refusal (Commands.refused, which action.run answers as {ran: false, reason});
// `{error, code}` (not_found, bad_args, failed) is answered as that code; other JSON is the
// result. Which row may be renamed, deleted and so on is the Rust rules' one answer
// (action_library_window/runs.rs), so no run here decides it a second time. Nothing here is
// greyed while the profile is running (16 S175).
//
//   Commands.defineActions(_actions, LibraryActions.list(_win))
//
// w is the window (WindowActionLibrary.qml): its `library` (the ActionLibrary element), and
// the window functions named below (focusList, setFindText, openRename, openDescription) and
// `files`, C's shared FlowFileBoxes (the Open and Save boxes, the one import message).

function _json(text) {
    try {
        return JSON.parse(text)
    } catch (e) {
        return null
    }
}

// An element's answer as a run's result (R3).
function answer(text) {
    var t = String(text === undefined || text === null ? "" : text)
    if (!t.length)
        return undefined
    var j = _json(t)
    if (j !== null && typeof j === "object")
        return j
    return Menus.Commands.refused(t)
}

// Mine or Imported only (16 S171, S172, S174): the Delete question's own check, which answers
// the rules' refusal for a built-in or a Plain action and not_found / bad_args for a row that
// names nothing or several. Null when the row may be changed, else the run's answer.
function _refusedChange(w, row) {
    var r = answer(w.library.deleteQuestion(String(row)))
    return r && typeof r.title === "string" ? null : r
}

// 16 S164 (B-Q9 a): Export Flow… of a Plain action.
var ONLY_A_FLOW = "Only a flow can be exported."

// The key of a row named by its key or its shown name: the item menu's own lookup (the rules',
// read-only), or its {error, code} (not_found, bad_args) as the run's answer.
function _keyOf(w, row) {
    var r = answer(w.library.menuJson(String(row), "window"))
    return r && typeof r.row === "string" ? r.row : r
}

function list(w) {
    function a(id, text, run, o) {
        var s = { id: "actionLibrary." + id, text: text, run: run }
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
    var rowArg = arg("row", "string", true, "The row's key or its shown name.")
    return [
        a("select", "Select an Item",
          function(args) {
              var r = answer(w.library.select(String(args.row)))
              if (r === undefined)
                  w.focusList()
              return r
          },
          { args: [ rowArg ] }),
        a("filter", "Filter the Action Library",
          function(args) {
              var r
              if (args.find !== undefined) {
                  r = answer(w.library.setFind(String(args.find)))
                  w.setFindText(String(args.find))
              }
              if (args.show !== undefined || args.level !== undefined || args.fits !== undefined) {
                  r = answer(w.library.filter(args.show === undefined ? "" : String(args.show),
                                              args.level === undefined ? "" : String(args.level),
                                              args.fits === undefined ? "" : String(args.fits)))
              }
              return r
          },
          { args: [ arg("find", "string", false, "The text in Find."),
                    arg("show", "choice", false, "Which rows show.", ["all", "actions", "flows"]),
                    arg("level", "choice", false, "Which flows show by their tag.", ["any", "simple", "advanced"]),
                    arg("fits", "choice", false, "Only what fits this kind of control.", ["any", "button", "axis", "hat"]) ] }),
        a("duplicateToMine", "Duplicate to Mine",
          function(args) { return answer(w.library.duplicate(String(args.row))) },
          { args: [ rowArg ] }),
        a("rename", "Rename…",
          function(args) {
              if (args.name !== undefined)
                  return answer(w.library.rename(String(args.row), String(args.name)))
              var refused = _refusedChange(w, args.row)
              if (refused)
                  return refused
              w.openRename(String(args.row))
              return undefined
          },
          { args: [ rowArg, arg("name", "string", false, "The new name (one line, up to 40 characters); left out, the Rename box opens on it.") ] }),
        a("describe", "Edit Description…",
          function(args) {
              if (args.description !== undefined)
                  return answer(w.library.describe(String(args.row), String(args.description)))
              var refused = _refusedChange(w, args.row)
              if (refused)
                  return refused
              w.openDescription(String(args.row))
              return undefined
          },
          { args: [ rowArg, arg("description", "string", false, "The new description (any length); left out, the description is ready to type.") ] }),
        a("delete", "Delete…",
          function(args) {
              var row = String(args.row)
              var q = answer(w.library.deleteQuestion(row))
              if (!q || typeof q.title !== "string")
                  return q
              Confirm.ask(w, {
                  title: q.title, text: q.text, undoable: false, action: q.yes, cancelText: q.no,
                  onAccept: function() { w.library.deleteRow(row) }
              })
              return undefined
          },
          { args: [ rowArg ], destructive: true, undoable: false }),
        a("showInFolder", "Show in Folder",
          function(args) { return answer(w.library.showInFolder(String(args.row))) },
          { args: [ rowArg ] }),
        // Export Flow… (16 S164, S184): a flow, built-ins too; with a path it is written there and
        // no box opens, without one C's Save box opens on `<name>.gflow`.
        a("export", "Export Flow…",
          function(args) {
              var found = _keyOf(w, args.row)
              if (typeof found !== "string")
                  return found
              if (found.indexOf("plain:") === 0)
                  return Menus.Commands.refused(ONLY_A_FLOW)
              if (args.path === undefined) {
                  w.files.exportPick(found)
                  return undefined
              }
              var r = w.files.exportTo(found, String(args.path))
              if (r.refused !== undefined)
                  return Menus.Commands.refused(String(r.refused))
              return { path: r.path }
          },
          { args: [ rowArg, arg("path", "string", false, "Where to write it; left out, the Save box opens.") ] }),
        // Import Flow… (16 S185-S187; 13 S180): with a path that file is imported and no box opens,
        // without one C's Open box opens; a .gflow drop on the window runs the same import.
        a("importFlow", "Import Flow…",
          function(args) {
              if (args.path === undefined) {
                  w.files.importPick()
                  return undefined
              }
              var r = w.files.importPaths([String(args.path)])
              if ((r.refused || []).length)
                  return Menus.Commands.refused(String(r.refused[0]))
              return { added: (r.added || []).map(function(item) { return item.name }) }
          },
          { args: [ arg("path", "string", false, "A .gflow file; left out, the Open box opens.") ] })
    ]
}
