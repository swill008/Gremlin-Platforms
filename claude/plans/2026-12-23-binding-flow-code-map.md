# binding-flow-map (job 24): the code the BINDING-FLOW redesign touches

- Job: 24, binding-flow-map (owner approved, read only). To-do 249, tour list T30.
- Source: the 4bc44282c tree at `/var/tmp/aibox-scratch/master/native-check/trees/4bc44282c/` (not a git
  checkout, so the file-size guard's `git ls-files` list was not run; line counts are `wc -l` of every file).
  The tour diff b812b2115 was not needed for this map.
- Read-only review on the box, not built or run. Scratch: `/var/tmp/aibox-scratch/master/binding-flow-map-work/`
  (line counts, reader lists).
- Design read in full: `claude/plans/2026-12-23-binding-flow.md` (476 lines) and `.notes.md` (285 lines).
- Paths below are relative to the tree. `core/`, `actions/`, `app/`, `ui/` mean `native/crates/<crate>/src/`.
  "map 05:161" means `claude/program-map/05-actions-editors.md` line 161.
- No design opinions. Where the code disagrees with the design, the line starts with **conflict:**.

## BLOCKERS

None. This is a map of code that has not been built yet. Nothing found here breaks the checkpoint build or
loses data.

## Findings

### Should-fix (the design or its size estimate disagrees with the code)

1. **conflict: removing the tree editor breaks 10 of the 31 settings forms.** R15 and C10 say "the tree editor is
   removed; the 31 per-action settings forms stay". The container forms place the tree's own components inside
   themselves for their child lists: `ActionNode` delegates and `ActionDragDropArea` in
   `action_plugins/condition/ConditionAction.qml:161,199,385,393`, `tempo/TempoAction.qml:109,139,150,158`,
   `double_tap/DoubleTapAction.qml:116,146,157,165`, `split_axis/SplitAxisAction.qml:78,116,127,135`,
   `axis_delta/AxisDeltaAction.qml:77,110,120,127`, `dual_axis_deadzone/DualAxisDeadzoneAction.qml:304,334,345,353`,
   `merge_axis/MergeAxisAction.qml:295,306`, `chain/ChainAction.qml:118`, `smart_toggle/SmartToggleAction.qml:64`,
   `hat_buttons/HatButtonsAction.qml:115`. These forms lose their child-list sections, and the child-list calls
   behind them go too (`remove_action` in `ui/action_editor_group_b_bridge.rs:114,220,375,506`). Fix: add to C10
   that the 10 container forms lose their child lists, and count them in Stage 1.
2. **conflict: the old lists have about 90 program readers, not 54.** Section 6 counts 54 program files (27 actions,
   20 core, 3 app, 4 ui), 49 test files and 97 test data files. That count only searched the list tags. Searching
   for the list calls as well (`insert_action(`, `remove_action(`, `move_action(`, `container_ids(`,
   `child_ids(`, `clear_containers(`, `container_mut(`, `.container(`, `reachable(`) finds **90 program files: 29
   actions, 30 core, 8 app, 23 ui** (list in the scratch folder, `union.txt`). The ui crate's action-editor
   bridges (`ui/action_editor_*_bridge.rs`, `ui/action_editor_backend/*.rs`, `ui/profile_qml/action_tree.rs`) and
   `app/binding_builder.rs:107`, `app/editor_world.rs:572,590`, `app/plugin_host/apply.rs` are the files missed.
   Test data: **150 text files** (97 under native/crates, 36 in `test/behaviour/profiles`, 12 in `test/unit`, 5
   in `test/golden_files`) plus **29 binary `.gmap`/`.zip` packs** that a text search can't see (for example
   `core/device_pack/testdata/imp1_pack.gmap`, `test/golden_files/stores/samples/library/setup1.gmap`). This changes
   the Stage 1 estimate (section 10: about 33 agents).
3. **conflict: there are more binding Undo lists than C4 replaces.** C4 replaces only the pages' lists
   (`ui/binding_pages/control_layout/state.rs:46,97`). The control API keeps its own Undo of binding changes:
   `app/api_journal.rs:1-19` says "The journal never reaches a window's own Undo (the pages', Search's, Manage
   Modes')". Spec 13 S70 (map 13:272) says "There is no program-wide Undo stack, so the Undo calls name a scope".
   The plugin Applier's Undo is built the same way (`api_journal.rs:5`). R10 ("one Undo list for bindings") must
   say what happens to `undo {scope: api}`, S70 and the plugin Applier's Undo. Changes behavior: the user decides.
4. **conflict: the converter must also read versions 14 and 15.** C11 says "move version-16 files to version 17".
   The reader accepts `READABLE_VERSIONS: [u32; 3] = [14, 15, 16]` (`core/profile_xml.rs:22`, refused at
   `:321-327`; test `versions_outside_the_readable_ones_are_refused` `:1192`). Also, map 04:71 still says
   "version 15 ... reads 14 and 15", which no longer matches the code (`CURRENT_VERSION = 16`, `profile_xml.rs:20`).
5. **conflict: Device Packs carry no profile version, so the converter can't use the version to find them.** A
   pack's actions are XML blocks read with `parse_element` (`core/device_zip/wires.rs:271-277`). The pack label's
   "format" is the program's version (`core/device_pack/read.rs:290-295`), not the profile format. The converter
   has to recognise the old layout by its shape (list tags) in packs and Library configurations.
6. **conflict: Preview would report to the live Run's observers.** C7 and H say Preview uses "the same observer
   and record as the live layer". There is one program-wide observer registry: `static OBSERVERS`
   (`core/wiring/observe.rs:53-58`). Every `Wiring` reports to it (`core/wiring/runtime.rs:371,557-559`,
   `core/wiring/dispatch.rs:80,354,388,582`), and only the wiring module can make another
   (`Observers::new` is `pub(super)`, `observe.rs:61`). So while Preview runs, the binding counters
   (`core/wiring/binding_stats.rs:152`, 06 S197) and Session Record's input tap (`app/session_record.rs:153,278`)
   would hear Preview presses. Fix: give each wiring its own observer registry, or mark Preview's events.
7. **conflict: an observer that asks for paths gets every axis event, not Trace's axis rate.** R14 wants axis
   values "at Trace's axis rate". `path_begin` builds a record for every event once any observer wants one:
   `if !line && !observers().wants_path() { return None; }` (`dispatch.rs:354`). The rate check exists only for
   the Path row's line (`path_row_due`, `dispatch.rs:361-382`). The live layer has to add its own rate limit
   (in the observer or in dispatch), and it needs a test for it.
8. **conflict: moving a box would make an open settings editor's OK fail.** R12 saves a box's place on the box;
   F.1 says a box's settings open in its own editor with OK / Cancel; F.3 lets you move boxes while that editor
   is open. When OK is pressed, `commit` compares the input's fingerprint with the draft's (`core/profile_model/
   library_ops.rs:713-716`, `DRAFT_OUTDATED` at `:17`). The fingerprint is the full text of every action it
   reaches (`binding_fingerprint`, `library_ops.rs:444-455`, `et_tostring`). If the place is an attribute of
   the action element, moving the box changes the fingerprint and OK is refused with "This input was changed
   while its action editor was open." The fingerprint has to skip places, or places have to live outside the
   action element.
9. **conflict: `qml/action_kinds.js` is more than the list of kinds.** C2 says action_kinds.js is "replaced by the
   registry". Only lines 12-31 are the kinds and headings. Lines 33-255 hold the action editors' declared control-API
   actions (`attach`, `detach`, `run`, `choice`, `toggle`, `press`), which 28 QML files import. `attach(item,
   type, specs, key)` names the window, and "`main` for the binding pages' editors" (`action_kinds.js:158-161`).
   A form opened in the Binding Flow Editor needs that window's key, or the control API looks for it in the main
   window.
10. **conflict: C2 replaces three partial lists of action kinds, but the code has at least seven.** Besides
    `core/wiring/factory.rs:135`, `core/profile_model/validity.rs:224-231` and `qml/action_kinds.js:12-21`:
    `core/usages.rs:162-200` `children_of` (the list names for each kind, the future connection points),
    `core/usages.rs:279-290` (the container kinds `leaf_actions` walks through), `core/profile_model/actions.rs:107`
    `child_behavior` (Axis Delta and Hat Buttons hold button actions), and the shown names in
    `actions/validity.rs:602-617` and `core/binding_summary.rs:48` `action_name`. The guard test in R6 should
    cover all of them.
11. **conflict: the converter's "one box per place" changes OSC Feedback.** 09 S157 and S158 (map 09:529-530) say
    "When an action is used in several places, the state is on if any of them is on". `action_state::read` does
    this across every instance registered under one id (`actions/action_state.rs` `register`, `read`; registered
    at `actions/tempo.rs:420`, `actions/smart_toggle.rs:203`). OSC Feedback rows name an action id
    (`app/osc_feedback.rs:149,370-372`). The rows are kept in OSC's own module file, outside the profile
    (`osc_feedback.rs:12`, `osc_device_file.clean_feedback`). When a shared Tempo or Smart Toggle becomes one box
    per place, the copies get new ids, so a Feedback row follows only the copy that kept the old id. Changes
    behavior: the user decides (rewrite the rows, or a row that covers several boxes).

### Nits

12. Section 3 says "No loop guard". That is true of the profile model (`core/profile_model/library.rs:129-158`
    `insert_action` checks nothing), but the tree editor's move has one: `reaches` refuses with "Moving action
    {moved} there would put it inside itself" (`core/action_tree.rs:717-739,761`; test
    `a_move_that_would_put_an_action_inside_itself_is_refused`, `core/action_tree/tests.rs:237`). The tree's
    rebuild also lists a looped action only once (`action_tree.rs:510-512`). Both go when the tree is removed.
13. The comment at `core/action_analysis.rs:143-145` says "the loader leaves such actions out and the editors refuse
    the move". I found no code in the loader that removes a looped action (`core/profile_model/load.rs:59-168`,
    `drop_invalid` `library_ops.rs:1119-1156` and `profile_xml.rs` `read_root` were read). `extract_sequences`
    (`action_analysis.rs:146-200`) keeps no seen-set and no depth, and `usages::leaf_actions`
    (`core/usages.rs:276-298`) recurses with neither. UNPROVEN (read, not run): a damaged file with a loop could hang
    the axis row's warnings (`ui/profile_qml/bindings.rs:18`, the GUI thread) or overflow the stack in Search's
    binding text.
14. The word "connection" is already used by types: `os_win/src/pipe.rs:486` `struct Connection`,
    `app/src/program_bus.rs:61`, `core/screen_saver/disabler.rs:90` `HelperConnection`. New types should carry a
    qualifier (`BoxConnection`, `FlowConnection`) so search results stay clear.
15. Section 3's references check out within a line or two: `library.rs:141`, `actions.rs:182-199`,
    `inputs.rs:235-241`, `library_ops.rs:282-310`, `factory.rs:302-329,353-385`, `wiring.rs:16-20`,
    `runtime.rs:110-114,212-214`, `wiring/actions.rs:103-112`, `pane.rs:25-29,93-100`, `state.rs:40,97`,
    `load.rs:184-191`, `traits.rs:215-217`, `trace.rs:86-88`, `output.rs:600,1011,1045`, `state.rs:82,290`,
    `wiring/tests/context.rs:151-157`, `device_pack/plan.rs:32`, `profile_xml.rs:20,321`.

## Tables per design part

Each table lists owners (file:line, line count), program-map owners, spec statements, binding carriers, pinning
tests, guards and risks. Line counts come from `wc -l`.

### A. What a drawn line means (A.1-A.6: connections replace lists; one memory per box; out points; Wait loops)

| Item | Where (verified) |
|---|---|
| Owner: profile model, lists | `core/profile_model/library.rs` (268): `insert_action` 129, `remove_action` 162, `move_action` 179, `container` 191, `with_container` ~196, `bind_behavior` 221; `actions.rs` (262): `child_ids` 13, `is_container` 33, `container_ids` 51, `clear_containers` 64, `child_behavior` 107, `reachable` 182; `inputs.rs` (317): `in_use` 226, `users_of` 235, `release` 244; `library_ops.rs` (1206): `shared_with` 282, `used_elsewhere` 307, `duplicate` 315, `clone_action` 327, `commit` 694, `change` 1022; `profile_model/mod.rs` (865) |
| Owner: file format | `core/profile_xml.rs` (1352, tests inline): `CURRENT_VERSION` 20, `READABLE_VERSIONS` 22, `read` 266, `read_root` 314, write of the version 572 |
| Owner: engine | `core/wiring/factory.rs` (479): `register` 135, `tags` 145, `build` 302 (depth limit 310-315), `build_id` 353 (`bound` per id 219, 364-371), `build_binding_root` 389, `slot<T>` 260-271 (the one per-wiring shared object, e.g. MacroManager); `wiring/actions.rs` (347): trait `Action` 20-70 (`process` 25, `waits_for_end` 29, `reset` 34, `work_out_centred` 52, `explain` 65), `ActionSequence::process` 103-112; `wiring/runtime.rs` (593); `wiring.rs` 16-20 (`BUILD_DEPTH_LIMIT`, `MAX_HOPS`); `wiring/dispatch.rs` (652) 56-70 (Logical Device hop limit) |
| Owner: actions with lists | `actions/condition.rs` (886) 882, `tempo.rs` (1092) 439, `chain.rs` 149, `double_tap.rs` 304, `split_axis.rs` 115, `merge_axis.rs` 103, `axis_delta.rs` 116, `hat_buttons.rs` 170, `smart_toggle.rs` 218, `dual_axis_deadzone.rs` 126; value changers `response_curve.rs` 167, `axis_sensitivity.rs` 63; Macro's repeat rules (the Wait box's model) `macro_action.rs` (1156) 1152, `PLAYING` 622; gmap write hooks for each container `actions/gmap_write/{condition,tempo,chain,double_tap,split_axis,merge_axis,axis_delta,hat_buttons,dual_axis_deadzone,root}.rs` |
| Map owners | 04:71 (profile XML; out of date, finding 4); 05:157 (action objects in the library); 06:84 (pending bindings after a mode change, S38); 06:90 (Macro waiting list); 06:117 (run observers) |
| Spec changed | 04 S71 (map 04:309, "a shared action stays"); 05 S60 (05:519, Reference shares an action); 05 S67 (05:530, a missing child); 05 S99 (05:569, unfinished actions); 05 S164 (05:487, an action works as its binding's input type); 06 S38 (06:335, a release after a mode change); 06 S94 (06:406, the 8-hop Logical Device loop); 05 S92 (05:562, Stop ends a macro); 09 S157-S158 (09:529-530, finding 11) |
| Carriers | every reader in finding 2. `bindings.move {parent, selector}` (`app/shell/data_calls.rs:596-605`, `bindings_write.rs:475`, `model.move_action` at about 535); MCP `gremlin_bindings_move(parent, selector)` `tools/gremlin_mcp/server.py:1232-1247`; Sensitivity window writes Condition's lists directly (`ui/backends/sensitivity/write.rs:527-530`); Logical Device links (`ui/backends/logical_layout/links.rs:249,378,565,583`); Auto Mapping (`core/auto_mapping.rs:316`); Search's fix (`core/binding_edit.rs:923`); plugin Applier (`app/plugin_host/apply.rs`, 1008) |
| Tests that pin today | `core/profile_model/tests.rs:826` `a_shared_action_stays_while_an_input_uses_it`; `tests_ops.rs:415` `shared_actions_are_seen_from_the_pane`, `:548` `copies_of_a_shared_child_are_one_copy`; `core/wiring/tests/build.rs:59` `a_library_loop_fails_the_build`, `:224` `a_shared_action_keeps_the_first_bindings_type`; `wiring/tests/context.rs:275` `a_logical_device_loop_stops_after_max_hops`, `:294` `a_loop_between_two_controls_counts_every_hop`, `:385` `a_loop_through_a_run_timer_keeps_its_chain`; `core/action_tree/tests.rs:237`; `profile_xml.rs:1192,1279` (`write_prunes_unused_actions_and_writes_version_16`); `wiring/tests/modes.rs:167` `a_release_after_a_mode_change_reaches_the_press_mode`; `actions/tempo.rs:813` `it_reports_its_last_press`, `smart_toggle.rs:254` (09 S157) |
| No test found | A test that a shared Tempo or Smart Toggle keeps a separate memory in each place, and a test of 09 S158's "on if any of them is on" (searched by name only) |
| Risks | **No loop guard in the model:** `insert_action` (`library.rs:129-158`) adds any id; only the tree's move checks (nit 12). Walkers with no guard: `action_analysis.rs:146` and `usages.rs:276` (nit 13). Walkers that stop at a depth: factory 64 (`factory.rs:310`), History 50 (`history_profile.rs:46,282`), `path_actions` 64 (`callbacks.rs:151-175`). **Memory of shared Tempo / Smart Toggle:** a new run object is built for every reference (`factory.rs:353-385`). Children are owned as `Box<dyn Action>` and every trait method recurses through them (`wiring/actions.rs:114-140`), so one box with several connections in (A.2) needs shared ownership, and a Wait loop would recurse forever through `waits_for_end`, `reset` and `work_out_centred` unless they visit a graph. **Tree-shaped path data:** `path_actions` copies a shared child once for every path, so a graph with many joins grows quickly |

### B. Mode, Claim and Pause gates; the Condition's mode test

| Item | Where |
|---|---|
| Owners | Bindings live in a mode: `BindingId {device, control, mode, n}` (`core/wiring/observe.rs:146-152`), built in `runtime.rs` 189-214; inheritance as an override `or_insert` (`runtime.rs:278`); "not run: another mode / paused" (`path_record.rs:80-110`); Condition's test kinds (`ConditionType`, `actions/condition.rs:144-166`; All / Any `Operator` 484-487); Pause keeps running only for actions that always run (`always_execute`, `wiring/actions.rs:37`; `pause_resume.rs:64-67`, `load_profile.rs:43`); the mode tree in packs (`core/device_zip/collect.rs:96-100`); the page follows the current mode (`qml/DeviceBindingsPage.qml:342,352`) |
| Map owners | 06:80 (paused flag), 06:82 (callback table per mode), 04:56-93 (modes) |
| Spec changed | Condition's kinds (05, Condition rows); 06 S38; 04 Manage Modes; 13 `bindings.add {mode?}` S72 (13:274) |
| Carriers | Mode test values (mode names) must follow a mode rename and delete: `core/profile_model/actions.rs:143` `rename_target_modes`, `:161` `rename_named_value`; `app/api_journal.rs` `follow_mode` / `forget_mode` |
| Tests | `wiring/tests/modes.rs:167,188`, `wiring/tests/dispatch.rs:20`; `actions/smart_toggle.rs:324` `a_latched_toggle_ignores_other_modes`, `:352` `a_held_toggle_gets_its_release_after_a_mode_change`; `core/profile_model/tests.rs:726` `rename_reaches_change_mode_and_script_settings` |
| Risks | A mode rename has to reach the new mode test the way it reaches Change Mode; `condition.rs` is 886 lines |

### C. Action declarations, one registry (R6)

| Item | Where |
|---|---|
| Owners today | `ActionFactory::register` (`core/wiring/factory.rs:135`, `tags` 145, `is_registered` 151), one call in each `actions/<kind>.rs` (27 kinds plus `root` at `factory.rs:124`); rules `register` / `register_template` / `register_reuse_by_default` (`core/profile_model/validity.rs:224-241`, file 291) with the names in `actions/validity.rs:602-617` (file **1399**); `qml/action_kinds.js:12-31` (file 255); the other partial lists in finding 10; Help lists `qml/help/device_bindings_actions.js` (1135), `logical_device.js`, `osc.js` |
| Map owners | 05:407 (RB17 "kinds per action name kept in JS, apart from the plugins", CONFIRMED); 05:214-215 (Merge Axis "Reuse by default", Dual Axis Deadzone) |
| Spec changed | 05 S4, S6 (05:420-422, the Add Action menu and its order), 13 `actions.types` (`app/shell/data_calls.rs:606-616`, `bindings_read.rs:80`; MCP `server.py:1252-1263`) |
| Tests | `actions/validity.rs` tests (931-967); Options › Add Action Menu tests (05 S6 names `rs:ui::backends::options_window::tests`); `actions.types` in `app/shell/data_calls/tests.rs` |
| Guards | `test/unit/test_file_sizes.py` (1,500 / 2,000 lines): `actions/validity.rs` is 1399, so the Wait box's and the mode test's rules can't be appended there |
| Risks | Finding 9: action_kinds.js also holds the editors' declared actions. Merge Axis is shared by default when added (`core/profile_model/validity.rs:235-241`, map 05:263): under A.2 that becomes one box with several connections in |

### D. Its own window (the Binding Flow Editor) and the approved look

| Item | Where |
|---|---|
| Owners | `qml/ToolWindowMemory.qml` (50; 25 other QML files use it); the pattern window `qml/DialogDeviceMappingEditor.qml` (1052) with `qml/VkbRigEditor.qml` (**1272**) and 30 `qml/rig_*.js` (largest `rig_commands.js` 1037, `rig_menu.js` 1055); undo per gesture `qml/rig_history.js` (250); open windows `window_registry.openWindows` (map 01:219) |
| Map owners | 07:91 (Device Mapping Editor window places through ToolWindowMemory); 01:219 |
| Spec | New page 16; 01 (toolbar, Tools › Mapping); 07 is the look's reference only |
| Guards | `native/crates/app/tests/window_audit.rs` (1398): opens every window the menu commands reach and fails on QML warnings, NaN or zero sizes; `test/unit/test_program_map_covers_files.py` (each new file needs a map row); `test_scroll_bars_and_growing_text_qml.py` (growth); file sizes |
| Risks | The editor will be a new large QML owner: copy the patterns, not `VkbRigEditor.qml` itself (1272, close to the limit). The grounding found no node-editor parts: no automatic layout, no hit testing on curves, no culling (notes, Phase 0.5) |

### E. Box places saved on the box; History skips them

| Item | Where |
|---|---|
| Owners | A place becomes part of the action element in the profile (`profile_xml.rs`) |
| Things that must skip places | History's compare keeps every attribute except `id` (`core/history_profile.rs:267-298`, the filter at 268-274; `changes` 372); `profile.diff` / `history.diff` skip only an action's `id` (`core/profile_diff.rs:333`); the stale-draft fingerprint (`library_ops.rs:444-455`, finding 8); the Library's "same configuration" text includes attributes (`core/library_contents/canon.rs:269-272`) |
| Things that carry places | Profile save and recovery copies (`core/recovery.rs`, 859), Device Pack export (the `actions/gmap_write/*` hooks) and import (`core/device_pack/files.rs:176-183`, a new id when one is taken), Library Copy and Restore (`core/library_copy/*`) |
| Map owners | 08:81 (History entries), 08:94 (History queue), 08:143 (Save → `record_save`); 10:93 (Library setups as .gmap) |
| Spec changed | 08 S15 (map 08:259, "window sizes and places ... should not" be recorded): places join that list; 13 S150 (`profile.diff`) |
| Tests | `core/history_profile/tests.rs:273` `changes_and_entries_match_python`; `core/profile_diff` tests; `core/library_contents` canon tests; `library_ops` draft-outdated tests (05 Q8) |
| Risks | **Two layout stores:** Device Bindings' row layout (groups, order, names) is kept in the module files and written by File › Save Profile (`core/held_layouts.rs:1-12`, 643; `load.rs:173` "Files the profile's Save also writes"), while box places go in the profile (decision E). Each box move calls `note_edit`, so the profile shows unsaved changes and recovery copies are written |

### E.2. Flows (save, insert, import, export) and the Action Library

| Item | Where |
|---|---|
| Owners to reuse | Plan: `core/device_pack/plan.rs:32` `Plan` (449); Library copy plan `core/library_copy/plan.rs:352` `plan_copy`, `:571` `copy` (788); the box `qml/LibraryBefore.qml` (215; Send them to 129-151, warning border 110, Create 194-197); new ids on import `core/device_pack/files.rs:176-183`; copy with new ids `library_ops.rs:315-376` (`duplicate`, `clone_action`); Undo of an import `core/device_pack/undo.rs:78` `undo_import`, `core/import_undo.rs` (593); Device Library folder setting `app/library_wiring.rs:718`; drop a file on a window `qml/WindowDeviceLibrary.qml:1173` (1269) |
| Map owners | 10:109 (the plan the question shows is made by `library_copy.rs`), 10:134 ("Before you copy", `LibraryBefore.qml`), 08:101 (last import), 08:181 (what Device Pack import calls in the profile model) |
| Spec changed | 10 S69 (map 10:244, "from the same plan"); 08 S64, S137, S139; 13 S125 (drags as actions) |
| Carriers | `.gflow` is new; `library.*` calls (`app/shell/info_calls.rs:309-335`, `info_calls/library.rs:138-173`); MCP `gremlin_library_*` (`server.py:1364-1388, 2303-2367`) |
| Tests | `core/library_copy/tests/*` (copy 355, outputs 526, undo 604); `core/device_pack/tests/*` (share_in 688, imported_action_refs 667, undo 655) |
| Risks | `WindowDeviceLibrary.qml` is 1269 lines: the Action Library window must be its own file |

### F. Editing at once, one Undo list, the edit lock (with moving boxes allowed)

| Item | Where |
|---|---|
| Owners: draft and commit | `ui/binding_pages/control_layout/pane.rs` (323): `begin_pane` 25, `begin_new_action` 29, `commit_pane` 93, `discard_pane` 206, `last_change` 243, `undo_tip` 259; core draft `library_ops.rs` `open_draft` 474, `commit` 694, `discard` 827, `DRAFT_OUTDATED` 17 |
| Owners: Undo lists | pages: `control_layout/state.rs` (311) `undo` 46/97, `push_external_step` 186, `on_mode_deleted` 254, `on_profile` 271, `on_external` 293; `control_layout/undo.rs` (191) `refused` 19, `apply` 31, `undo` 143, `redo` 165; a step `control_layout/events.rs:39-47`; API journal `app/api_journal.rs` (450); Manage Modes' Undo (`core/profile_model/modes.rs`); shared bar `qml/UndoBar.qml` (115) |
| Owners: edit lock | `core/profile_model/load.rs:184` `set_edit_lock`, `:189` `edits_locked`, `:196` `refuse_edit`; `app/profile_host.rs:259` `editing_locked`, `:517-520` (handed to the model; file **1356**); QML `EditLock` `ui/binding_catalog.rs` (74), used by 6 QML files; the one pass `control_layout/traits.rs:215-217` `edit_lock_bypassed`, OSC `feedback_only` (`events.rs:44-46`); `core/store_host.rs:169` (another `EditLock`, the stores') |
| Map owners | 05:161 (Device Bindings and Keyboard Undo/Redo steps in `ControlLayoutModel`), 05:274 (OK = one Undo step), 05:280 (UndoBar), 04:87-88 (ProfileHost; Manage Modes' Undo), 13:90 (API journal), 13:93 (the shared binding builder, `app/binding_builder.rs`) |
| Spec changed | 04 S49 (map 04:276; the approved line for moving boxes); 05 S20, S26 (05:449, 05:455, the pane); 13 S70, S72 (13:272-274); 05 Q8 (stale draft) |
| Carriers | `undo`, `redo`, `undo.list` (`app/shell/data_calls/undo.rs:9-30,170-190`); MCP `gremlin_undo`, `gremlin_undo_list` (`server.py:1097,1116`) |
| Tests | `ui/binding_pages/control_layout/tests.rs` (251), `hardware_layout/tests.rs` (412), `keyboard_layout/tests.rs` (378), `logical_layout/tests.rs` (598), `osc_layout/tests.rs` (795); `core/profile_model/tests.rs:158,377,414,614,661,677`; `app/api_journal.rs:293,314,331,363`; `app/shell/data_calls/tests.rs` (undo.list 270, 328, 874-882), `parts_tests.rs:229,282,512` |
| Risks | Finding 3 (three more Undo lists), finding 8 (the fingerprint). `library_ops.rs` is 1206 lines and `profile_host.rs` 1356: the new Undo list and the connection edits need their own modules |

### Pages: small pictures on the rows; the tree editor removed (R15, R16 in part)

| Item | Where |
|---|---|
| Tree editor (removed) | `qml/ActionPane.qml` (443), `ActionNode.qml` (528), `RootActionNode.qml` (60), `ActionDragDropArea.qml` (10), `InputItemBinding.qml` (119), `InputItemBindingConfigurationHeader.qml` (309), and also `qml/InputConfiguration.qml` (106, used only by ActionPane), `ActionSelector.qml` (136, map 05:82); Rust `ui/action_tree_editors.rs` (175), `ui/profile_qml/action_tree.rs` (147), `ui/profile_qml/bindings.rs` (401), `core/action_tree.rs` (776) |
| Pages | ActionPane placed at `qml/DeviceBindingsPage.qml:590` (870), `KeyboardPage.qml:342` (584), `LogicalPage.qml:347` (797), `OscPage.qml:823` (**1263**); Rust `ui/binding_pages/hardware_layout.rs` (1155), `keyboard_layout.rs` (978), `logical_layout.rs` (883), `osc_layout/*`, `qt_base.rs` (990) |
| Row text | `core/binding_summary.rs` (528): `sequences_for_item` 98, `item_does` 170, `sequence_is_simple` 253, `binding_leaves` 279, `recognise` 449, `shape_summary` 495; read by `ui/backends/hardware_layout.rs`, `layout_profile.rs`, `sensitivity/read.rs`, `sensitivity/write.rs`, `hardware_layout/notes.rs`, `core/library_contents.rs`, `app/device_names.rs`, `app/plugin_host/apply.rs`, `app/shell/data_calls.rs` |
| Map owners | 05:171 (list page glue), 05:259-293 (entry rows), 05:332 (shared control page base), 01:435 (shared list base) |
| Spec changed | 05 S4, S6, S20, S26 (05:420-455); 05 S131 (05:613, live lights are "an optional decoration of the shared tree") |
| Action ids that go (spec change needed: `action_ids.txt` header line 6 "an id is removed or renamed only by a spec change") | `bindings.action.delete/open`, `keyboard.action.*`, `logical.action.*`, `osc.action.*`, the four `*.row.addAction`, `editor.binding.move/remove`, `editor.node.*` (6), `editor.pane.*` (4), `editor.selector.add.action`: 25 ids in `native/crates/app/tests/data/action_ids.txt` (1086 lines) |
| Tests | `test/unit/test_list_pages_alike.py:96` `test_page_exposes_action_pane` (pins ActionPane on every page), `:46` menu from the standard menu; `test/unit/control_menu_harness.qml`, `control_menu_pages.js`, `test_row_lookup.py`; `ui/action_tree_editors/tests.rs` (191), `ui/profile_qml/action_tree/tests.rs`, `ui/profile_qml/tests.rs` (1100), `core/action_tree/tests.rs` (322), `core/binding_summary/tests.rs` (106), `ui/action_editor_backend/tests.rs`, `ui/gripes_gg4_x1_tests.rs`, `ui/gui_gripes_gg4b_tests.rs`, `ui/export_import_fix_tests.rs` |
| Risks | Finding 1. `OscPage.qml` is 1263 lines and `hardware_layout.rs` 1155 |

### G. The live layer (while running)

| Item | Where |
|---|---|
| Owners | Reason record `core/wiring/path_record.rs` (740): `PathRecord` 35-52 (public fields are strings: `actions: Vec<String>` 48, `outputs` 50, `steps_us` 52), `BindingReason` 71, `Reason` 80, `note_reason` 135, `note_list(action, list: &'static str)` 152, thread-local notes 127-129; `PathAction {id, action, lists}` `core/wiring/callbacks.rs:64-70` (the ids are there inside, then flattened); `path_actions` 151; record built `dispatch.rs:345-389` (`path_begin`, `path_row_due`, `path_end`); observers `core/wiring/observe.rs` (152): trait 22-36, `add` 70, `remove` 81, `each` 113 (no lock held, input thread); axis rate `core/trace.rs:86-88` |
| Map owners | 06:117 (run observers, one registry), 13:102 (`Engine::live_explain` at `app/test_mode/live.rs:345`) |
| Spec changed | 06 S196 (map 06:433), 06 S197 (06:434), 13 S147 (13:350), 01 S148 (01:674, axis lines at the rate) |
| Carriers | `binding.explain` (`app/shell/path_calls.rs:22`; MCP `gremlin_binding_explain` `more_tools.py:306-316`); `bindings.stats` (`app/shell/bstats_calls.rs:34`; MCP `more_tools.py:363-373`); Trace's Path line `path_record.rs:682,730` |
| Tests | `core/wiring/path_record/tests.rs` (584): `observers_hear_events_bindings_and_the_stop` 538, `explain_refuses_a_control_no_mode_binds` 416; `actions/condition/tests.rs:1059-1124` (an observer that wants paths); `test/behaviour/test_future_calls.py:689-858` (binding.explain, the Path row, bindings.stats) |
| Risks | **Thread:** observers run on the input thread (`observe.rs:8-10`; 06 S100 map 06:414). No ui-crate observer exists today; the only ones are `binding_stats.rs:275` and `app/session_record.rs:278`. The editor needs a queued hand-off to the Qt thread. Precedent: `app/test_mode/main_run.rs:3-11` (`RunEvents` posted to the main thread). Findings 6 and 7. `BindingId.n` (`observe.rs:151`) is a binding's place among its input's bindings, and `bindings.stats` reports by it |

### H. Preview (the real engine with fake outputs, while stopped)

| Item | Where |
|---|---|
| Owners to reuse | `Wiring::build` / `build_with_logical_device` (`runtime.rs:112,117`); `Outputs::recording` / `recording_with_host` (`core/output.rs:1011,1045`; `HostRecorder` 600; file **1472**); `InputStateTable` (`wiring/state.rs:82,290`); `set_outputs` 400, `set_input_state` 448, `run_due_timers` 471 ("Call on the input thread"), `process_event` 541, `start` 322, `stop` 345; test harness `wiring/tests/context.rs:151-157` |
| The Run's build (what Preview must not do) | `app/test_mode/engine_run.rs:104-200` `start_run`: `action_state::clear` 119, `modules.reload_configured` 122, keep-alive 125-126, OSC reload 130, scripts `set_active` ~171-176, the build 172-174, then outputs, input state, sinks, monitor and trace tap 183-200; the Run's wiring lives in `Engine.wiring: Mutex<Option<Wiring>>` "used on the input thread only" (`app/test_mode.rs:701-702`) |
| Map owners | 06:79 (running flag), 13:102 |
| Spec changed | new page 16; 05 S162 (the Sensitivity window's Preview, glossary 95) as the word's precedent |
| Tests | `wiring/tests/context.rs`, `wiring/tests/run_timers.rs` (129) |
| Risks | **Build-only wiring:** the pieces exist, but `start_run` bundles them with the Run's side effects. A builder error fails the whole build (`factory.rs:310-315`; for example `actions/smart_toggle.rs:375` `a_missing_delay_fails_the_build`). **Threads:** a `Wiring` is single-threaded (`wiring.rs:12-13`), the record's notes are thread-local (`path_record.rs:127-129`), and timers need `run_due_timers` called on the same thread. So Preview runs on the input thread while stopped, or on one thread started through `gremlin_core::threads`. **Global state:** the observers (finding 6); `action_state` `REGISTRY` (`actions/action_state.rs:25`, cleared only at Run start and Stop); `macro_action.rs:622` `PLAYING` (a count across all threads; what waits on it was not checked, UNPROVEN). Adding Preview code to `output.rs` would push it past 1,500 lines |

### I. Drawing and layout (automatic layout, Tidy, Align, culling, press to find)

| Item | Where |
|---|---|
| Owners (patterns) | `qml/rig_align.js` (101), `rig_hit.js` (429, `selectBand` 388), `rig_find.js` (97), `VkbRigEditor.qml` zoom to selection ~700, select all ~880; new core layout module (C6) |
| Map owners | 07 section 3 (74-292) |
| Spec | page 16; 07 statements are the look only |
| Tests | none for layout today (no layout code exists) |
| Risks | The layout must be deterministic and live in core so it can be tested without Qt (C6) |

### J. Ways in (toolbar, Tools › Mapping, Edit in Flow Editor, double-click, Enter, drop on a row)

| Item | Where |
|---|---|
| Owners | Toolbar `qml/MainToolbar.qml` (213): Mapping Editor caption 169-170, Device Library 177-184, the compact list 26; width rule `qml/Main.qml:87-89,103-105` (956); menu commands `qml/main_commands.js:125-141` (Tools › Mapping; 313 lines); registry `theme/Gremlin/Menus/commands.js` (862); row menu `qml/control_menu.js` (564): Add Action 203-206, `standardMenu` 362, quick row 386; called at `DeviceBindingsPage.qml:800`, `KeyboardPage.qml:446`, `LogicalPage.qml:548`, `OscPage.qml:1077`; drag sources `qml/ActionNode.qml:211-226` |
| New | `qml/ControlTree.qml` (1202) has no double-click or Enter handler today (a plain grep found neither) |
| Map owners | 13:95 (action list in `commands.js`), 13:141 (menu command list), 01:386 (Search entry rows), 01:325 (View commands) |
| Spec changed | 13 S119, S120, S125, S127 (map 13:322-330); 01 toolbar and Tools menu statements |
| Guards | `native/crates/app/tests/action_guard.rs` (1208) with `action_guard/ids.rs` (727), `uses.rs`, `scanner.rs`; `app/tests/control_api_guard.rs` (571); `action_ids.txt` (every new id gets a line) |
| Risks | `ControlTree.qml` is 1202 lines; `help/tools.js` is **1460** (help for the Tools menu entries must go in the new topic files) |

### K. Words, spec page 16, Help, glossary

| Item | Where |
|---|---|
| Owners | `claude/glossary.md` rows 95 (Preview), 146 (shared, "Shared with …"), 328 (Wire: a code word, never on screen), 342 (Test now); Help `qml/help/device_bindings_actions.js` (1135, rewritten), new `binding_flow_editor.js`, `action_library.js` |
| Guards | `test/unit/test_checkbox_words.py` (no "tick" words; "the profile is running"; the design's "Create ticks" must read "Create checkbox" on screen); `test/unit/test_naming_rule.py`; `test_spec_line.py`; `test_help_*.py`; `test_device_pack_restore_import_words.py` (the Before box words) |
| Risks | Nit 14 (Connection type names) |

### Logic checker (hints only)

| Item | Where |
|---|---|
| Owners to reuse | Health `core/health.rs` (1146; finds no loops today); the doctor `core/doctor_profile.rs` (reachable at 61); users of a box `inputs.rs:235`; unfinished actions `library_ops.rs:1085` |
| Spec | page 16 only; broken outputs stay Health's (01 / 06 Health statements) |
| Tests | `test/behaviour/test_health.py` |
| Risks | `health.rs` is 1146 lines: the checker needs its own module |

### L. Converter (one time) and the three stages

| Item | Where |
|---|---|
| Entry points (where old-layout text arrives) | profile read: `core/profile_xml.rs:266` `read` → `read_root` 314 (the version gate at 321), reached by `core/library_profiles.rs:381` (the open profile), `core/library_copy/disk.rs:27`, `core/device_pack/files.rs:159,435`, `app/shell/data_calls/profile.rs:194`, `app/own_scripts.rs:138`, the Run's own read `app/test_mode/engine_run.rs:263` and `main_run.rs:372`; packs: `core/device_zip/actions.rs:141` `read_back`, `core/device_zip/wires.rs:271` (no version, finding 5); History restore `core/history/restore.rs`, `app/history_host.rs`; recovery copies `core/recovery.rs`; Library store `app/library_store/*`; start-up steps `app/shell/start_steps.rs` (the window at first start) |
| One-time tracking precedent | `claude/todo.md:140` (OT-2 and OT-2b, tracked in item 109) |
| Map owners | 04:71, 08:83 (Restore's copies next to the profile), 10:93 |
| Spec changed | 04 (format), 08 (History converts on restore), 10 (configurations) |
| Tests | every fixture in finding 2; `profile_xml.rs:1192,1279`; `core/history_profile/tests.rs`; `core/device_pack/tests/pack_reading.rs` (144), `golden.rs` (173) |
| Risks | Findings 4, 5, 11. `profile_xml.rs` is 1352 lines with its tests inside, so the converter can't go there. Shared stateful actions split one box per place (C11): OSC Feedback ids (finding 11) |

## The 13 final screens

Files in `claude/plans/2026-12-23-binding-flow-pictures/final/` (all 13 are there; drawn by `finaldraw.py` and
`final_*.py`).

| Picture | Parts | Main owners touched |
|---|---|---|
| `01-main-window-device-bindings.png` | pages, R15 | `qml/DeviceBindingsPage.qml`, `core/binding_summary.rs`, `qml/ControlTree.qml`; tree editor removed (finding 1) |
| `02-main-window-ways-in.png` | J | `qml/MainToolbar.qml`, `qml/main_commands.js:125-141`, `qml/control_menu.js:203-206,362-386`, `action_ids.txt` |
| `03-flow-editor-editing.png` | D, A, B, F, I | new window on `ToolWindowMemory.qml`; model edits through `profile_model` with one Undo list; edit lock |
| `04-flow-editor-box-settings.png` | F.1 | the 31 `action_plugins/*/…Action.qml` forms and `ui/action_editor_*`; draft/commit `library_ops.rs:474,694`; finding 8, finding 9 (window key) |
| `05-flow-editor-running.png` | G, F.3 | `path_record.rs`, `observe.rs`, `dispatch.rs:345-389`; `load.rs:184-200`, `traits.rs:215-217` (pass for moves); findings 6, 7 |
| `06-flow-editor-preview.png` | H | `runtime.rs:112-541`, `output.rs:1011-1045`, `state.rs:82`; finding 6 |
| `07-flow-editor-overview.png` | I | new core layout; `rig_align.js`, `rig_hit.js`, `rig_find.js` patterns |
| `08-flow-editor-hints.png` | logic checker | `health.rs`, `doctor_profile.rs`, `inputs.rs:235` |
| `09-flow-editor-insert-flow.png` | E.2 | `device_pack/plan.rs:32`, `library_copy/plan.rs:352`, `LibraryBefore.qml`, `library_ops.rs:315-376`, `device_pack/undo.rs:78` |
| `10-flow-editor-save-flow.png` | E.2 | new flow store; `clone_action` (`library_ops.rs:327`) |
| `11-action-library-window.png` | E.2 | new window; `WindowDeviceLibrary.qml:1173` (drop pattern), `app/library_wiring.rs:718` (folder) |
| `12-converter-before.png`, `13-converter-after.png` | L | entry points in table L; `app/shell/start_steps.rs` |

## Shared files many parts touch (and their size)

| File | Lines | Parts |
|---|---|---|
| `core/profile_model/library_ops.rs` | 1206 | A, E, E.2, F |
| `app/profile_host.rs` | 1356 | E (History), F (edit lock) |
| `core/output.rs` | 1472 | H |
| `actions/validity.rs` | 1399 | A, C |
| `core/profile_xml.rs` | 1352 | A, E, L |
| `ui/binding_pages/hardware_layout.rs` | 1155 | pages, F |
| `core/health.rs` | 1146 | A (loops in Health), checker |
| `actions/macro_action.rs` | 1156 | A (Wait copies Macro's rules) |
| `qml/OscPage.qml` | 1263 | pages |
| `qml/ControlTree.qml` | 1202 | pages, J |
| `qml/help/tools.js` | 1460 | J, K |
| `core/wiring/dispatch.rs` | 652 | A, G |
| `qml/control_menu.js` | 564 | pages, J |

## Where to start (smallest safe first slices)

Each slice keeps today's behaviour unless it says "changes behavior: the user decides".

1. **The action registry as an addition (C).** Each `actions/<kind>.rs` declares its tag, shown name, heading,
   accepted inputs and today's list names as points. The registry is checked against `ActionFactory::tags()`
   (`factory.rs:145`), the rules (`validity.rs`) and `usages::children_of` (`usages.rs:162`) by a guard test.
   Nothing reads it yet. The registry gets its own module, not `actions/validity.rs` (1399 lines).
2. **An observer registry per wiring (unblocks G and H).** Let a `Wiring` carry its own `Observers`
   (`observe.rs:46-61`), with the program's static registry as the default. No behaviour change. Add a test that
   a second wiring's events do not reach the program's observers.
3. **Guarded graph walks.** Add a seen-set to `action_analysis::extract_sequences` (`action_analysis.rs:146`) and
   `usages::leaf_actions` (`usages.rs:276`), each with a test on a looped fixture. This fixes a possible hang
   (nit 13, UNPROVEN). A guard in `insert_action` (`library.rs:129`) that refuses loops: changes behavior, the user
   decides.
4. **Preview's engine core with no window.** In core: `Wiring::build` + `Outputs::recording_with_host` +
   `InputStateTable`, run on one thread, using slice 2's own registry. Tests only, no UI (H).
5. **The places attribute, skipped everywhere it must be.** Add it to History's `resolved`
   (`history_profile.rs:268-274`), `profile_diff.rs:333`, `library_contents/canon.rs:269-272` and the draft
   fingerprint (`library_ops.rs:444-455`). Each skip gets its own test (E, finding 8). This is harmless before
   any box can be moved.
6. **The converter's shape detector and its fixture list.** Recognise the old layout by its list tags for text
   and for pack blocks (finding 5), reading versions 14, 15 and 16 (finding 4). Write the list of all ~150 text
   fixtures and the 29 binary packs (finding 2). Read only, no writes.
7. **Spec first (the design's own rule, section 10).** Write page 16 and the changed statements listed in the
   tables: 04 S49, S71; 05 S4, S6, S20, S26, S60, S67, S99, S131, S164; 06 S38, S94, S196, S197; 08 S15; 09 S157,
   S158; 10 S69; 13 S70, S72, S119-S127, S147, S150. Include the 25 action ids that go (pages table). Settle
   findings 1, 3, 9 and 11 before Stage 1's agents start.

## Checked, no issue

- `core/device_zip/wires.rs:305-314` `reached` walks a pack's actions with a seen-set.
- `core/profile_model/actions.rs:182-200` `reachable` uses a seen-set, so a looped library is visited once.
- `core/wiring/factory.rs:310-315` stops a looped build at depth 64 with an error and doesn't hang.
- `core/profile_model/modes.rs:587-597` refuses a mode parent that would make a loop (a precedent for the
  connection loop rule).
- `bindings.move` (`app/shell/data_calls/bindings_write.rs:475`, `model.move_action`) only moves inside one list,
  so it can't make a loop.
- `core/wiring/observe.rs:103-116`: with no observer, one relaxed load per event (as the design says).
- `qml/Main.qml:87-89,103-105`: the minimum width is the larger of 1300 dp and the icons-only toolbar (as the
  notes say).
- The 13 final pictures named in the design's "Approved pictures" are all in `final/`.

## Not checked

- The file-size guard's tracked-file list (`git ls-files`): the tree is not a git checkout, so `wc -l` covers
  every file.
- What waits on `macro_action.rs:622` `PLAYING`, and whether Preview's macros could hold up a later Run's Stop.
- Whether today's editors let you share a nested action through the UI. Only Reference's `library.adopt`
  (`ui/action_editor_backend/reference.rs:400`) was seen; it was not traced.
- The behaviour tests and QML tests were not run; nothing was built.
- The Python-era rows of the program map (many section 3 rows still name `gremlin/*.py`) were not matched row by
  row against the Rust owners.
- The pictures were listed but not looked at.
