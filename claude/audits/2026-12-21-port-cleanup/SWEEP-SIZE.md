# SWEEP-SIZE: size survey and temporary-code check (read-only)

Start 04:44, end 04:46 (2026-12-21). Tree: E:\RustBuild\wt\act-stage2 (act/stage2). No repo file changed.
Counts are physical lines (script count). "Prod" = lines outside inline `#[cfg(test)] mod x { ... }` blocks. Files in the tree that were split today (action_editor_models.rs is still 4,144, see below) were counted as they stand now.

## PART 1: Size survey

No .cpp/.h file is over 1,500 (largest: native/crates/ui_shim/src/window_tools.cpp 1,222). No .js in qml/plugins/action_plugins is over 1,500 (largest qml/help/tools.js 1,386). Over 1,500 in total: 60 files (incl. 3 QML, 5 core test files). native/crates/scripting/src/variables.rs is exactly 1,500 (not listed).

### Top table (program files over 1,500 lines, sorted by size; tests listed separately below)

| Lines | Prod | Inline tests | File | Verdict |
|---|---|---|---|---|
| 7,258 | 3,859 | 3,399 | native/crates/app/src/test_mode.rs | SPLIT (tests out first) |
| 4,513 | 3,952 | 561 | core/src/library_copy.rs (tests already in library_copy/tests.rs) | SPLIT: one 2,340-line `impl Copier` |
| 4,144 | 4,144 | 0 | ui/src/action_editor_models.rs | split already done? still 4,144, see note |
| 3,933 | - | - | qml/DialogDeviceMappingEditor.qml | in flight, skipped |
| 3,925 | 3,925 | 0 | core/src/library.rs | SPLIT: one 2,350-line `impl Library` + helpers |
| 3,378 | 3,378 | 0 | core/src/wiring.rs | SPLIT |
| 3,338 | 3,320 | 19 | core/src/modules.rs | SPLIT |
| 3,309 | 2,256 | 1,054 | core/src/trace.rs | SPLIT tests out, then Tracer |
| 3,199 | 3,077 | 123 | core/src/history.rs | SPLIT: `impl History` 1,940 |
| 2,785 | 2,076 | 710 | os_win/src/screen_saver_win.rs | tests out; rest keep or 2-way |
| 2,725 | 1,780 | 946 | os_win/src/osc_net.rs | tests out; rest SPLIT 3-way |
| 2,665 | 1,889 | 777 | drivers/src/hidhide.rs | tests out; fake out |
| 2,650 | 1,169 | 1,482 | actions/src/macro_action.rs | tests out only (then 1,169 keep) |
| 2,514 | 2,515 | 0 | ui/src/binding_pages/control_layout.rs | SPLIT: one 1,380-line `impl ControlLayout` |
| 2,468 | 2,469 | 0 | ui/src/window_plumbing/tools.rs | SPLIT by tool call |
| 2,467 | 2,468 | 0 | ui/src/screen_saver_window.rs | SPLIT: helpers / rows / window |
| 2,438 | 2,439 | 0 | ui/src/binding_pages/osc_layout.rs | SPLIT: store / page |
| 2,411 | 1,636 | 776 | core/src/stores.rs | tests out |
| 2,405 | data | - | ui/src/notes_testdata/entities_table.rs | KEEP: generated HTML entity table |
| 2,389 | 2,390 | 0 | core/src/profile_model/mod.rs | SPLIT: one 1,509-line `impl ProfileModel` |
| 2,349 | 2,350 | 0 | ui/src/module_model.rs | SPLIT: two qobject impls |
| 2,329 | 2,330 | 0 | core/src/device_zip.rs | SPLIT (2 subjects) |
| 2,316 | 2,317 | 0 | core/src/screen_saver.rs | SPLIT: `impl ScreenSaverMode` 1,443 |
| 2,283 | - | - | qml/Main.qml | in flight, skipped |
| 2,242 | 2,172 | 71 | core/src/os_errors.rs | KEEP-ish (5 items, see detail) |
| 2,169 | 2,170 | 0 | app/src/shell/data_calls.rs | SPLIT by call family |
| 2,141 | 1,286 | 856 | app/src/shell/device_calls.rs | tests out |
| 2,069 | 1,386 | 684 | os_win/src/osc_manager.rs | tests out |
| 1,997 | 1,998 | 0 | ui/src/action_editors/macro.rs | SPLIT: Step / MacroEditor |
| 1,949 | - | - | plugins/elite-dangerous/ui/Main.qml | SPLIT logic into controllers |
| 1,940 | 1,941 | 0 | ui/src/search_window.rs | one-subject; optional 2-way |
| 1,861 | 1,852 | 10 | app/src/osc_host.rs | optional 3-way |
| 1,853 | 1,774 | 80 | app/src/shell/program.rs | keep or 2-way |
| 1,829 | 1,830 | 0 | ui/src/module_window.rs | optional |
| 1,824 | 1,825 | 0 | plugin_elite/src/dispatch.rs | SPLIT: one 1,446-line `impl Plugin` |
| 1,798 | 1,799 | 0 | ui/src/profile_qml_model.rs | KEEP (qobject bridge) |
| 1,796 | 1,797 | 0 | core/src/config.rs | keep (one subject) |
| 1,786 | 993 | 794 | core/src/library_profiles.rs | tests out |
| 1,784 | 1,785 | 0 | core/src/control.rs (tests inline 671) | tests out (1,114 left) |
| 1,783 | 1,784 | 0 | ui/src/sensitivity_window.rs | KEEP / optional |
| 1,763 | 1,764 | 0 | ui/src/sensitivity_model.rs | KEEP (4 qobject impls) |
| 1,719 | 1,720 | 0 | ui/src/device_library_ops.rs | optional (Steps / Ops) |
| 1,718 | 1,719 | 0 | core/src/search_index.rs | keep (one subject) |
| 1,694 | 1,695 | 0 | ui/src/backends/modules.rs | optional by trait impl |
| 1,686 | 1,687 | 0 | ui/src/input_viewer_model.rs | KEEP (qobject bridge) |
| 1,668 | 467 | 1,202 | actions/src/map_to_vjoy.rs | tests out only |
| 1,663 | 1,664 | 0 | ui/src/device_library_window.rs | keep |
| 1,656 | 744 | 913 | core/src/updater.rs | tests out only |
| 1,626 | 956 | 671 | core/src/library_swap.rs | tests out only |
| 1,616 | 1,617 | 0 | ui/src/action_editor_backend/macro_tag.rs | keep (one subject) |
| 1,610 | 1,611 | 0 | app/src/library_store.rs | optional (4 trait impls) |
| 1,604 | 1,605 | 0 | ui/src/main_window/backend.rs | keep (one 1,293-line impl, tests already out) |
| 1,571 | 1,572 | 0 | core/src/settings_registry/table.rs | KEEP: a data table |
| 1,533 | 769 | 765 | ui/src/update.rs | tests out only |
| 1,516 | 1,517 | 0 | app/src/shell/diag_calls.rs | keep (one family) |
| 1,501 | 1,502 | 0 | ui/src/device_library_model.rs | keep (qobject) |

Rank of the real work: biggest wins are (1) test_mode.rs, (2) the single giant `impl` blocks (Copier, Library, ProfileModel, Plugin, ControlLayout, Rules), (3) inline test blocks that still sit in production files (11 files, ~9,300 lines total).

### Test files over 2,000 lines (and next largest)

| Lines | File | Note |
|---|---|---|
| 3,481 | core/src/screen_saver/tests.rs | split by subject (watchdog/wake/power/devices) into screen_saver/tests/*.rs |
| 2,675 | core/src/library/tests.rs | split to match library's subjects (setups, history, import/export, merge, tidy) |
| 2,641 | core/src/library_copy/tests.rs | split: copy, active, undo, outputs retarget |
| 2,263 | core/src/wiring/tests.rs | split: factory/build, modes, virtual buttons, dispatch |
| 2,023 | core/src/modules/tests.rs | borderline; split claims/calibration vs device folders/gate |
| (python) 2,091 | test/unit/test_installer_drivers.py | Python test, retired with the Python tests |
| 1,993 / 1,951 / 1,729 | config/tests.rs, window_plumbing/tools_tests.rs, plugin_host/tests.rs | under 2,000, optional |

Also noted (not asked): tools/gremlin_mcp/server.py is 2,305 lines (Python, MCP server for the control API).
Test files between 1,000 and 1,700: about 25 more (see Appendix); the whole 1,000+ list is in the inl.py output (action_guard.rs 1,616, window_audit.rs 1,371, ...).

### Detail per file over 1,500 (what it holds, split suggestion)

Format: file: subjects found (line numbers), then suggested pure move.

**native/crates/app/src/test_mode.rs (7,258)** Despite the name this is the production `Engine`: the program with fake drivers (the "Test Stick", fake vJoy/Xbox, remembered keys), used by `--test-mode` and by every behaviour test. It holds: env/flag/vJoy-id helpers and the test stick module seeding (1-360); Engine adapter types (`EngineDevices`, `EngineVJoy`, `EngineHotPlug`, `EngineNames`, 360-560); `Engine` struct (598) and two giant `impl Engine` blocks (741-2731 = ~2,000 lines, 98 methods: build, start/stop run, pump thread, plug/unplug, send_input, step_clock, OSC loopback; 2732-3060 = 330 lines); OSC helpers (3061-3175); facts for health (3199-3430, `TestFacts`, `EngineFacts`); `register_calls` (3512-3779, 270 lines, the control calls); `windows_spec`/`control_api` (3796-3858); `mod tests` 3860-7258 (3,399 lines). Suggest, in order: (a) tests to `test_mode/tests.rs` or `test_mode/tests/<subject>.rs` (-3,400, pure move, the module already has `test_mode/` with live, main_run, rig_calls, run_log, screens, sensitivity_feed, snapshots, ssm_feeds_tests); (b) `engine.rs` (struct + build + shutdown ~700), `engine_run.rs` (start/stop/run ~600), `engine_pump.rs` (pump, plug, send, step_clock ~700); (c) `facts.rs` (~250), `osc.rs` (~120), `calls.rs` (register_calls ~300). Result: files of 300-800 lines.

**core/src/library_copy.rs (4,513)** constants/result types and ports (1-730, ~700); free helpers (726-1460, ~740: vjoy usage scans, labels, module files); `Gather`, `GoesInto`, `PutBack` (1284-1440); `impl Copier` 1467-3807 (2,340 lines, 47 methods in clear families: copy/plan (1625-1870, 2541-2810), active/edit tracking (1893-2500), built-in/put-on (2384-2540), output retarget (2810-3110), restore/follow (3107-3410), undo (3432-3807)); `DiskProfiles` port (3848-3945); inline tests 3945-4511 (561, the other tests are in library_copy/tests.rs). Suggest: `types.rs`+`ports.rs` (~700), `scan.rs` (the free helpers ~740), `plan.rs` (plan_copy/plan_inner/gather/copy_checks/copy_inner ~900), `active.rs` (~700), `outputs.rs` (plan_output/retarget/change_output ~350), `undo.rs` (~450), `disk.rs` (~100), `tests.rs` for the rest. Pure move of `impl Copier` methods into several `impl Copier` blocks.

**ui/src/action_editor_models.rs (4,144)** Almost all one `mod qobject` (cxx-qt bridge, lines 17-4086) with `type VariantMap` and an `UnknownActionModelRust` tail. It was split into earlier files, so this is the remainder: it is one cxx-qt bridge for many action-editor models; cxx-qt needs the bridge declarations in one `#[cxx_qt::bridge]` per file. If the bridge lists many models, split by model (one bridge per file, like action_editor_backend/); if it is one model with 3,900 lines of impl, split the `impl qobject::X` blocks into sibling files. Needs a look at the contents before moving (I only saw the structure: one top-level `mod qobject`).

**core/src/library.rs (3,925)** (the earlier split moved tests to library/tests.rs, `move_to` and `record` submodules exist). Holds: consts/helpers (52-190), `LibraryFs`/`DiskFs` (194-350), record/setup row types (350-600), JSON helpers (610-960), `impl Library` 1011-3355 (2,350 lines, 79 methods: settings, record/pack_record, rename family, describe/keep, set_active, replace_setup, history lines, change tracking, pack import/read, autosave/limits, delete/remove, tidy, restore_history, search), then OS-error text helpers (3414-3500: `os_strerror`, `winerror_*`, `getaddrinfo_text`), `merge`/`merge_keyed`/`merged_list` (3549-3727), `HistoryPort`/`Steps` (3728-3922). Suggest: `library/fs.rs` (~160), `library/rows.rs` (types ~250), `library/json.rs` (helpers ~350), `library/rename.rs` (~300), `library/settings.rs`, `library/pack.rs` (import/look_at_pack/pack_* ~350), `library/delete.rs` (delete/remove/tidy ~450), `library/merge.rs` (merge fns ~200), `library/steps.rs` (~200); the Library `impl` stays split across files. Note os-error text duplicates os_errors.rs, see Duplicates.

**core/src/wiring.rs (3,378)** Subjects: `ActionContext` (49-223, 175), input state (`InputStateTable`, `Inputs`, 264-700, ~440), `LoadRefusal`/`load_row` (699-840), `LogicalDevice` (841-1087, ~250), `Action` trait and sequence (1087-1217), `ActivationMode`/`Activation` (1217-1330), `ActionFactory`, `BuildContext` (1347-1696, ~350), `Request`/`Requests` (1696-1757), `Mode`/`ModeSequence`/`ModeStack` (1757-1988, ~230), `ButtonState`, `VirtualAxisButton`, `VirtualHatButton`, `VirtualButton` (1988-2185, ~200), `Callback`/`MonitorAction`/`MonitorBinding` (2185-2337), `Wiring` and `Dispatch` (2354-3376, ~1,000). Suggest: `wiring/state.rs` (input state ~450), `wiring/logical.rs` (~350), `wiring/actions.rs` (~400), `wiring/factory.rs` (~400), `wiring/modes.rs` (~300), `wiring/virtual_buttons.rs` (~230), `wiring/callbacks.rs` (~150), `wiring/dispatch.rs` (~1,000, maybe 2-way). Tests already in wiring/tests.rs.

**core/src/modules.rs (3,338)** Subjects: input/output kind and name helpers (40-160, 460-580), `Claim` (161-270), `Curve`/`Calibrations` (271-460), `Module` and file reading (578-770), `DeviceContext` (777-1045, 270 lines; plus implementation to ~1050), device folder reading/naming (1046-1610: twin numbers, `read_folders`, `folder_index`, `find_device_dir`, `known_controls`), `InputGate`/`GateSources` (1611-1780), `TraceTap`/`Notice` (1781-1890), then `Configured` and more (1884-3314, not fully listed; ~1,400 lines: `InputModules`, `OutputModule`, ...). Suggest: `modules/claims.rs`, `modules/calibration.rs` (~250), `modules/names.rs` (~300), `modules/folders.rs` (~600), `modules/gate.rs` (~300), then the main registry; tests are already out.

**core/src/trace.rs (3,309)** consts (36-75), event types `Kind/Value/OscArea` (80-165), `State` (313-709, config+file state ~400), option registration (709-810, ~100), `Tracer` impl 851-2225 (1,370 lines: the trace_* methods grouped by area: raw, wiring, output, osc, hidhide, ssm, window, timing) and inline tests 2256-3310 (1,054). Suggest tests out (-1,054) then `trace/{types,state,options,tracer_input,tracer_output,tracer_osc,...}.rs`, ~300-400 each.

**core/src/history.rs (3,199)** tests already out (cfg(test) lines are `mod tests;` entries; 123 inline lines are small tests). Holds: constants/Python-parity helpers (48-440, ~390), `History` struct and `impl History` 580-2520 (1,940 lines: queue/worker, record_*, describe, restore, prune), `Unwritable`/surrogate writing (2578-2690), prune (2692-2800), XML/device description helpers (2807-3015). Suggest `history/{helpers,writer,prune,describe,xml_text}.rs` (~1,100 together) and `impl History` into `history/record.rs`, `history/restore.rs`, `history/queue.rs` (~600 each).

**os_win/src/screen_saver_win.rs (2,785)** consts + path/ID helpers (104-480), raw input/power message helpers (285-420), device status (418-480), `expand_vars`/`wide` (479-570), then the window thread/service (570-2075) and inline tests 2075-2773 (710). Suggest tests out (-710) => 2,076; then optionally `screen_saver_win/{consts,devpath,raw_input}.rs` (~500) if the remainder is not one subject; otherwise keep.

**os_win/src/osc_net.rs (2,725)** `LimitedLog`, `OscShared`, `OscSignals`, `Taps` (68-310), text formatters (312-456, ~150), `OscListener` and receive loop (487-835, ~350), `Network`/`AllowList` (832-985), bind errors/port holder (986-1142, ~160), `OscServerSettings` and parsing (1143-1779), inline tests 1779-2714 (946). Suggest tests out; then `osc_net/{trace_text,allow_list,bind_errors,settings,listener}.rs`.

**drivers/src/hidhide.rs (2,665)** IOCTL constants, `ControlHidHide`/`Control` (21-625), HID device listing/names (633-1002, ~370), `mod win` (1011-1655, 650 lines, the real Windows impl), `FakeHidHide` (1656-1889, ~230), inline tests 1889-2665 (777). Suggest `hidhide/{win.rs, fake.rs, devices.rs, tests.rs}` (pure moves).

**actions/src/macro_action.rs (2,650)** step types and reading (39-390, ~350), `MacroDef`/`State`/`Manager` playback (392-1010, ~620), `MacroAction` (1092-1169), inline tests 1169-2650 (1,482 lines, 56% of the file). Suggest tests out only, then prod 1,169 stays one file (or `macro_action/{steps,playback}.rs`).

**ui/src/binding_pages/control_layout.rs (2,514)** helpers and `Row` model (35-570), `Filter`, `Link`, events (574-765), `ProfileAccess`/`Page` traits (766-1009), `ControlLayout<P>` `impl` 1065-2446 (1,380 lines), small free fns (2446-2512). Suggest `control_layout/{rows.rs (~540), filter.rs, traits.rs (~250), layout_a.rs, layout_b.rs}`, splitting the impl by subject (edit, drag/drop, filtering, counts).

**ui/src/window_plumbing/tools.rs (2,468)** Control-API window tools: tree parsing/describing (50-405), key parsing (404-535), `Seam` and the calls: key_call, click_call, drag_call, set_call, read_call, open/close/press/type/screenshot/read_plain/clipboard/fire_timers (763-1330), popups/menu (1375-1536), find/scroll/close_all/animations/wait (1536-2466). Suggest by tool family: `tools/{tree.rs (~400), keys.rs (~130), input_calls.rs (~500), window_calls.rs (~500), popup_calls.rs (~250), find_scroll.rs (~450)}`.

**ui/src/screen_saver_window.rs (2,467)** consts and option rows (32-240), Python-parity parse helpers (242-440), device number / matching helpers (439-560...), rest = window model and actions (to 2466). Suggest `screen_saver_window/{consts+rows ~250, parse ~200, devices ~300, model ~...}` after reading the remainder.

**ui/src/binding_pages/osc_layout.rs (2,438)** `OscInput`, events, `OscBackend` trait (76-290, ~215), text helpers (290-690, ~400), `OscStore` impl 834-1195 (360), `OscPage` impl 1223-2437 (1,215 lines, three impl blocks). Suggest `osc_layout/{backend.rs, text.rs, store.rs, page_a.rs, page_b.rs}`.

**core/src/stores.rs (2,411)** `ModuleFile`, `DevicePack` (1163-1320), `read_pack_problem` (1452-1585), inline tests 1628-2411 (776). Suggest tests out -> 1,636, then keep.

**core/src/profile_model/mod.rs (2,389)** (already a dir with tests.rs and tests_ops.rs); one `impl ProfileModel` 834-2343 (1,509 lines). Suggest split the impl by subject into `profile_model/{modes.rs, inputs.rs, bindings.rs, actions.rs, ...}` (~300-400 each), pure moves.

**ui/src/module_model.rs (2,349)** cxx-qt bridge `mod qobject` (28-553) plus two `impl qobject` blocks (804-1758, 1905-2305). Suggest `module_model/{bridge.rs, slots_a.rs, slots_b.rs}`; cxx-qt restricts where bridge items live, so check first.

**core/src/device_zip.rs (2,329)** 97 items; `collect_wires_report` (1326-1566, 240) and `gmap_members_report` (1792-1949). Looks like two subjects: reading/writing the device zip and wire/gmap reporting. Suggest `device_zip/{read.rs, write.rs, wires.rs, gmap.rs}` (~500 each); needs a closer read.

**core/src/screen_saver.rs (2,316)** `InputClock` impl (468-690), `impl ScreenSaverMode` 873-2315 (1,443 lines). Tests already in screen_saver/tests.rs. Suggest `screen_saver/{clock.rs (~700), mode_state.rs, mode_actions.rs}` by subject.

**core/src/os_errors.rs (2,242)** Only 5 items; 2,172 lines of prod: a Python-parity table of OS error text (data-like) plus text functions; inline tests 71. Keep one subject if mostly table; otherwise split data from logic. Library.rs has its own copy of `os_strerror`/`winerror_*` (see Duplicates).

**app/src/shell/data_calls.rs (2,169)** 78 items: `register_over` (401-617, a table), profile_import (1101-1235), bindings_add/set (1704-1998), many small calls. Suggest by call family: `data_calls/{profiles.rs, bindings.rs, libraries.rs, ...}` (~500 each); data_calls/ dir already exists.

**app/src/shell/device_calls.rs (2,141)** `register` (161-318), module_set (617-787), hidhide_state (1012-1136), inline tests 1287-2141 (856). Tests out first (-856).

**os_win/src/osc_manager.rs (2,069)** `impl OscManager` 261-1387 (1,126 lines), tests 1387-2070 (684). Tests out; then optional split of the impl (listen/feedback/output/learn).

**ui/src/action_editors/macro.rs (1,997)** `Step` (471-630), `MacroEditor` impl 820-1882 (1,062 lines). Suggest `macro/{step.rs, editor.rs, editor_edit.rs}`.

**plugins/elite-dangerous/ui/Main.qml (1,949)** Already component-split (23 sub-QMLs). Remaining: header and layout memory (24-215, ~190), reply handler `_handle` (281-515, 235), refresh/load functions (515-660), keybind file functions (616-800, ~190), hardware/move/plan (800-1000), conflicts/unbound/goto (860-960), files/undo (960-1040), command rows and actions (1040-1700, ~660), view layout (1689-1854), pickers/popups (1860-1949). Suggest QtObject controllers: `KeybindsController.qml` (~250), `HardwareController.qml` (~250), `CommandActions.qml` (~500), `RebuildAndRows.qml` (~300), leaving Main.qml ~600.

**ui/src/search_window.rs (1,940)** one `impl SearchWindow` 819-1909 (1,090 lines) plus types; single subject. Optional: `search_window/{rows.rs, filters.rs, window.rs}`.

**app/src/osc_host.rs (1,861)** `OscRows` (163-340), `AppOscHost` x4 impls (581-776, 837-1415, 1415-1550, 1607-1782). Optional by role (rows/settings/learn/listener).

**app/src/shell/program.rs (1,853)** `AppProgram` impl 234-1103 (869) + `impl Program` 1143-1661 (518); tests inline 80. Keep, or `program/{build.rs, trait_impl.rs}`.

**ui/src/module_window.rs (1,829)** `impl Home` 1059-1824 (765) and ~70 small items. Optional.

**plugin_elite/src/dispatch.rs (1,824)** one `impl Plugin` 121-1567 (1,446 lines). Suggest split by command family into `dispatch/{keybinds.rs, hardware.rs, commands.rs, ...}`.

**ui/src/profile_qml_model.rs (1,798), sensitivity_model.rs (1,763), input_viewer_model.rs (1,686), device_library_model.rs (1,501)** cxx-qt model bridges: `mod qobject` plus `impl qobject` blocks. Keep (one subject each; cxx-qt constrains splitting).

**core/src/config.rs (1,796)** one `impl Config` 513-1225 (712) plus the rest; tests already out. Keep, one subject.

**core/src/library_profiles.rs (1,786)** prod 993 + inline tests 794. Tests out.

**core/src/control.rs (1,784)** prod 1,113 + inline tests 671. Tests out.

**ui/src/sensitivity_window.rs (1,783)** one `impl Rules` 662-1773 (1,112). Keep, or split rules vs UI.

**ui/src/device_library_ops.rs (1,719)** `Steps` (619-779) + `Ops` (874-1538). Optional; has tests already out.

**core/src/search_index.rs (1,718)** profile_rows (386-536), `impl SearchIndex` 1054-1647. Keep.

**ui/src/backends/modules.rs (1,694)** four trait impls for `RustModulesBackend` (478-1694). Optional: one file per trait impl.

**actions/src/map_to_vjoy.rs (1,668)** prod 467, inline tests 1,202 (72%). Tests out.

**ui/src/device_library_window.rs (1,663)** `impl Library` 736-1618. Keep.

**core/src/updater.rs (1,656)** prod 744, tests 913. Tests out.

**core/src/library_swap.rs (1,626)** prod 956, tests 671. Tests out.

**ui/src/action_editor_backend/macro_tag.rs (1,616)** `impl MacroTag` 830-1501. Keep.

**app/src/library_store.rs (1,610)** `LibraryStore` plus trait impls PackStore, GmapEnv, LibraryEnv (tests out). Optional.

**ui/src/main_window/backend.rs (1,604)** one `impl BackendRules` 311-1603. Keep.

**core/src/settings_registry/table.rs (1,571)** the settings table (data). Keep.

**ui/src/update.rs (1,533)** prod 769, tests 765. Tests out.

**app/src/shell/diag_calls.rs (1,516)** `register` 258-442 and 48 small calls. Keep.

**app/tests/action_guard.rs (1,616)** test file: scanner module 320, scan_qml 138. Optional.

### Inline-test tally (production files that still hold their tests)
test_mode 3,399; map_to_vjoy 1,202; macro_action 1,482; trace 1,054; osc_net 946; updater 913; device_calls 856; library_profiles 794; stores 776; hidhide 777; update.rs 765; screen_saver_win 710; osc_manager 684; control 671; library_swap 671; library_copy 561. Sum about 16,000 lines, all pure moves to `<name>/tests.rs` as done for library/wiring/modules/config/history.

### Duplicated Python-parity helpers (maintainability finding)
The Rust port repeats small helpers named after Python semantics in many files, so they could move to one shared module (e.g. core::py_compat). Seen in this survey (struct scan): `py_int` in core/library.rs, core/modules.rs, ui/binding_pages/control_layout.rs, ui/screen_saver_window.rs; `py_truthy`/`truthy` in library.rs, history.rs, modules.rs, macro_action.rs, tools.rs, osc_layout.rs; `py_float` in history.rs, osc_net.rs, screen_saver_window.rs; `py_str`/`py_text`/`py_strip`/`py_or_empty` in history.rs, osc_net.rs, screen_saver_window.rs; `capitalize` in library_copy.rs, osc_layout.rs; `kind_word`/`input_type_value` in control_layout.rs, osc_layout.rs, wiring.rs, library_copy.rs. The names say the Python behaviour is being copied (the port is done), so the comments and names can be tidied once deduped. Also `os_strerror`/`winerror_strerror` helpers inside library.rs (lines 3414-3500) alongside core/os_errors.rs (2,242 lines): check whether library.rs has a second copy. I did not verify the bodies are identical.

## PART 2: Temporary and one-time code

### Temporary code (claude/plans/rust-port-temporary-code.md)
- 119 rows, all status `removed`. Zero rows are `open` or `kept` (header says no row is `kept` since 2026-12-21; TMP-31 and TMP-32 removed).
- No `TEMP (TMP-` marker comment remains in native/, qml/, tools/, test/, plugins/, action_plugins/ or root .py files (Grep over the tree; the only hits are the guard test `test/unit/test_temporary_code.py` and the CLAUDE.md rule text). So no removed row still has a marker, and no open row lacks one.
- The J3 gate flag `claude/plans/rust-port-j3-gate.flag` exists, so the guard is on and passes by having no open row.
- Stale prose references (not markers, so the guard ignores them) that cite removed rows as if still pending. Worth a text tidy:
  - native/crates/app/src/output_devices.rs:5 "the real drivers come with TMP-82" (TMP-82 removed).
  - native/crates/app/src/main_health.rs:3, main_run.rs:3, mapper_wiring.rs:3, mapper_wiring/tests.rs:191 (`TODO (TMP-83)` is described as the old behaviour, fine), tray_wiring.rs:56, profile_port.rs:8, modules_world/store_calls.rs:3, modules_world/tests.rs:3, core/module_import.rs:9, module_import/tests.rs:6, core/auto_mapping.rs:6, program_screens.rs:176/456, shell/program.rs:420/676/834/952/1297/1300, tester_wiring/tests.rs:177/202, tray_host/tests.rs:224, actions/tests/auto_mapping_golden.rs:280: doc comments naming TMP-n as history ("TMP-319 ends here", "TMP-240 closed"). They are history notes; consider rewording to say what the code does, since the tracker rows say removed.
  - test/parity_ui/ssm_helpers.py:11 and test_screen_saver_window.py:56 say `window.type`/`window.close` are "not built (TMP-81)". native/crates/app/src/shell/window_calls.rs no longer contains "not built", so these two comments are stale. They sit in the retired Python parity tests anyway.
  - test/parity_ui/README.md lines 54, 57, 62 cite TMP-57 and TMP-60 as "left in the old files"; both rows are removed.

### One-time code (OT-n)
- No `ONE-TIME (OT-` comment exists anywhere in native/, qml/, tools/, test/, plugins/ (Grep). Only hits: CLAUDE.md rule text and claude/plans/rust-port-packaging.md:198 (a plan row, not code).
- claude/todo.md has no "One-time code" section and no OT-n entries. The only mention is a stale line 116: "the one-time code OT-2 and OT-2b is tracked in item 109" (no item 109 exists in the file; this was noted at claude/audits/2026-12-13-prerelease-map-check/findings.md:56).
- Per that audit and claude/plans/rust-port.md decision 6 (D-RUST-OT-REMOVED): OT-1, 3, 4, 5 were removed 2026-11-20; OT-2/2b/6/7 were not ported to Rust. So there are no open OT entries and none in code. The Python-side OT-2 and OT-2b lived in the retired gremlin/ tree (gone from this branch).
- Suggested tidy: delete or reword the stale todo.md line 116 reference to item 109, and add an empty "One-time code" section ("none open") if the CLAUDE.md rule still wants one.

## Appendix: method
Counted lines of *.rs/*.cpp/*.h/*.qml/*.js under native, qml, plugins, action_plugins (skipping target); structure from top-level `fn/impl/struct/enum/trait/mod` (col 0) and method names in the big impl blocks. Scripts live in the session scratchpad, not the repo. Not verified: bodies of duplicated helpers; the inner structure of action_editor_models.rs, device_zip.rs, screen_saver_window.rs beyond top-level items.
