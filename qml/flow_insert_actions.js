// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The Binding Flow Editor's insert actions (13 S172, S177; 16 S189-S204; contract D 4): the
// insert of an Action Library item (moved here from flow_actions.js; it goes in at once with the
// plan's own picks, 16 S194-S197) and the Setup tree's connection onto a box (S204).
// flow_actions.js's list() adds them with its own helpers:
//
//   .concat(InsertActions.actions(w, arg, edit, answer, _withBox, _boxPoint))
//
// a(id, text, run, o) declares "flowEditor." + id (the shape flow_actions.js's a() makes, here
// again so the action guard reads this file's ids from the file itself); arg(name, type,
// required, about) one argument; edit(o) greys a run while the profile is running ("The profile is running.");
// answer(text) turns an invokable's answer into the run's (R3); _withBox(w, name, f) resolves a
// box argument through the editor's boxNamed (13 S170); _boxPoint(args) is the drop point [x, y]
// (null when both are left out: "no point"; one of the two left out is bad_args, 13 S174).

// What the editor is given for a point (flow_editor_model.rs `place_of`): "" for no point (null), else
// the pair [x, y] as JSON, so a negative pair is a point and nothing but "" means none.
function pointText(at) {
    return at === null ? "" : JSON.stringify({ x: at[0], y: at[1] })
}

function a(id, text, run, o) {
    var s = { id: "flowEditor." + id, text: text, run: run }
    for (var k in (o || {}))
        s[k] = o[k]
    return s
}

function actions(w, arg, edit, answer, _withBox, _boxPoint) {
    return [
        a("flow.insert", "Insert",
          function(args) {
              function put(onto) {
                  var at = _boxPoint(args), item = String(args.item)
                  if (args.sendTo === undefined && args.create === undefined)
                      return answer(w.editor.insertItem(item, pointText(at), onto))
                  var create = args.create === undefined ? -1 : (args.create ? 1 : 0)
                  var sendTo = args.sendTo === undefined ? "" : String(args.sendTo)
                  return answer(w.editor.insertWith(item, pointText(at), onto, sendTo, create))
              }
              // An empty or missing onto is no box: a drop on empty map (66 a, LG11).
              var onto = args.onto === undefined || args.onto === null ? "" : String(args.onto)
              return onto === "" ? put("") : _withBox(w, onto, put)
          },
          edit({ args: [ arg("item", "string", true, "A Plain action's or an Action Library item's shown name, or its key (plain:<tag>, builtIn:<n>, file:<file name>)."),
                         arg("x", "number", false, "Where it is dropped (a drawn place); left out, it is connected to the shown control (16 S189)."),
                         arg("y", "number", false, "Where it is dropped."),
                         arg("onto", "string", false, "The box it is dropped on; empty or left out, none (a drop on empty map)."),
                         arg("sendTo", "string", false, "Where the flow's outputs go instead of the program's own pick: \"vJoy 4=vJoy 1\", several joined by commas."),
                         arg("create", "bool", false, "False: the modes the flow tests and the Logical Device and OSC items it names are not made (by default every one is).") ] })),

        // ---- the Setup tree onto a box (16 S204; 13 S172) ----------------------------------
        a("connection.fromSetup", "Connect a Control",
          function(args) {
              return _withBox(w, args.target, function(id) {
                  return answer(w.editor.fromSetup(String(args.device), String(args.control), id))
              })
          },
          edit({ args: [ arg("device", "string", true, "The device, as flowEditor.show.control names it."),
                         arg("control", "string", true, "The control, as flowEditor.show.control names it."),
                         arg("target", "string", true, "The box it is connected to: its id or a label one box has.") ] }))
    ]
}
