# Next-cycle study: LG11, LG12, LG13 (2026-12-25)

STUDY-NEXT, read-only, 10:40-10:50. Code read at the installed build `pf9/gates2`
`2a7e2d8a5` (E:/RustBuild/wt/pf9-gates2). The installed program was read only through the
gremlin control tools, which change nothing: profile_state, undo_list, windows, window_read,
and the logs.

What the program showed at 10:44: the profile `flowtest.xml` (not saved, stopped, mode
Default), the editor at 56% zoom (chips), "Showing: everything (3 devices, 1 mode, 131
bindings)", and the status line "Undone: Add Response Curve". Of the chart's 135 boxes, none
was outside a binding, so the profile held no dropped flow at that moment. The Qt log has no
QML errors from drops, only the known `FlowCentralGate.qml:89` binding-loop warning. That fits
LG11's cause: the failure makes no message.

Words used here: "proven" means shown by the code with file:line evidence. "Not proven"
means not reproduced on the running program. All sizes are rough guesses quoted from
claude/timings.md where a matching kind exists.

---

## LG11: a dropped "Short / long press" (and any library row dropped on empty map) never appears

### Root cause (proven by the code; not reproduced live)

A drop on empty map never reaches Rust. The declared insert action takes the gesture's empty
`onto` to be a box name, and the answer "no such box" is thrown away without a word.

1. The canvas drop builds the call with `onto: ""` for an empty-map drop
   (`qml/flow_drag.js:409`): `{ id: "flow.insert", args: { item, x, y, onto: "" } }`. A
   drop on a box's way in (`hit.kind === "inpoint"`) also gets `onto ""`
   (`flow_drag.js:376-377`).
2. `FlowCanvas.dropAt` → `_runCall` → `run` → the window's `act` →
   `Commands.runOwn(_actions, "flowEditor.flow.insert", args)` (`qml/FlowCanvas.qml:730-738,
   808-811, 345-348`; `qml/WindowBindingFlowEditor.qml:139-143`;
   `theme/Gremlin/Menus/commands.js:776-800`, which passes the arguments on unchanged).
3. The declared action resolves `onto` whenever it is *defined*
   (`qml/flow_insert_actions.js:45`):
   `return args.onto === undefined ? put("") : _withBox(w, args.onto, put)`.
   `""` is defined, so it calls `_withBox(w, "", put)`.
4. `_withBox` asks `editor.boxNamed("")` (`qml/flow_actions.js:67-70`). Rust's `box_named("")`
   (`native/crates/ui/src/flow_editor_window.rs:969-1000`): `flow::item_of("")` is
   `Item::Box("")` (`core/src/flow/items.rs:174-201`). No start, no action and no label is
   `""` (`box_name` falls back to the kind's shown name, `core/src/profile_model/flow_edit.rs:1180-1188`),
   so the answer is `{"error":"No box is named .","code":"not_found"}`.
5. `_withBox` returns that object and `put` is never called, so neither `insertItem` nor Rust
   runs. `runOwn` returns the error object without logging it (only thrown refusals are
   logged, `commands.js:796-800`). The canvas ignores the answer (`_runCall`), and `dropAt`
   still answers `true`, so the drop is accepted (`FlowCanvas.qml:736-738, 1209-1211`).
   Nothing changes, nothing is written to the status bar or the logs.

The line came in on 2026-12-23 with `8296614b4` (APPLY-EDFRAME). Before it, the action passed
`args.onto === undefined ? "" : String(args.onto)` straight to `insertItem`. Every build since
then has it, and the installed build contains both `8296614b4` and the G1.3 fix `91e21dd75`.
This affects **every** Action Library row dropped on empty map or on a way in: Plain actions
and flows alike. A drop onto a control's box works, because `onto` is then the start's id.

Why the tests never caught it: the gesture and the action are tested on either side of the
break, but never joined.
- The QML canvas tests use a fake `act` and only check the call's arguments, `onto: ""`
  included (`test/qml/gremlin_style/tst_flow_canvas.qml:687, 694, 733`;
  `tst_flow_canvas_view.qml:580`; `tst_flow_grid.qml:195, 198`).
- The behaviour tests call `flowEditor.flow.insert` with `x, y` and **no** `onto`
  (`test/behaviour/test_trial9_editor_line.py:501`;
  `test_trial9_stage2_lines.py:401`, which inserts every built-in flow), so they take
  `put("")`.
- The G1.3 test calls Rust's `add_box` directly
  (`ui/src/flow_editor_window/tests_central_optin.rs:430-470`).

The record in `2026-12-25-leaders-gripes.md` LG11 says "drops were fixed for plain actions on
24 Dec". That holds for the Rust side (G1.3 draws a placed box in the one-control view), but
the real mouse drop never gets that far.

### Once the drop reaches Rust, does the flow show? (proven by the code, for the drop's own boxes)

- `insert_library_item` → `insert_at(Some(place), "")` → `target()` →
  `InsertAt::Chart { lane: { mode: status bar's mode, binding: None }, place }`
  (`ui/src/flow_editor_window/insert_flow.rs:104-147`; `edits.rs:486-535`).
- `insert_copied` gives **every** box of the flow that lane (`binding: None`), connects
  nothing (only `Control` connects), and anchors the saved shape's top left at the drop
  (`core/src/profile_model/flow_insert.rs:155-221, 257-320`). The built-in flow has places
  (b1 (0,0); b2 (260,0); b3 (260,120): `core/src/action_library/starter/02-short-long-press.gflow`).
- The view of everything walks every box (`core/src/flow_layout/order.rs:103-117`).
- The one-control view and the device view (both `Shown::Control`) walk each lane box with
  `binding: None` and **no incoming connection** into its mode's rest block, and the walk
  follows its connections (`order.rs:120-141`, `walk_from` 166-222). b1 has no incoming
  connection, so it is walked, and the walk reaches b2 and b3 (each has an incoming
  connection, so neither is a head on its own, but both are drawn). `keep_shown` keeps what
  that plan visits (`core/src/flow_layout.rs:460-470`), and `chart.rs` draws `laid.members`
  (`ui/src/flow_editor_window/chart.rs:817-844`). The QML culling has no binding filter
  (`qml/flow_cull.js:71-90, 380-428`). So after the fix, all three boxes should show in every
  view. The suspicion that "only the first box shows" is not borne out by the code.
- The spec's S63 wording is narrower than the code. It says "every box in no binding that no
  connection reaches", which read literally would hide b2 and b3. The code shows what a loose
  box leads to as well. LG13 changes S63 anyway, so its wording should say this.

### Fix at its single owner

- **The declared action, `qml/flow_insert_actions.js:45`**. Every path goes through it: the
  gesture, the control API, Enter on a panel row, and Use in Flow Editor. It should treat an
  empty `onto` as "no box":
  `var onto = args.onto === undefined || args.onto === null ? "" : String(args.onto)`
  `return onto === "" ? put("") : _withBox(w, onto, put)`.
  This changes no spec: S200 already says "on empty chart `onto` ''". The canvas tests that
  pin `onto: ""` stay as they are.
- **Status bar (needs a decision, question 5)**. A canvas gesture whose answer is
  `{error}` or `{refused}` should put the sentence in the status bar, as other refusals do
  (16 S80), and `dropAt` should not accept a drop that ran nothing. The owner is the canvas's
  `_runCall`: one place for every gesture's answer.
- Not needed: any change to Rust's insert, the layout or the culling.

### Tests that fail on today's code

1. QML, joining the two sides (new `test/qml/gremlin_style/tst_flow_insert_drop.qml`, or a
   case in `tst_flow_canvas.qml`): build the real `flow_insert_actions.js` actions over a fake
   editor. Its `boxNamed("")` answers `{"error":"No box is named .","code":"not_found"}`, as
   Rust does, and its `insertItem` records each call. Run the call
   `FlowDrag.finishDrop("Short / long press", {ok:true, onto:""}, 420, 272)` through it.
   Expect `insertItem("Short / long press", '{"x":420,"y":272}', "")`. Today it is never
   called, and the run answers not_found.
2. Behaviour, on the real program (`test/behaviour/test_trial9_editor_line.py`, beside B4):
   `ui.act(title, "flowEditor.flow.insert", item="Short / long press", x=1600, y=480, onto="")`.
   Today the answer is `{"error": "No box is named .", "code": "not_found"}`. After the fix,
   3 new boxes, and after `flowEditor.show.control` for another control, all 3 are in
   `chart["boxes"]` with b1 at (1600, 480).
3. A Rust guard, expected to pass today, so it is no proof of the bug: `insert_library_item`
   of a 3-box flow at a point in `View::Control`, then all 3 ids in `chart.drawn`
   (`ui/src/flow_editor_window/tests_library.rs` or `insert_flow/tests.rs`).

### Rough size

The action fix plus tests 1 and 2: 1-5 min (timings.md: agent fix, no cargo, Sonnet). Adding
the status-bar answer: about 3-8 min (timings.md: agent fix). Rough guess.

### Not proven

The live failure has not been reproduced. The quickest proof is test 2 on a test copy (a
temporary USERPROFILE). If the theory is right it changes nothing; it was not run here because
it is a write call on the user's open profile.

---

## LG12: zoomed out below 60% (chips), a selection of several items can't be moved reliably

The user wrote "I can". The code supports the reading "can't": see question 1.

### What works (proven by the code)

- **Box select (the band).** A press on empty map starts a band, and its corners are world
  points (`FlowCanvas.qml:671-677`; `flow_drag.js` `startBand`, `finishBand` 345-364).
  Rust's `select_area` picks every item whose **full-size** rectangle touches the band,
  together with the leaders whose both ends are in it (`ui/src/flow_editor_window.rs:892-937`;
  sizes from `chart.items`, `chart.rs:633-650`). The pan and zoom maths
  (`_toWorld`/`worldToView`, `FlowCanvas.qml:826-834`) is the same at every zoom, so band
  select works when zoomed out.
- **The move itself** has nothing that depends on scale (`flow_drag.js:309-343, 571-574`).
  Once a press lands on a selected box's **body**, the whole selection moves by one
  `box.move`.

### What fails (proven by the code; pixel figures are estimates)

At chip scale the item that is drawn and the item that takes presses no longer match:

1. **A chip is drawn wider or narrower than its hit box.** The chip body is
   `text width / zoom + 2 × pad` wide, growing right from the box's left edge
   (`qml/FlowBox.qml:157-160`, S102 "just wide enough for its text … keeps its box's left
   edge"). Hits, points and `select_area` still use the full box width, `Values.widthOf`
   (`qml/flow_hit.js:123-133`, `outPoints` 31-50). For an action chip of about 55 px of text,
   the chip is about 71/zoom world units against the box's 160. It is wider below about 44%,
   and a control chip (the full control name) is wider at every chip zoom. A press on the
   right-hand part of a chip is "empty chart", so it starts a **band**, and the band's release
   replaces the selection (or a click clears it, `finishBand`).
2. **Points take presses before the box does.** `_hitAt` tests the out points and the way in
   first, within 8 px on screen (`qml/flow_cull.js:393-403`). They sit at the full box's
   edges: the way in at the left middle, the out points at `x + 160` world. At 20% zoom the
   box is about 32 × 11 px on screen, so roughly 0-8 px of a chip is the way in (it draws a
   line backwards), 24-40 px is the out point (it draws a new line), only about 8-24 px is the
   body (the move), and from about 40 px to the chip's end (about 76 px) is empty chart (a
   band). At 10% the body strip is gone. The dots are still drawn at the full width
   (`FlowBox.qml:286-311`), but at a size of about 1-2 px.
3. **After a band, the selected leaders' end handles take presses before anything else.**
   `select_area` also selects the leaders between the selected boxes. `hitOver` answers an
   attached end handle (7 px reach) of a selected leader ahead of points and boxes, and a
   selected leader's bend points ahead of boxes (`qml/flow_leaders.js:259-282, 304-318`).
   Those ends sit on the selected chips' way in and out points. A press there drags the
   leader's end, and let go away from a box it runs `leader.moveEnd`
   (`flow_drag.js:237-249`), which can **detach a connection**. This is likely, not proven
   live. It would also explain a "box whose leader was detached" (LG13).
4. Resize handles are rightly off at chip scale (`FlowCanvas.qml:468-470`), and dim items
   take no hits (`flow_cull.js:385-391`). Neither is a cause.

Gate chips (`qml/FlowGate.qml:68`, text/zoom wide) and inherited chips
(`FlowInheritedChip.qml:27-33`) have the same mismatch against `Hit.gateAt` / `Hit.chipAt`.
Not traced in full.

### Fix at its single owner

There should be one owner of "the item's drawn rectangle at this zoom": a new
`Values.drawnRect(node, layout, zoom, chips, measure)` in `qml/flow_values.js`. `FlowBox`'s
`_body.width`, `Hit.nodeAt`, `outPoints`/`inPoint` and the cull's `_hitAt` would all read it,
so the chip that is drawn is the chip that is hit. At chip scale, a press anywhere on a chip
should be the chip (question 2 a): `_hitAt` skips the point tests and `hitOver` skips leader
end and bend handles over a chip, so the move always wins. Lines are drawn at 60% and above.
Band select: Rust's `select_area` cannot measure text. Either the canvas sends the chip widths
it measured (the `measuredRows` pattern, `ui/src/flow_editor_window/wraps.rs:1-25`), or the
touch rule stays on full rectangles. The full-rectangle rule only misses a band that touches
nothing but a chip's overflow on the right, so it can stay for now.

### Tests that fail on today's code (QML, `tst_flow_canvas_view.qml`, zoom 0.2)

1. Two boxes selected by a band. A press at 75% of the first chip's **drawn** width should
   start `drag.kind === "move"` with both ids. Today `hitAt` answers `chart` (a band).
2. The same selection, with the leader between the two boxes selected (as `select.area`
   leaves it). A press on the first chip's out point area should move the selection. Today it
   answers `leaderEnd` (or `point`).
3. A press on the chip's way-in area should move the selection. Today it answers `inpoint`
   (a backwards line).

### Rough size

About 10-16 min (timings.md: Opus new shared owner or feature), plus the QML tests. A
picture check at 20% and 50% is a separate step. Rough guess.

### Not proven

Not reproduced live; no input was sent to the user's window. The pixel bands above are worked
out from the code's constants (8 px points, 7 px handles, 10 px chip text) and are
estimates.

---

## LG13: unbound items need Show Everything; an Options toggle "Show Unbound Items"

### Why they are hidden today (proven by the code)

The usual view is the view of one control. The user gets it by picking in Setup, through
Show Only the Picked Control, or because "Switch the Map to the Control You Move" switches to
the moved control (16 S105-S106). The device view is the same kind of view (`Shown::Control`,
`ui/src/flow_editor_window/chart.rs:186-194`). In these views, the only boxes drawn outside
the shown control's paths are those from `order.rs:120-141`: **a lane box whose `<lane
binding>` is empty and that has no incoming connection**, and what it leads to. Every other
item that no binding reaches is drawn in the view of everything only (`order.rs:103-117`):

1. **A box detached from a control keeps that control's lane.** When a connection is taken
   away, `lane_unreached` gives the orphan `owner_lane`, which is "of the first start that
   reached it" (`core/src/profile_model/flow_edit.rs:755-806`, 787-793:
   `binding: Some(start.start)`). So it is drawn only in the old control's view (`kept_by`,
   `order.rs:79-95`) and in Everything. Switch to any other control and it is gone.
2. **A loose loop** (boxes that only feed each other, such as a parked Wait loop with no way
   in from outside): every box has an incoming connection, so none of them is a head. Hidden.
3. **Another control's free control box** (a control box with no binding yet, S63):
   `keep_shown` keeps only the shown control's (`flow_layout.rs:481-488`,
   `arrange::shows_free`). Hidden.
4. **Until LG11 is fixed**, nothing dropped on empty map exists at all. Show Everything shows
   nothing either, so the user cannot tell "hidden" from "never made". That is the reason
   the user gave for the toggle.

The rule sits in **one** place (core `flow_layout/order.rs` `plan`, used by `keep_shown`,
Tidy and the chart's drawn set), so the fix can be decided once. The QML culling does not
filter by binding. Show Only a Mode only dims, and a loose box dims by its own mode
(`ui/src/flow_editor_window/chart/dim.rs:13-24`).

### What the toggle would change

- **Views it acts on:** the view of one control and the device view. The view of everything
  already shows everything, so the toggle has no effect there (it could stay checked and
  live). Hover pictures (`Shown::Binding`) and How it flows (`Shown::Everything` of its own
  picture) are unaffected. Show Only a Mode works as now.
- **On:** the view also draws **every item no binding reaches**, each where the view of
  everything draws it (places come from that layout, `flow_layout.rs:413-421`). That covers
  loose boxes and flows, leftovers detached from any control (whatever lane they keep),
  loose loops, and other controls' free control boxes (question 3).
- **Off:** the view draws the shown control's own paths only (and its `kept_by` lane boxes,
  which are its own leftovers).

### Fix at its single owner

- **Core, one definition of "unbound"** (one owner for LG13 and for LG16's "Unbound" group in
  the Setup tree, 64 a, "every item no binding reaches"). For example
  `flow_layout::unbound(graph, doc) -> Vec<ItemId>`: the boxes no start reaches
  (`FlowGraph::starts_reaching(id)` empty) plus the free control boxes. `order::plan` replaces
  its 16 S63 block (`order.rs:120-141`) with: when `Shown::Control { …, unbound: true }`, walk
  every unbound box no drawn box reaches, heads first, then the rest, as the Everything branch
  does, into its mode's rest. `keep_shown` keeps the free boxes when `unbound` is true.
  Adding the flag to `Shown::Control` (rather than to `LayoutInput`) keeps the change to the
  one view kind it applies to. `Shown` is built in `ui/src/flow_editor_window/chart.rs:186-194`
  (`shown_of`) and in two read-only pictures that use other variants.
- **UI:** a program option `flow-editor-show-unbound`, kept like `flow-editor-follow-switch`
  (`ui/src/backends/flow_editor.rs:41-45`; `flow_editor_window.rs:648, 794`), a declared
  action `flowEditor.option.showUnbound` (beside `option.followSwitch`, `qml/flow_actions.js:377`),
  and a checkbox in `qml/FlowMenuBar.qml`'s Options menu beside "Switch the Map to the Control
  You Move" (line 450) and "Auto-Adjust Items While Resizing". `shown_of` passes the option.
  No QML culling change.
- **Spec (change control: the user approves first):** S63's sentence "every box in no binding
  that no connection reaches, where it was put …" becomes the toggle's rule. It also needs a
  new statement for the option (16 S106's neighbour), the Help page
  (`qml/help/binding_flow_editor.js:84, 94`), and a glossary row for the menu words.

### Tests that fail on today's code

1. Core (`core/src/flow_layout/tests.rs`, beside
   `the_view_of_one_control_shows_a_box_in_no_binding_nothing_reaches`, line 511): a box
   detached from control Y (lane `binding: Some(Y)`), with the view of control X and
   `unbound: true`. Expect it in `laid.places`; today it is left out. With `unbound: false` it
   is left out.
2. Core: a loose two-box loop (each feeds the other, lanes with no binding), view of one
   control, `unbound: true`. Expect both drawn; today neither is.
3. Core: another control's free control box with `unbound: true`. Expect it in `laid.free`;
   today it is filtered out.
4. UI (`ui/src/flow_editor_window/tests_items.rs`): `option.showUnbound` off → the chart of
   control X has no loose box; on → it has one. Today there is no such option (a compile
   failure, which counts as failing).

### Rough size

Core, UI option, menu and tests: about 20-30 min (timings.md, recheck 2026-12-24: new item
kind or design writer, Opus), plus spec, Help and glossary as their own agent at 1-4 min
(timings.md: Sonnet docs). Shared with LG16's owner function if both are built together.
Rough guess.

---

## Questions for the user (recommended answer is a)

1. **LG12: what was meant by "I can multi select items and move them" when zoomed out?**
   The code shows that band select works when zoomed out, but moving the selection is
   unreliable: most of a small chip starts a new band, draws a line or grabs a leader's end.
   - a) "I can't move several items when zoomed out" (recommended: it matches the code).
   - b) It works, but it shouldn't be possible when zoomed that far out.

2. **LG12: below 60%, what should a press on a chip do?**
   Today the chip's invisible connection points and the selected leaders' end handles take
   most presses on a small chip.
   - a) A press anywhere on a chip selects or moves it. Connections are drawn at 60% and
     above, where the points are visible (recommended).
   - b) Keep connection points on chips, moved to the chip's drawn edges.

3. **LG13: what does "Show Unbound Items" cover, and what is its default?**
   - a) On by default. When on, the view of one control and the device view also show every
     item no binding reaches: loose boxes and flows, boxes detached from any control, loose
     loops, and other controls' unconnected control boxes, each where Show Everything draws
     it. When off, only the shown control's paths. Show Everything is unaffected
     (recommended).
   - b) The same, but off by default.
   - c) Keep today's narrower rule (only loose boxes with nothing leading into them) and
     have the toggle add the rest.

4. **LG13: the menu wording.**
   The glossary lists "Unbound" among the words to avoid for some other concepts (a viewer
   row, a plugin's game command), but LG16 (64 a) has already named the Setup tree group
   "Unbound".
   - a) "Show Unbound Items", with a glossary row for the Binding Flow Editor (recommended:
     the user's own words, and it matches 64 a).
   - b) "Show Unconnected Items".

5. **LG11: when a drop can't be inserted, should it say why?**
   - a) Yes: the sentence goes in the status bar, as other refusals do, and the drop is not
     accepted (recommended).
   - b) No message (today).
