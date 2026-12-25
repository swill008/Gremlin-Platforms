// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus
.import "flow_insert_actions.js" as InsertActions
.import "flow_frames.js" as FlowFrames
.import "flow_snap.js" as Snap
.import "flow_text.js" as Sizes
.import "flow_leader_actions.js" as LeaderActions
.import "flow_layout_actions.js" as LayoutActions
.import "flow_unbound_actions.js" as UnboundActions
.import "flow_clipboard_actions.js" as ClipboardActions

// The Binding Flow Editor's declared actions (13 S161, S168-S177; 16 S61): one list, written
// once, that the window declares under its key `flowEditor` when it opens. Every menu row,
// key, button, panel row and canvas gesture runs one of these through the window's
// act(id, args) (Commands.runOwn), and the control API's action.run runs the same function,
// so a click and an agent can't drift (R2). A run calls the editor's invokable and answers
// with what it gives (R3): "" is done; a sentence is a refusal (Commands.refused, which
// action.run answers as {ran: false, reason}); `{"refused": ...}` the same; any other JSON
// (`{box}`, `{binding}`, show_control's `{error, code}`) is the run's result. A run whose
// argument names a box (`box`, `from`, `to`, `onto`, `after.box`) asks the editor's
// boxNamed first and answers its {error, code} as is (13 S170, S172, S173).
//
//   Commands.defineActions(_actions, FlowActions.list(_win))
//
// w is the window (WindowBindingFlowEditor.qml): its `editor` (the FlowEditor), `canvas`,
// `panels` (FlowPanelState), `boxDialog` (FlowBoxSettings), `libraryPanel`, and the window
// functions named below. Only the actions that change the profile are greyed while it is
// running, with "The profile is running." (13 S175, 04 S49).

var RUNNING = "The profile is running."

function _json(text) {
    try {
        return JSON.parse(text)
    } catch (e) {
        return null
    }
}

// An invokable's answer as a run's result (R3).
function answer(text) {
    var t = String(text === undefined || text === null ? "" : text)
    if (!t.length)
        return undefined
    var j = _json(t)
    if (j !== null && typeof j === "object") {
        if (typeof j.refused === "string")
            return Menus.Commands.refused(j.refused)
        return j
    }
    return Menus.Commands.refused(t)
}

// box.add's point (13 S174): both left out (absent or null) is null, "no point": laid out on the next
// free row (16 S99); any given pair, a negative one too, is [x, y], a world point. One of the two
// left out is bad_args naming it.
function _boxPoint(args) {
    var noX = args.x === undefined || args.x === null
    var noY = args.y === undefined || args.y === null
    if (noX !== noY)
        throw Menus.Commands.fail("bad_args", (noX ? "x" : "y") + " is missing: give both x and y, or neither.")
    return noX ? null : [Math.round(Number(args.x)), Math.round(Number(args.y))]
}

// A box named by its id, a start's id or a label exactly one box has (13 S170, S172): f(id)'s
// answer, or box_named's {error, code} object as is (not_found, bad_args; 2.1).
function _withBox(w, name, f) {
    var b = _json(String(w.editor.boxNamed(String(name)) || "")) || {}
    return typeof b.box === "string" ? f(b.box) : b
}

// A connection's or an inserted box's out point left out where the box has several: the
// sentence "Name the point: <names>." is bad_args (13 S172); any other answer as answer().
function _pointAnswer(text) {
    var t = String(text || "")
    var j = _json(t)
    var sentence = j !== null && typeof j === "object" && typeof j.refused === "string" ? j.refused : t
    if (/^Name the point:/.test(sentence))
        throw Menus.Commands.fail("bad_args", sentence)
    return answer(t)
}

// The selection's counts, from the editor's selectionJson ({boxes, leaders, spine, frames}); `central`
// counts its central boxes ("central/<id>", 16 S72).
function _selected(w) {
    var s = _json(String(w.editor.selectionJson || "{}")) || {}
    var ids = s.boxes || []
    var central = ids.filter(function(id) { return String(id).indexOf("central/") === 0 }).length
    // FRAMES hook (pf9/frames): selected frames count for Delete only (16 S342).
    var leaders = s.leaders || []
    // A loose leader is layout: deleting only those (or a spine) works while running (16 S93).
    var attached = leaders.filter(function(id) {
        var l = LeaderActions.leaderOf(w, id)
        return !l || !l.loose
    }).length
    return { boxes: ids.length, all: ids.length + leaders.length, central: central,
             frames: (s.frames || []).length, loose: leaders.length - attached, spine: !!s.spine }
}

// When the rows that work on the selection can be used: the one rule that both the menus
// (FlowMenuBar.qml binds each row's enabled to it) and the declared actions (action.list,
// action.run) read, so an action's state is its control's (13 S127). Delete and Duplicate
// change the profile, so not while it is running; Tidy, Align and Distribute only move boxes
// and work while it is running (16 S93, S100, S101). A duplicate of a named box (the box's
// right-click menu) needs no selection. Delete of central boxes alone splits them into gates,
// layout only, so it works while running too (16 S72, question 37 a).
function canDelete(w) {
    var s = _selected(w)
    // FRAMES hook (pf9/frames, 16 S343): a frame is layout, so a selection of frames alone is
    // deleted while the profile is running too, as a move is (16 S93).
    // A selected spine is deleted alone (Delete Spine, a move: works while running too).
    if (s.spine)
        return true
    if (s.all === 0)
        return s.frames > 0
    return !w.editor.running || s.all === s.central + s.loose
}
function canDuplicate(w, box) {
    return !w.editor.running && (box !== undefined || _selected(w).boxes === 1)
}
function canTidySelection(w) {
    return _selected(w).boxes > 0
}
// Resize and Reset Size (16 S372-S374): a size the person gave is in the chart as `size.saved`
// (a binding's gates as `gate_sizes.<gate>.saved`). Reset Size and Reset All Sizes are greyed when
// nothing named has one; all three are layout and work while the profile is running (16 S93).
function _sizedId(item, saved, prefix) {
    // A box and a central box have an `id` (a central box's item id is "central/<id>", `prefix`);
    // a binding entry (a start) has its `start`.
    var id = item && typeof item === "object" ? (typeof item.id === "string" ? item.id : item.start) : undefined
    if (typeof id !== "string")
        return
    id = prefix + id
    if (item.size && item.size.saved)
        saved[id] = true
    var g = item.gate_sizes || {}
    if (g.mode && g.mode.saved)
        saved[id + "/mode"] = true
    if (g.claim && g.claim.saved)
        saved[id + "/claim"] = true
}
function sizedIds(w) {
    var c = _json(String(w.editor.chartJson || "{}")) || {}
    var saved = {}
    for (var key in c) {
        var list = c[key]
        if (Array.isArray(list))
            list.forEach(function(item) { _sizedId(item, saved, key === "central" ? "central/" : "") })
    }
    return saved
}
function hasSizes(w) {
    return Object.keys(sizedIds(w)).length > 0
}
function canResetSize(w, ids) {
    var saved = sizedIds(w)
    var named = ids.length > 0 ? ids : (_json(String(w.editor.selectionJson || "{}")) || {}).boxes || []
    // A central box is named by its item id, `central/<id>`, as sizedIds() keeps it.
    return named.some(function(id) { return saved[id] === true })
}
// Options › Auto-Adjust Items While Resizing (LG8 59 a): the editor's `optionsJson` key; on
// when it isn't there.
var AUTO_ADJUST = "flow-editor-auto-adjust"
function autoAdjustOn(w) {
    var o = _json(String(w.editor.optionsJson || "{}")) || {}
    return o[AUTO_ADJUST] !== false
}
function _idList(text) {
    return String(text === undefined || text === null ? "" : text).split(",")
        .map(function(s) { return s.trim() }).filter(function(s) { return s.length > 0 })
}
function whyResetSize() { return "That box already has its normal size." }
function whyResetAllSizes() { return "Every box already has its normal size." }

function canAlign(w) {
    return _selected(w).boxes > 1
}
function canDistribute(w) {
    return _selected(w).boxes > 2
}
// View › Clear Guides: there is a ruler guide (chart_json's `guides`); it works while running.
function hasGuides(w) {
    var c = _json(String(w.editor.chartJson || "{}")) || {}
    var g = c.guides || {}
    return (g.xs || []).length + (g.ys || []).length > 0
}
// View › Zoom to Selection: anything selected; it works while the profile runs.
function canZoomToSelection(w) {
    return _selected(w).all > 0
}

// The reason each selection row is greyed, from the one rule above (13 S121: it says what is
// missing). The running sentence comes first for the rows that change the profile.
function whyDelete(w) {
    // FRAMES (pf9/frames, 16 S343): with nothing selected the missing thing is a selection (a
    // frame can be deleted while running); a box or a connection selected is greyed by the Run.
    var s = _selected(w)
    if (s.all === 0 && s.frames === 0)
        return "Select a box, a connection or a frame to delete."
    return RUNNING
}
function whyTidySelection() { return "Select a box to tidy." }
function whyAlign() { return "Select two or more boxes to align." }
function whyDistribute() { return "Select three or more boxes to distribute." }

// View › Show Only a Mode (D-16-MODE-DIM): the profile's modes in Manage Modes' order (chart_json's
// `modes`), and the one rule both the submenu (FlowMenuBar.qml) and the two declared actions read:
// it is greyed, with ONE_MODE, while the profile has one mode (nothing to fade).
var ONE_MODE = "The profile has one mode."
function modeNames(w) {
    var modes = w.canvas && w.canvas.chart ? w.canvas.chart.modes || [] : []
    return modes.map(function(m) { return String(m.mode) })
}
function canShowMode(w) {
    return modeNames(w).length > 1
}
function whyShowMode(w) {
    return canShowMode(w) ? "" : ONE_MODE
}

// Move Earlier / Move Later on a connection already first / last on its point (16 S21): the
// editor says why, "" when it can move. A list with no connection named is not greyed.
function moveWhy(w, args, earlier) {
    if (!args || args.connection === undefined || args.connection === null)
        return ""
    return String(w.editor.connectionMoveReason(String(args.connection), earlier) || "")
}

// Move Earlier / Move Later on a control box already first / last among its control's bindings in
// its mode (16 S21): the editor says why, "" when it can move. A list with no binding named is not
// greyed.
function bindingMoveWhy(w, args, earlier) {
    if (!args || args.binding === undefined || args.binding === null)
        return ""
    return String(w.editor.bindingMoveReason(String(args.binding), earlier) || "")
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
    // The actions that change the profile (13 S172, S174, S175).
    function edit(extra) {
        var o = { enabled: stopped, reason: running }
        for (var k in (extra || {}))
            o[k] = extra[k]
        return o
    }
    var boxArg = arg("box", "string", true, "The box's id as bindings.get gives it, or a label one box has.")
    // Selecting and moving take every item of the chart (D-16-MOVE-ANY): a box, a gate, a chip,
    // a central box (16 S72).
    var itemArg = arg("box", "string", true, "The box's id as bindings.get gives it, or a label one box has; "
                      + "a gate as \"<start>/mode\" or \"<start>/claim\"; a mode's inherited chip as \"inherited/<mode>\"; "
                      + "a central box as \"central/<id>\".")
    var connectionArg = arg("connection", "string", true, "The connection's id as bindings.get gives it.")
    var bindingArg = arg("binding", "string", true, "The binding's id (its start's id, as bindings.list gives it).")
    var onArg = arg("on", "bool", false, "On or off; left out, it flips.")
    var panelArg = arg("panel", "choice", true, "The side panel.", ["setup", "library"])
    var axisArg = arg("axis", "choice", true, "x for a vertical guide (from the left ruler), y for a horizontal one (from the top ruler).", ["x", "y"])
    var guideArg = arg("index", "int", true, "Which guide of that axis, from 0, as the chart's guides list them.")
    // An `on` left out flips the row.
    function _on(args, now) { return args && args.on !== undefined ? !!args.on : !now }
    // The several-box window (FlowBoxesSettings, contract edit-on-the-chart 3.9) is a settings
    // window too: OK and Cancel go to it while it is open.
    function boxesOpen() { return !!w.boxesDialog && w.boxesDialog.isOpen }
    function dialogOpen() { return w.boxDialog.isOpen }
    function settingsOpen() { return dialogOpen() || boxesOpen() }
    function dialogWhy() {
        return w.editor.running ? RUNNING : "No box's settings are open."
    }

    return [
        // ---- File, Help (13 S169) ----------------------------------------------------------
        a("window.close", "Close", function() { w.closeWindow() }, { shortcut: "Ctrl+W" }),
        a("help", "Help", function() { w.openHelp() }, { shortcut: "F1" }),
        a("shortcuts.open", "Keyboard Shortcuts…", function() { w.openShortcuts() }, { shortcut: "Ctrl+K" }),

        // ---- Undo (13 S168; 16 S84, S93) ---------------------------------------------------
        a("undo", "Undo", function() { return answer(w.editor.undo()) },
          { shortcut: "Ctrl+Z", enabled: function() { return w.editor.canUndo },
            reason: function() { return w.undoWhy() } }),
        a("redo", "Redo", function() { return answer(w.editor.redo()) },
          { shortcut: "Ctrl+Y", enabled: function() { return w.editor.canRedo },
            reason: function() { return w.redoWhy() } }),

        // ---- Looking (13 S169): allowed while the profile is running -----------------------
        a("show.control", "Show Only the Picked Control",
          function(args) {
              var r = w.showControl(String(args.device), String(args.control),
                                    args.mode === undefined ? "" : String(args.mode))
              return r === "" ? undefined : r
          },
          { args: [ arg("device", "string", true, "The device's GUID."),
                    arg("control", "string", true, "The control: \"<input type> <id>\" (\"button 3\") or its shown name."),
                    arg("mode", "string", false, "The mode; left out, the mode shown.") ] }),
        a("show.everything", "Show Everything",
          function() {
              var r = answer(w.editor.showEverything())
              if (r === undefined)
                  w.rememberShown(null)
              return r
          }),
        // View › Show Only a Mode (D-16-MODE-DIM): the other modes' items faint, nothing hidden and
        // nothing in the profile changed; kept with the view like Fade Highlights. Show Everything
        // leaves it as it is. A mode the profile lacks is Rust's not_found.
        a("show.mode", "Show Only a Mode",
          function(args) {
              var r = answer(w.editor.setModeFocus(String(args.mode)))
              w.keepView()
              return r
          },
          { args: [ arg("mode", "string", true, "The mode's name, as in Manage Modes.") ],
            enabled: function() { return canShowMode(w) }, reason: function() { return ONE_MODE } }),
        a("show.allModes", "All Modes",
          function() {
              var r = answer(w.editor.setModeFocus(""))
              w.keepView()
              return r
          },
          { enabled: function() { return canShowMode(w) }, reason: function() { return ONE_MODE },
            checked: function() { return String(w.editor.modeFocus || "") === "" } }),
        a("setup.select", "Pick in Setup",
          function(args) {
              var r = answer(w.editor.setupSelect(String(args.row)))
              if (r === undefined)
                  w.rememberPick(String(args.row))
              return r
          },
          { args: [ arg("row", "string", true, "The Setup row's id: \"<device>/<control>\", \"<device>/\", \"mode/<name>\" or \"output/<name>\".") ] }),
        a("setup.filter", "Filter Setup",
          function(args) {
              var now = _json(w.editor.setupJson) || {}
              var filter = args.filter === undefined ? String(now.filter || "all") : String(args.filter)
              var find = args.find === undefined ? String(now.find || "") : String(args.find)
              var r = answer(w.editor.setupFilter(filter, find))
              w.keepView()
              return r
          },
          { args: [ arg("filter", "choice", false, "All, the bound controls, or the controls with no binding.", ["all", "bound", "notBound"]),
                    arg("find", "string", false, "The text in Find a control….") ] }),
        a("fadeHighlights", "Fade Highlights",
          function(args) {
              var on = args.on !== undefined ? !!args.on : !w.editor.fadeHighlights
              var r = answer(w.editor.setFadeHighlights(on))
              w.keepView()
              return r
          },
          { args: [ onArg ], checked: function() { return w.editor.fadeHighlights } }),
        // View › Grid, Snap to Grid, Snap to Entities (16 S59, D-16-NO-BANDS): the Device
        // Mapping Editor's rows and keys (07 S133), program-wide (the window's, kept with the view).
        // View › Show Guides and Clear Guides (the user, grid question 22 a), the map editor's rows.
        a("guides.show", "Show Guides", function(args) { return answer(w.setGridPref("guidesOn", _on(args, w.guidesOn))) },
          { args: [ onArg ], shortcut: "Ctrl+;", checked: function() { return w.guidesOn } }),
        a("guides.clear", "Clear Guides", function() { return answer(w.editor.guidesClear()) },
          { enabled: function() { return hasGuides(w) }, reason: function() { return "There are no guides." } }),
        a("grid.show", "Show Grid", function(args) { return answer(w.setGridPref("gridOn", _on(args, w.gridOn))) },
          { args: [ onArg ], shortcut: "Ctrl+'", checked: function() { return w.gridOn } }),
        a("grid.size", "Grid Size", function(args) { return answer(w.setGridPref("gridSize", Number(args.size))) },
          { args: [ arg("size", "choice", true, "The grid's size, chart units.", Snap.SIZES.map(String)) ] }),
        a("snap.grid", "Snap to Grid", function(args) { return answer(w.setGridPref("snapOn", _on(args, w.snapOn))) },
          { args: [ onArg ], shortcut: "Ctrl+Shift+'", checked: function() { return w.snapOn } }),
        a("snap.entities", "Snap to Entities", function(args) { return answer(w.setGridPref("snapEntOn", _on(args, w.snapEntOn))) },
          { args: [ onArg ], shortcut: "Ctrl+Shift+;", checked: function() { return w.snapEntOn } }),
        // Rust's part of Snap to Grid (16 S340): new items with no drop point and imported blocks
        // land on this grid. The window sends it on open and at every change of Snap to Grid or
        // the Size; in memory only, never saved, no edit. No menu row.
        a("grid.snap", "Tell the Grid Settings",
          function(args) { return answer(w.editor.setSnapGrid(args.on ? Math.round(Number(args.size)) : 0)) },
          { args: [ arg("on", "bool", true, "Snap to Grid is on."),
                    arg("size", "int", true, "The grid's size, chart units.") ] }),
        // The Options menu (the user: "these should be in a new menu for options, so we have a
        // place to put them."; G7 question 68 a, G10 questions 71, 72 a): program settings, the
        // same for every profile; nothing goes in the profile and no History line. Switch the Map
        // is the program option the editor reads at each press (`followPresses`, 16 S106); the
        // text sizes are kept by the editor (`optionsJson`) and redraw the map at once.
        a("option.followSwitch", "Switch the Map to the Control You Move",
          function(args) { return answer(w.editor.setFollowPresses(_on(args, w.editor.followPresses))) },
          { args: [ onArg ], checked: function() { return w.editor.followPresses } }),
        // On by default (LG8, 56-59 a): growing an item moves only what it would overlap, in the
        // drag's direction; shrinking moves nothing back. The program's option, kept by the
        // editor (`optionsJson`'s flow-editor-auto-adjust, `setOption`).
        a("option.autoAdjust", "Auto-Adjust Items While Resizing",
          function(args) { return answer(w.editor.setOption(AUTO_ADJUST, String(_on(args, autoAdjustOn(w))))) },
          { args: [ onArg ], checked: function() { return autoAdjustOn(w) } }),
        a("option.textSize", "Text Size",
          function(args) {
              var k = Sizes.kind(String(args.kind))
              if (!k)
                  throw Menus.Commands.fail("bad_args", "kind is title, detail, label or note.")
              return answer(w.editor.setOption(k.key, String(Math.round(Number(args.size)))))
          },
          { args: [ arg("kind", "choice", true, "The kind of map text: box titles, box details, point labels or small notes.",
                        Sizes.KINDS.map(function(k) { return k.name })),
                    arg("size", "int", true, "The size in pixels at 100%: one Options › Text Size offers for that kind.") ] }),
        a("option.resetTextSizes", "Reset Text Sizes", function() { return answer(w.editor.resetTextSizes()) }),
        a("zoom", "Zoom", function(args) { return answer(w.editor.setZoom(Math.round(Number(args.percent)))) },
          { args: [ arg("percent", "int", true, "The zoom, 10 to 400 (Reset View is 100).") ] }),
        a("zoomToSelection", "Zoom to Selection", function() { w.canvas.zoomToSelection() },
          { shortcut: "Ctrl+2", enabled: function() { return canZoomToSelection(w) },
            reason: function() { return "Select a box to zoom to." } }),
        a("zoomFit", "Zoom to Fit", function() { w.canvas.zoomFit() }, { shortcut: "Ctrl+1" }),
        a("panel.fold", "Show or Fold a Panel",
          function(args) { w.panels.fold(String(args.panel), args.folded) },
          { args: [ panelArg, arg("folded", "bool", false, "Folded or shown; left out, it flips.") ] }),
        a("panel.pin", "Pin a Panel",
          function(args) { w.panels.pin(String(args.panel), args.pinned) },
          { args: [ panelArg, arg("pinned", "bool", false, "Pinned or not; left out, it flips.") ] }),
        a("panel.reset", "Reset Panels", function() { w.panels.reset() }),
        a("gate.open", "Open Module Setup",
          function(args) {
              var guid = String(w.editor.gateDevice(String(args.start)) || "")
              if (!guid.length)
                  throw Menus.Commands.fail("not_found", "No Claim gate is drawn on " + args.start + ".")
              return w.openModuleSetup(guid, String(args.start))
          },
          { args: [ arg("start", "string", true, "The binding's start id."),
                    arg("gate", "choice", true, "The gate.", ["claim"]) ] }),

        // ---- Selecting (13 S170) -----------------------------------------------------------
        a("select.box", "Select a Box",
          function(args) {
              return _withBox(w, args.box, function(id) { return answer(w.editor.selectBox(id, !!args.add)) })
          },
          { args: [ itemArg, arg("add", "bool", false, "Add it to the selection (Ctrl+click).") ] }),
        a("select.area", "Select an Area",
          function(args) {
              return answer(w.editor.selectArea(Number(args.x), Number(args.y), Number(args.width), Number(args.height)))
          },
          { args: [ arg("x", "number", true, "Left, a drawn place on the chart."), arg("y", "number", true, "Top."),
                    arg("width", "number", true, "Width."), arg("height", "number", true, "Height.") ] }),
        a("select.all", "Select All", function() { return answer(w.editor.selectAll()) }, { shortcut: "Ctrl+A" }),
        a("select.none", "Select None", function() { return answer(w.editor.selectNone()) }),

        // ---- Moving and arranging (13 S171): allowed while the profile is running ----------
        // The rest of the selection moves by the same offset, in Rust (move_box, 16 S96).
        a("box.move", "Move a Box",
          function(args) {
              return _withBox(w, args.box, function(id) {
                  return answer(w.editor.moveBox(id, Math.round(Number(args.x)), Math.round(Number(args.y))))
              })
          },
          { args: [ itemArg, arg("x", "number", true, "Its left as drawn on the world plane (a gate's less its control box's); a box this view doesn't draw takes it as its saved place."),
                    arg("y", "number", true, "Its top.") ] }),
        a("align", "Align", function(args) { return answer(w.editor.align(String(args.how))) },
          { args: [ arg("how", "choice", true, "Which edge or middle.", ["left", "center", "right", "top", "middle", "bottom"]) ],
            enabled: function() { return canAlign(w) }, reason: whyAlign }),
        a("distribute", "Distribute", function(args) { return answer(w.editor.distribute(String(args.how))) },
          { args: [ arg("how", "choice", true, "Across or down.", ["horizontal", "vertical"]) ],
            enabled: function() { return canDistribute(w) }, reason: whyDistribute }),
        // The person's central boxes (16 S70): layout only, so they run while the profile runs.
        a("gate.joinCentral", "Make a Central Box",
          function(args) { return answer(w.editor.joinCentral(String(args.start), String(args.gate))) },
          { args: [ arg("start", "string", true, "A path's start id: the binding whose gate is joined."),
                    arg("gate", "choice", true, "The gate.", ["mode", "claim"]) ] }),
        a("central.split", "Split into Gates",
          function(args) { return answer(w.editor.splitCentral(String(args.central))) },
          { args: [ arg("central", "string", true, "The central box's id, as chart_json's central gives it.") ] }),
        a("central.move", "Move a Central Box",
          function(args) {
              return answer(w.editor.moveCentral(String(args.central), Math.round(Number(args.x)), Math.round(Number(args.y))))
          },
          { args: [ arg("central", "string", true, "The central box's id."),
                    arg("x", "number", true, "Its left as a world point (its drawn place: one world plane, D-16-WORLD-CANVAS)."),
                    arg("y", "number", true, "Its top.") ] }),
        a("tidy.everything", "Tidy Everything", function() { return answer(w.editor.tidyEverything()) }),
        a("tidy.selection", "Tidy Selection", function() { return answer(w.editor.tidySelection()) },
          { enabled: function() { return canTidySelection(w) }, reason: whyTidySelection }),
        // Resizing (16 S372-S374; one drag is one Undo step, a layout step that works while the
        // profile is running). -1 is a side not given: the other stays as it was. A selected item
        // takes the selected items of its type with it (LG10, 60 a, 61 a: the editor does it);
        // `invert` (LG8, 58 a): Alt was held, the opposite of Options › Auto-Adjust Items While
        // Resizing for this one resize.
        a("box.resize", "Resize a Box",
          function(args) {
              return _withBox(w, args.id, function(id) {
                  var side = function(v) { return v === undefined || v === null ? -1 : Math.round(Number(v)) }
                  return answer(w.editor.resizeItem(id, Math.round(Number(args.x)), Math.round(Number(args.y)),
                                                    side(args.w), side(args.h), args.invert === true))
              })
          },
          { args: [ arg("id", "string", true, "The item's id: a box, a start, a gate as \"<start>/mode\" or \"<start>/claim\", a central box as \"central/<id>\" or a free control box."),
                    arg("x", "number", true, "Its left as drawn on the world plane after the resize."),
                    arg("y", "number", true, "Its top as drawn after the resize."),
                    arg("w", "number", false, "Its width; left out, the width stays as it was."),
                    arg("h", "number", false, "Its height; left out, the height stays as it was."),
                    arg("invert", "bool", false, "The opposite of Options › Auto-Adjust Items While Resizing for this resize (Alt held during a drag).") ] }),
        a("box.resetSize", "Reset Size",
          function(args) { return answer(w.editor.resetSizes(String(args.ids || ""))) },
          { args: [ arg("ids", "string", false, "Item ids joined by commas (\"b1,b2\"); left out, the selected boxes.") ],
            enabled: function(args) { return canResetSize(w, _idList(args ? args.ids : "")) }, reason: whyResetSize }),
        a("size.resetAll", "Reset All Sizes", function() { return answer(w.editor.resetAllSizes()) },
          { enabled: function() { return hasSizes(w) }, reason: whyResetAllSizes }),
        // The ruler guides (16 S339, D-16-NO-BANDS): each one Undo step, saved with the layout.
        a("guide.add", "Add a Guide",
          function(args) { return answer(w.editor.guideAdd(String(args.axis), Math.round(Number(args.at)))) },
          { args: [ axisArg, arg("at", "number", true, "Where: a world x for x, a world y for y (chart units).") ] }),
        a("guide.move", "Move a Guide",
          function(args) {
              return answer(w.editor.guideMove(String(args.axis), Math.round(Number(args.index)), Math.round(Number(args.at))))
          },
          { args: [ axisArg, guideArg, arg("at", "number", true, "Its new place (chart units).") ] }),
        a("guide.remove", "Delete a Guide",
          function(args) { return answer(w.editor.guideRemove(String(args.axis), Math.round(Number(args.index)))) },
          { args: [ axisArg, guideArg ] }),

        // ---- Connections (13 S172, S173) ---------------------------------------------------
        // Drawing, ending and deleting a leader are flow_leader_actions.js's (leader.draw, leader.delete).
        a("connection.moveEarlier", "Move Earlier", function(args) { return answer(w.editor.moveEarlier(String(args.connection))) },
          edit({ args: [ connectionArg ],
                 enabled: function(args) { return stopped() && !moveWhy(w, args, true).length },
                 reason: function(args) { return w.editor.running ? RUNNING : moveWhy(w, args, true) } })),
        a("connection.moveLater", "Move Later", function(args) { return answer(w.editor.moveLater(String(args.connection))) },
          edit({ args: [ connectionArg ],
                 enabled: function(args) { return stopped() && !moveWhy(w, args, false).length },
                 reason: function(args) { return w.editor.running ? RUNNING : moveWhy(w, args, false) } })),
        a("binding.add", "Add a Binding",
          function(args) {
              function add(to) {
                  return answer(w.editor.addBinding(String(args.device), String(args.control), String(args.mode), to,
                                                    args.kind === undefined ? "" : String(args.kind)))
              }
              return args.to === undefined ? add("") : _withBox(w, args.to, add)
          },
          edit({ args: [ arg("device", "string", true, "The device's GUID."),
                         arg("control", "string", true, "The control: \"<input type> <id>\"."),
                         arg("mode", "string", true, "The mode."),
                         arg("to", "string", false, "A box to connect the new binding to, in the same step."),
                         arg("kind", "string", false, "An action tag: a box of that kind is added after it, in the same step.") ] })),
        // A control dropped from the Setup tree on empty chart: its free control box goes there
        // (16 S63, D-16-FREE-CONTROL), in the mode the status bar shows (answer 13 a); with a
        // binding in that mode it is shown instead.
        a("control.place", "Place a Control",
          function(args) {
              return answer(w.editor.placeControl(String(args.device), String(args.control),
                                                  Math.round(Number(args.x)), Math.round(Number(args.y))))
          },
          edit({ args: [ arg("device", "string", true, "The device's GUID."),
                         arg("control", "string", true, "The control: \"<input type> <id>\"."),
                         arg("x", "number", true, "Left, a drawn place on the chart."),
                         arg("y", "number", true, "Top.") ] })),
        a("binding.moveEarlier", "Move Earlier", function(args) { return answer(w.editor.moveBinding(String(args.binding), true)) },
          edit({ args: [ bindingArg ],
                 enabled: function(args) { return stopped() && !bindingMoveWhy(w, args, true).length },
                 reason: function(args) { return w.editor.running ? RUNNING : bindingMoveWhy(w, args, true) } })),
        a("binding.moveLater", "Move Later", function(args) { return answer(w.editor.moveBinding(String(args.binding), false)) },
          edit({ args: [ bindingArg ],
                 enabled: function(args) { return stopped() && !bindingMoveWhy(w, args, false).length },
                 reason: function(args) { return w.editor.running ? RUNNING : bindingMoveWhy(w, args, false) } })),

        // ---- Boxes (13 S174) ---------------------------------------------------------------
        a("box.add", "Insert an Action",
          function(args) {
              function add(after) {
                  // With "after" the box is connected, so x and y are not used and not asked.
                  var at = after === "" ? _boxPoint(args) : null
                  return _pointAnswer(w.editor.addBox(String(args.kind), InsertActions.pointText(at), after))
              }
              if (args.after === undefined || args.after === null)
                  return add("")
              var point = args.after.point === undefined ? "" : String(args.after.point)
              return _withBox(w, args.after.box, function(id) { return add(JSON.stringify({ box: id, point: point })) })
          },
          edit({ args: [ arg("kind", "string", true, "An action tag from actions.types."),
                         arg("x", "number", false, "Its left (a drawn place); left out, it is laid out."),
                         arg("y", "number", false, "Its top."),
                         arg("after", "object", false, "{box, point}: the box or binding start to connect it from and its out point (left out only when it has one).") ] })),
        a("box.delete", "Delete Box",
          function(args) { return _withBox(w, args.box, function(id) { return answer(w.editor.deleteBox(id)) }) },
          edit({ args: [ boxArg ] })),
        a("box.duplicate", "Duplicate",
          function(args) {
              var box = args.box === undefined ? w.oneSelectedBox() : String(args.box)
              if (!box.length)
                  throw Menus.Commands.fail("bad_args", "Select one box to duplicate.")
              return _withBox(w, box, function(id) { return answer(w.editor.duplicateBox(id)) })
          },
          { shortcut: "Ctrl+D", args: [ arg("box", "string", false, "The box; left out, the one selected box.") ],
            enabled: function(args) { return canDuplicate(w, args.box) },
            reason: function() { return w.editor.running ? RUNNING : "Select one box to duplicate." } }),
        a("delete", "Delete", function() { return answer(w.editor.deleteSelection()) },
          { shortcut: "Delete", undoable: true, enabled: function() { return canDelete(w) },
            reason: function() { return whyDelete(w) } }),
        a("box.edit", "Edit Box Settings",
          function(args) { return _withBox(w, args.box, function(id) { return w.editBoxNow(id) }) },
          { args: [ arg("box", "string", true, "The box's id or label, or a binding's start id for the control's box.") ] }),

        // ---- The box's settings dialog (13 S174; 16 S83, S85) -------------------------------
        a("box.set.label", "Label",
          function(args) {
              return _withBox(w, args.box, function(id) { return w.boxDialog.setLabel(id, String(args.label)) })
          },
          { args: [ boxArg, arg("label", "string", true, "The box's label (\"\" for none).") ],
            enabled: function() { return dialogOpen() && stopped() }, reason: dialogWhy }),
        a("box.set.activateOnPress", "Activate on press",
          function(args) {
              return _withBox(w, args.box, function(id) { return w.boxDialog.setActivation(id, "press", !!args.on) })
          },
          { args: [ boxArg, arg("on", "bool", true, "On or off.") ],
            enabled: function() { return dialogOpen() && stopped() }, reason: dialogWhy }),
        a("box.set.activateOnRelease", "Activate on release",
          function(args) {
              return _withBox(w, args.box, function(id) { return w.boxDialog.setActivation(id, "release", !!args.on) })
          },
          { args: [ boxArg, arg("on", "bool", true, "On or off.") ],
            enabled: function() { return dialogOpen() && stopped() }, reason: dialogWhy }),
        a("box.ok", "OK", function() {
              if (boxesOpen())
                  return answer(w.boxesDialog.ok())
              var r = w.boxDialog.ok(); return r === "" ? undefined : r
          },
          { enabled: function() { return settingsOpen() && stopped() }, reason: dialogWhy }),
        a("box.cancel", "Cancel", function() { if (boxesOpen()) w.boxesDialog.cancel(); else w.boxDialog.cancel() },
          { enabled: settingsOpen, reason: function() { return "No box's settings are open." } }),

    ].concat(InsertActions.actions(w, arg, edit, answer, _withBox, _boxPoint))
        // FRAMES hook (pf9/frames, D-16-FRAMES): the labelled frames' actions (flow_frames.js).
        .concat(FlowFrames.actions(w, answer))
        // LEADERS (to-dos 272, 271): the leaders' actions (flow_leader_actions.js).
        .concat(LeaderActions.actions(w, arg, edit, answer, _withBox))
        // LAYOUT (62 a, 63 a, 65 a): Layout, Reset Layout and Default Layout (flow_layout_actions.js).
        .concat(LayoutActions.actions(w, arg, answer))
        // UNBOUND (64 a, 69 a, 70 a): Show Unbound Items and Show on Map (flow_unbound_actions.js).
        .concat(UnboundActions.actions(w, arg, answer))
        // LG17 (78 a, 79 a): the right-click rows' Cut, Copy, Paste Here, formats, settings, picks
        // (flow_clipboard_actions.js).
        .concat(ClipboardActions.actions(w, arg, edit, answer))
}
