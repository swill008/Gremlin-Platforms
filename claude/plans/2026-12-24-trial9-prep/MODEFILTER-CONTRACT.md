# MODEFILTER contract: View > Show Only a Mode (MODEPLAN, 2026-12-24, shell clock 15:59-16:10, read only, no cargo)

Approval: the user ~16:01 "approved as recommended" (prep job 6 and question 24 a): the other modes' bindings stay visible but FAINT and cannot be
clicked, selected or dragged; frames always stay normal. Earlier: "lets add them all" (~15:55, extra 2 of 4). Record: `claude/plans/2026-12-24-questions-1525-world-core.md`
item 24 (mem/tools). Read for this plan: `NOBANDS-CONTRACT.md` (this folder), pf9/t9world `qml/flow_actions.js`, `FlowMenuBar.qml`, `WindowBindingFlowEditor.qml`
(keepView/_restoreView), `qml/flow_cull.js` (hitAt), `flow_editor_window.rs` (show_control, show_everything, follow, fade), `flow_editor_window/chart.rs`, `status.rs`,
spec 16 S59, S63, S66, S106, 13 S169.
BASE: starts only AFTER the no-bands change is merged (items carry `mode` and `tag`, `chart.modes`, one `FlowItems` layer, one `hitAt` over all items) and after the
frames branch (pf9/frames) is merged (frames are items with no mode). The writer is NOT the no-bands writer's parallel twin: it edits the same chart.rs, flow_cull.js and
flow_actions.js. Size rule: no file over 1,500 lines (test_file_sizes.py). Words: "mode" (glossary), "Show Only a Mode", "All Modes"; never "lane" or "band".

## 1. The rule (one owner: Rust decides, QML only draws)

`dim` is decided in ONE place, `chart::build_with` (ui crate), and written as `"dim": true` on every chart entry it belongs to. QML never computes who is dim.
- A mode is chosen: `Some(name)`; none chosen (the default) = "All Modes", nothing dim.
- Dim = the item belongs to no binding of the chosen mode:
  - a control box (start) and its gates (Mode gate, Claim gate, Pause gate) and its `gate_places`: by the start's `mode`.
  - a box: normal when a binding of the chosen mode reaches it, else dim. A SHARED box (reached by bindings of two modes, drawn once with the first, 16 S69) is NORMAL when the chosen mode is
    any of the modes that reach it (so one click on it edits the shared box, as always), dim otherwise. A loose box (`<lane mode>` with no binding): by its `<lane mode>`.
  - a free control box and a pending box: by its `mode` (the current mode when dropped, 13 a of the no-bands answers).
  - the inherited chip (`modes[i].inherited`): by the child mode it belongs to (the chip carries that mode's tag).
  - a central gate (trial 9's Mode gate / Claim gate drawn once per mode): by its mode.
  - a connection: normal when BOTH ends are normal, else dim (a line from a normal control to a shared box stays normal; a line into a dim box is faint).
  - a frame (pf9/frames): never dim, whatever it holds. Rulers, grid, guide lines, the view's zoom: unaffected.
- Dim is a VIEW state only: nothing is written to the profile, no Undo step, History skips it (like Follow Presses). Nothing is hidden: `View::Control` still hides what it filters out
  (`keep_shown`), dim only fades what remains. The layout (places, rows, `bounds`) is the same with or without dim.
- Faint = the item's whole draw at opacity 0.35 (`FlowItems` reads `entry.dim`; the control box, boxes, connections, chip, gates, tags and live lights all take the same factor; text stays readable).
  Name the number once as a constant in `qml/flow_world.js` (`DIM_OPACITY`).
- Not clickable, not selectable, not draggable, not a drop target: `flow_cull.js hitAt` (the ONE hit owner) skips every dim node, gate, chip, central gate, row piece and connection when it builds `L`, so a point over a dim
  item is an EMPTY chart hit (the chart menu, a Plain-action drop and a click-away on empty canvas then act as on blank canvas, 16 S337 as no-bands changed it). Area select (`flow_drag.js finishBand`) and Select All
  (`editor.selectAll`, Rust) take no dim item. Ctrl+click add-to-selection, connecting from a point and the keyboard walk skip dim items the same way. Whether the control API (`box.move`, `box.connect`, `box.delete`, `selectAll`) may still act on a dim box is question 2.
- A selection that holds an item that turns dim (choosing a mode, a mode renamed or removed) loses that item from the selection at once (Rust `Selection` pruned in `refresh()`), so nothing hidden-in-faint stays selected.
- Tidy Everything (16 S100) tidies every shown item including dim ones (a layout rule, not an edit by click), so the view of everything stays one tidy picture (recommended; question 3 b).
- Frames carry (pf9/frames 12 a: boxes fully inside at drag start move with it): only the NORMAL boxes inside are carried; a dim box inside stays where it was (question 4).
- Live lights, Follow Presses and press to find: unchanged. A press of a control with bindings only in dim modes shows them (dim, faint lights); it does not switch the chosen mode (nothing here follows the press).
- Status bar (16 S63 text, `status::shown_text`): after the shown text, " · mode Combat only" when a mode is chosen; "Mode Default" (16 S66, the current mode) is unchanged (a different thing).

## 2. How it combines with the other filters

| Filter | Owner / state | Effect | Combines |
|---|---|---|---|
| Show Everything | `View::Everything` | every control; ALSO leaves the chosen mode as it is (question 1: independent) | with the mode choice: dim stays |
| Show Only the Picked Control (16 S63), Setup picks, Follow Presses | `View::Control` (`keep_shown`) | HIDES other controls' bindings | then dim fades what remains of the shown control |
| Setup tree filter (All / bound / notBound) and Find | `setup.filter` | only the Setup tree rows | none |
| Show Only a Mode | `mode_focus: Option<String>` | DIMS other modes (nothing hidden) | works on whatever the control filter left |
| Hover pictures (a Device Bindings row's picture, 16 S121) | `PictureSource` | own picture | no dim (they show one binding) |

## 3. Where the choice lives (QUESTION 1: a behaviour choice; recommended a)

- Rust state `mode_focus: Option<String>` on `FlowEditorWindow` (beside `follow`, `fade`, `view`), qproperty `modeFocus` (String, "" = All Modes) on `FlowEditor` (`flow_editor_model.rs`), `NOTIFY = changed`.
  Setter `set_mode_focus(&mut self, mode: &str) -> String` (unknown mode: `{"error": "No mode <name>.", "code": "not_found"}`; "" or `all` clears), read by `chart::build_with`.
- Kept like Follow Presses and the shown control: `keepView()` adds `modeFocus: String` to the tool-row state `binding-flow-editor`; `_restoreView()` restores it with `_editor.setModeFocus` and a
  profile that no longer has that mode simply ends with All Modes (no error, `refresh()` clears a mode the profile lacks, also when Manage Modes renames or removes it).
- Questions for the user (each with a recommendation; the writer follows the answers):
  1. a) (recommended) kept for the program like Follow Presses (restored on reopen; a mode the profile lacks = All Modes), and Show Everything leaves it alone because "Show Everything" means every CONTROL and
     the menu has its own All Modes row; b) per window session, not kept; c) Show Everything also resets it to All Modes.
  2. The control API acting on a dim box (`box.move`, `box.connect`, `box.delete`): a) (recommended) it works (the API is not a click); only clicks, area select, Select All and Ctrl+click skip dim items; b) it refuses with "That box is in another mode, shown faint.".
  3. Tidy Everything with a mode chosen: a) (recommended) tidies all shown items, dim too (the picture stays one tidy picture); b) tidies only the chosen mode's items.
  4. A frame dragged: a) (recommended) carries only the normal boxes fully inside, dim ones stay; b) carries every box fully inside, dim too.

## 4. The View menu, the action and the keys

- `qml/FlowMenuBar.qml`, View menu, right after "Show Only the Picked Control": a submenu **Show Only a Mode** (a `ThemedMenu`, as the Grid submenu is) with ONE checkable row per mode (Manage Modes' order, the chosen one
  checked, built from `_win.chart.modes` with a Repeater; `actionId: "flowEditor.show.mode"`; a one-mode profile: the submenu is `enabled: false`, tip "The profile has one mode.") and, FIRST in the submenu, **All Modes**
  (`actionId: "flowEditor.show.allModes"`, checked when none is chosen). No key (16 S59 already says the two Show rows have none; picks and checkboxes have none as in 07 S133; the keys checked: none is added, Ctrl+M is not used
  by the editor but is left free on purpose).
- `qml/flow_actions.js` (the ONE declared-action owner; `a(...)` entries beside `show.control`, `show.everything`; allowed while running, 13 S169 "looking"):
  - `flowEditor.show.mode {mode}` (arg `mode`, string, required, "The mode's name, as in Manage Modes.") runs `w.editor.setModeFocus(mode)`, then `w.keepView()`; `checked: function() { return w.editor.modeFocus === ... }` is
    not per call (the arg is per row): the menu rows set their own `checked`.
  - `flowEditor.show.allModes {}` runs `setModeFocus("")` then `keepView()`; `checked` while none is chosen.
  - both `undoable: false`, `destructive: false`; `enabled: false` with the reason "The profile has one mode." when `model.mode_list().len() < 2`.
- Control API: no new command word. `action.run` / `action.list {window: "Binding Flow Editor"}` carry the two ids; `window.read` / the chart JSON (`flowEditor` read through `gremlin_window_read`) shows `modeFocus`
  and each entry's `dim`; `test/unit/test_flow_editor_ids.py` and `the_pinned_list_matches_the_declared_ids` get the two ids (the pinned count +2).
- Keyboard Shortcuts window (`FlowShortcuts.qml`): no row (no key).

## 5. Files by owner (after no-bands; one agent per owner, contract above)

| Owner | Files | Change |
|---|---|---|
| core (flow_layout) | none | dim is not layout; nothing here (keeps the one layout owner free of a view state) |
| ui chart | `flow_editor_window/chart.rs` (+ a new `chart/dim.rs` if chart.rs would pass 1,500 lines), `central_json.rs`, `status.rs` | `build_with(.., mode_focus)`; `dim` on bindings, boxes, central, chip, connections, gates; `modeFocus` in the chart JSON |
| ui model | `flow_editor_window.rs`, `flow_editor_model.rs`, `flow_editor_window/edits.rs` | `mode_focus`, `set_mode_focus`, `mode_focus()`, prune the selection in `refresh()`, qproperty + invokable, clear a lost mode |
| QML canvas | `qml/FlowItems.qml`, `FlowBox.qml`, `FlowConnection.qml`, `FlowGate.qml`, `FlowCentralGate.qml`, `FlowInheritedChip.qml`, `flow_world.js` (DIM_OPACITY), `flow_cull.js` (hitAt skips dim), `flow_drag.js` (area select), `flow_hit.js` | opacity from `entry.dim`; no hits; no drag; not a drop target |
| QML frame | `qml/flow_actions.js`, `FlowMenuBar.qml`, `WindowBindingFlowEditor.qml` (keepView/_restoreView), `FlowStatusBar.qml` | the two ids, the submenu, the kept `modeFocus` |
| tests, spec, map, Help | `flow_editor_window/tests*.rs`, `test/qml/gremlin_style/tst_flow_canvas*.qml`, `test/unit/test_flow_editor_ids.py`, `native/crates/app/tests/window_audit_flow.rs`, spec 16 + 13, `claude/program-map/fragments/<branch>.md`, `qml/help/binding_flow_editor.js` | section 7 and 8 |

Parallel: the ui-chart, ui-model and QML-canvas writers can start together at once from the `dim` / `modeFocus` / `set_mode_focus` names above (contract first); the QML-frame writer waits for the model's `setModeFocus` name only (it is
fixed here); the tests and the spec/Help agent run alongside. All start after no-bands (and frames) is merged, not before. ONE batch build after the merge (rust-builds-in-batches).

## 6. Spec (page 16; tag D-16-MODE-DIM; the record item 24)

- New **S-next** (16, after S107): "**View › Show Only a Mode** is a submenu with **All Modes** and one row per mode. Choosing a mode shows the other modes' items faint: they cannot be clicked, selected, dragged or dropped on,
  and a point over one is an empty point of the chart. Frames, the grid, the rulers and the guides always stay normal. A box reached from the chosen mode stays normal even when another mode also reaches it. The choice is kept
  with the other View settings, changes nothing in the profile, adds no Undo step and is not in History. [new 2026-12-24, user: "lets add them all" (extra 2 of 4), question 24 a "approved as recommended" (dims, does not hide), D-16-MODE-DIM]"
- **S59**: add "**Show Only a Mode** (a submenu: **All Modes** and one row per mode; no key)" after Show Only the Picked Control; **S63**: "(changed by D-16-MODE-DIM): Show Everything does not change the mode choice" if question 1 a.
- 16 S66 status bar gains the " · mode <name> only" clause; 13 S169 gains `flowEditor.show.mode {mode}` and `flowEditor.show.allModes`; 13 S174 refusal wording if question 2 b.
- Map fragment: sections 2 (files), 3, 4, 10 (closes nothing; adds DIM-ITEMS-IN-FRAME if question 4 stays open), 11 (the tests below). Help `qml/help/binding_flow_editor.js`: one paragraph under "View": "Show Only a Mode fades every
  mode but the one you pick. The faint items can't be clicked; the frames stay as they are. Show All Modes (the first row) undoes it." Check the Help id guard when adding the id `binding-flow-editor-show-mode` (and its `related` in the View entry).

## 7. Tests (each fails on the old code: the names, ids and fields do not exist)

1. ui `choosing_a_mode_dims_every_other_modes_items_and_nothing_else`: two modes, two bindings each, one shared box; `set_mode_focus("Combat")`: Combat's start, boxes, gates, central gate and connection are not `dim`; Default's are `dim`;
   the shared box is not `dim`; `modeFocus` is "Combat"; places and `bounds` equal the All Modes chart. Old: no `dim`, no `modeFocus`.
2. ui `a_mode_the_profile_lacks_is_all_modes_and_a_rename_clears_it`: `set_mode_focus("Nope")` is `not_found`; after Manage Modes removes the chosen mode `modeFocus` is "" and nothing is `dim`.
3. ui `a_selection_loses_the_items_that_turn_faint`: select a Default box, choose Combat, the selection is empty. Old: the selection stays.
4. ui `the_two_show_ids_are_declared_and_allowed_while_running` and `one_mode_greys_the_submenu_with_its_reason` (in `window_audit_flow.rs` / `test_flow_editor_ids.py`).
5. ui `the_mode_choice_is_kept_with_the_view_and_restored` (the `binding-flow-editor` row has `modeFocus`; reopen restores; a profile without it gives All Modes) and `show_everything_leaves_the_mode_choice` (question 1 a).
6. QML `tst_flow_canvas.qml`: `test_a_faint_box_cannot_be_clicked_selected_or_dragged` (press on a dim box selects nothing, shows the empty-chart menu; a band over it takes only the normal boxes), `test_a_frame_stays_normal_over_faint_boxes`,
   `test_a_connection_to_a_faint_box_is_faint`, `test_the_view_menu_has_show_only_a_mode_with_one_row_per_mode_and_all_modes` (rows, checked row, no hint key), `test_dim_opacity_is_the_one_constant`. Old: no such rows or field.
7. QML `tst_flow_frames.qml` (pf9/frames' file): `test_dragging_a_frame_carries_only_the_normal_boxes_inside` (question 4 a).
8. Guard: `the_dim_rule_has_one_owner` (a source scan: no QML file reads `.dim` except to draw opacity or skip in `hitAt`; `chart/dim.rs` is the only Rust writer of `"dim"`), and the sharp-text counts in `test_sharp_text.py`
   follow the new QML lines. Not a proof test (a guard): say so in the report. `test_program_map_covers_files.py`: any new file (`chart/dim.rs`) on page 16 section 2.

## 8. Effort (no timing data for this kind of build; rough guess)

Writers (3 parallel Sonnet/Opus agents + tests + docs): about 20-35 min each, wall about 40 min after no-bands and frames are merged; one batch build after the merge; checks as the other trial 9 pieces. Nothing here is built.

## 9. Left out / not decided

- A Setup tree mode-row action (double-click a mode row = Show Only that mode): not asked, not planned (it would be a second route to the same action id; offer later).
- Following the status bar's current mode (a mode that tracks the switch): not asked.
- Dimming by anything else (a device, a binding type): not asked.
