// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// The Binding Flow Editor's declared actions for making flows (13 S178; 16 S177-S187): Save as
// Flow…, Import Flow… and Export Flow…, under the window's key `flowEditor`. The window adds
// this list to the others:
//
//   Commands.defineActions(_actions, FlowActions.list(_win).concat(FlowMakeActions.list(_win)))
//
// w is the window (WindowBindingFlowEditor.qml): its `editor` (the FlowEditor) and `makeFlows`
// (FlowMakeFlows.qml). None is greyed while the profile runs (13 S175): they change nothing in
// the profile. A run answers as flow_actions.js does: undefined is done, a refusal is
// Commands.refused (action.run answers {ran: false, reason}), any other object is the run's
// result. A taken name opens the question of S183, which action.run answers as `asked`.

function list(w) {
    // The id written with the window's key, so the action guard finds it (`flowEditor.<id>`).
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
    function refusal(text) {
        return Menus.Commands.refused(String(text))
    }

    return [
        // Save as Flow… (S177, S178): with no name it opens the box; with one it saves the
        // selected boxes into Mine at once.
        a("flow.save", "Save as Flow…",
          function(args) {
              if (args.name === undefined) {
                  var why = String(w.makeFlows.saveAsFlow() || "")
                  return why.length ? refusal(why) : undefined
              }
              var r = w.makeFlows.saveNow(args)
              if (r.refused !== undefined)
                  return refusal(r.refused)
              if (r.saved !== undefined)
                  return { item: { key: r.saved, name: r.name } }
              return undefined
          },
          { args: [ arg("name", "string", false, "The flow's name (one line, 40 characters); left out, the box opens."),
                    arg("description", "string", false, "What the flow does."),
                    arg("level", "choice", false, "Simple or Advanced (Advanced when left out).", ["simple", "advanced"]) ],
            enabled: function() { return String(w.editor.saveFlowReason).length === 0 },
            reason: function() { return String(w.editor.saveFlowReason) } }),

        // Import Flow… (S185-S187): with a path it imports that file and opens no box.
        a("flow.import", "Import Flow…",
          function(args) {
              if (args.path === undefined) {
                  w.makeFlows.files.importPick()
                  return undefined
              }
              var r = w.makeFlows.files.importPaths([String(args.path)])
              if ((r.refused || []).length)
                  return refusal(r.refused[0])
              return { added: (r.added || []).map(function(item) { return item.name }) }
          },
          { args: [ arg("path", "string", false, "A .gflow file; left out, the Open box opens.") ] }),

        // Export Flow… (S184): a flow of the Library by its shown name or key; with a path it
        // writes the file there and opens no box.
        a("flow.export", "Export Flow…",
          function(args) {
              var key = w.makeFlows.keyOf(args.item)
              if (args.path === undefined) {
                  w.makeFlows.files.exportPick(key)
                  return undefined
              }
              var r = w.makeFlows.files.exportTo(key, String(args.path))
              if (r.refused !== undefined)
                  return refusal(r.refused)
              return { path: r.path }
          },
          { args: [ arg("item", "string", true, "The flow's shown name, or its key when two share a name."),
                    arg("path", "string", false, "Where to write it; left out, the Save box opens.") ] })
    ]
}
