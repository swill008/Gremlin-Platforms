// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_actions.js" as FlowActions
.import "flow_values.js" as Values

// The Binding Flow Editor's declared actions for editing a box's values on the chart (13 S119;
// 16 S83-S92, S324-S328; contract 4): the same pattern as flow_actions.js (one list, written
// once, declared under the key `flowEditor`). A click, a key and `action.run` run one function
// (R2). A value is named by its declared `key`; a box as 13 S170 says (its id, or a label one
// box has).
//
//   Commands.defineActions(_actions, FlowActions.list(_win).concat(FlowValueActions.list(_win)))
//
// w is the window (WindowBindingFlowEditor.qml): `editor` (the FlowEditor: valueEdit,
// valueChoices, valueCheck, valueSet, valueCancel, valueEditing, boxesEdit, boxesSet),
// `canvas` (`selection.boxIds`, `valueRect(box, key)`: the value's place in screen pixels),
// `valueEditor` (FlowValueEditor), `valueList` (FlowValueList), `boxesDialog` (FlowBoxesSettings)
// and `act`. Only the actions that change the profile are greyed while it runs, with "The profile
// is running." (13 S175).

var RUNNING = FlowActions.RUNNING

function _place(w, box, key) {
    var r = w.canvas && w.canvas.valueRect ? w.canvas.valueRect(box, key) : null
    return r || { x: 0, y: 0, width: 0, height: 0 }
}

// The answer of a value's invokable that gives JSON or a refusal sentence: the object when it is
// one (a result, or the `{error, code}` as is), else FlowActions.answer's refusal.
function _object(text) {
    var t = String(text === undefined || text === null ? "" : text)
    var j
    try {
        j = JSON.parse(t)
    } catch (e) {
        return { refusal: FlowActions.answer(t) }
    }
    if (j === null || typeof j !== "object" || typeof j.refused === "string")
        return { refusal: FlowActions.answer(t) }
    return { value: j }
}

// Opens the value in place: a number or text over the value, a list under it, a card as the settings
// window. Gives the result the action answers ({value, editor, text, shared?}).
function openValue(w, box, key) {
    var o = _object(w.editor.valueEdit(box, key))
    if (o.refusal !== undefined)
        return o.refusal
    var j = o.value
    if (j.error !== undefined)
        return j
    var rect = _place(w, box, j.value)
    var shown = {}
    for (var k in j)
        shown[k] = j[k]
    shown.box = box
    if (j.editor === "card") {
        w.act("box.edit", { box: box })
    } else if (j.editor === "list") {
        var c = _object(w.editor.valueChoices(box, j.value))
        if (c.refusal !== undefined)
            return c.refusal
        w.valueList.beginWith(shown, c.value.choices || [], rect)
    } else {
        w.valueEditor.beginWith(shown, rect, j)
    }
    return j
}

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
    function stopped() { return !w.editor.running }
    function running() { return RUNNING }
    function edit(extra) {
        var o = { enabled: stopped, reason: running }
        for (var k in (extra || {}))
            o[k] = extra[k]
        return o
    }
    var boxArg = arg("box", "string", true, "The box's id as bindings.get gives it, or a label one box has (a control box: its start's id).")
    var valueArg = arg("value", "string", true, "The value's key, as the box declares it (box.value.edit lists them when one is wrong).")
    function closeValues() {
        if (w.valueEditor && w.valueEditor.isOpen)
            w.valueEditor.closeNow()
        if (w.valueList && w.valueList.isOpen)
            w.valueList.closeNow()
    }
    function valueOpen() { return !!w.editor.valueEditing }
    function boxesOpen() { return !!(w.boxesDialog && w.boxesDialog.isOpen) }

    return [
        a("box.value.edit", "Edit a Value in Place",
          function(args) {
              return FlowActions._withBox(w, args.box, function(id) {
                  return openValue(w, id, args.value === undefined ? "" : String(args.value))
              })
          },
          edit({ args: [ boxArg, arg("value", "string", false, "The value's key; left out, the box's first value.") ] })),

        a("box.value.choices", "List a Value's Choices",
          function(args) {
              return FlowActions._withBox(w, args.box, function(id) {
                  return FlowActions.answer(w.editor.valueChoices(id, String(args.value)))
              })
          },
          { args: [ boxArg, valueArg ] }),

        a("box.value.check", "Check a Typed Value",
          function(args) {
              return FlowActions._withBox(w, args.box, function(id) {
                  var answer = w.editor.valueCheck(id, String(args.value), String(args.text))
                  // A box or value that isn't there: the program's {error, code}, as is (contract 4).
                  var o = _object(answer)
                  if (o.value !== undefined && typeof o.value.error === "string")
                      return o.value
                  var reason = Values.refusalOf(answer)
                  return reason === "" ? { ok: true } : { ok: false, reason: reason }
              })
          },
          { args: [ boxArg, valueArg, arg("text", "string", true, "The text typed.") ] }),

        a("box.value.set", "Change a Value",
          function(args) {
              return FlowActions._withBox(w, args.box, function(id) {
                  var key = String(args.value)
                  // `confirm` is a control box's Treat as that removes connections: 05 S46's yes.
                  // The invokable takes all four arguments (a Qt invokable has one arity).
                  var r = w.editor.valueSet(id, key, JSON.stringify(args.to), !!args.confirm)
                  var sentence = Values.refusalOf(r)
                  if (sentence === "")
                      closeValues()
                  return FlowActions.answer(r)
              })
          },
          edit({ args: [ boxArg, valueArg,
                         arg("to", "string", true, "The typed text, a number, a choice's value, or {new: \"<name>\"} for New Mode...."),
                         arg("confirm", "bool", false, "A control box's Treat as that removes connections: the yes to the question.") ] })),

        a("box.value.cancel", "Cancel the Open Value",
          function() {
              w.editor.valueCancel()
              closeValues()
          },
          { enabled: valueOpen, reason: function() { return "No box's value is open." } }),

        a("boxes.edit", "Edit Settings of Several Boxes",
          function(args) {
              var ids = []
              if (args.boxes === undefined) {
                  ids = w.canvas.selection.boxIds.slice()
              } else {
                  var names = String(args.boxes).split(",")
                  for (var i = 0; i < names.length; i++) {
                      var r = FlowActions._withBox(w, names[i].trim(), function(id) { return id })
                      if (typeof r !== "string")
                          return r
                      ids.push(r)
                  }
              }
              if (ids.length < 2)
                  return FlowActions.answer("Pick two or more boxes first.")
              var o = _object(w.editor.boxesEdit(JSON.stringify(ids)))
              if (o.refusal !== undefined)
                  return o.refusal
              if (o.value.error === undefined)
                  w.boxesDialog.openWith(o.value)
              return o.value
          },
          edit({ args: [ arg("boxes", "string", false, "Two or more box ids or labels, separated by commas; left out, the selected boxes.") ] })),

        a("boxes.set", "Change a Value of the Several-Box Window",
          function(args) {
              var key = String(args.value)
              var r = key === "activateOnPress" ? w.boxesDialog.setActivation("press", !!args.to)
                    : key === "activateOnRelease" ? w.boxesDialog.setActivation("release", !!args.to)
                    : w.boxesDialog.setField(key, args.to)
              return r === "" ? undefined : FlowActions.answer(r)
          },
          { args: [ arg("value", "string", true, "A value's key, or label, activateOnPress, activateOnRelease."),
                    arg("to", "string", true, "The new value.") ],
            enabled: function() { return boxesOpen() && stopped() },
            reason: function() { return w.editor.running ? RUNNING : "No several-box window is open." } })
    ]
}
