# REVIEW-SPLITS and REVIEW-QML (2026-12-21, read-only) — condensed by the lead

## REVIEW-SPLITS (Rust splits) — 0 bugs found
1. Four include! splits with no cxx-qt reason → convert to `mod` parts (control_layout 7, osc_layout 9, window_plumbing/tools 9 (+ inline `pub mod qt` → tools/qt.rs, tools_tests.rs via #[path] → tools/tests.rs), screen_saver_window 9). module_model keep (bridge in root). action_editors/macro (no bridge) → mod.
2. 51 new split files miss the SPDX line (AGENTS.md:139) — list in the full report (modules/tests*, wiring/tests*, library_copy parts, device_pack/tests/*, history/tests.rs, os_win tests, hidhide tests, macro_action/map_to_vjoy/update tests, module_model parts).
3. Forwarder re-exports to remove (repoint callers): hidhide_window `pub use py_bool` (1 caller); profile_xml `float_repr as py_float` (12 importers; name trap: osc_feedback_window py_float = parse); `python_float as parse_py_float` in profile_xml.rs:255 and action_write.rs:15 (~12 callers); osc_feedback_window py_eq/py_float re-exports (3 uses); library.rs:70-73 re-exports 8 os_errors names (~20 uses; move library/tests/os_error_texts.rs to os_errors tests); osc_layout/text.rs `num`, `truthy` aliases; library_store/tests.rs EnvOf.
4. Misleading part names/headers: tools/popup_calls.rs header, find_scroll.rs/input_calls.rs/window_calls.rs headers; control_layout filter.rs (→ events.rs), state.rs (undo engine → undo.rs), rows.rs; control_layout.rs:48-114 free fns → rows_build.rs; module_model/file_watch.rs holds CardSizes; osc_layout/layout_events.rs OSC_DEVICE_UUID (one of 6 copies of the OSC device id; owner core modules.rs:21 UUID_OSC; others fingerprint.rs:174, gmap_write/condition.rs:22, action_editors/macro/types.rs:4, backends/logical_layout.rs:42).
5. Glob re-exports → explicit lists: library.rs:65-68, library_copy.rs, device_zip.rs (5), device_pack.rs (6). No leak today.
6. Scattered test files: device_pack (tests/ + 4 sibling *_tests.rs + 2 #[path] loads; library_port_tests.rs vs tests/library_port.rs), stores (4 tiny test files + #[path] limits tests), control/json_reader_tests.rs, history/py_text_tests.rs; duplicate include_str consts in test_mode/tests/seed_and_hooks.rs:1006-1062; no //! on test files.
7. Move-history noise in module docs: 11 device_pack parts "Moved out of…", 3 osc_net parts, hidhide/fake.rs, pyfloat.rs:4.
8. Stale pointers: "wiring.rs lookup" (module_pairing.rs:85,:351, viewer_owners/tests.rs:1034), map_to_vjoy/tests.rs:441 modules.rs log_once (now modules/output.rs:224), DialogConfigureModule.qml:467; old port wording in control_layout.rs:3-7, osc_layout.rs:11-12, screen_saver_window.rs:11-18.
9. Still large: hidhide.rs inline `pub mod win` (1011-1650) → hidhide/win.rs; module_model/list_model.rs 1,039; big test parts (optional).
10. Two import styles in mod parts (explicit vs use super::*): leave.

## REVIEW-QML — no broken reference found
1. Dead functions carried into parts: DeviceMapCommandMenus.qml cutNow (:45), selectAllNow (:229); DialogDeviceMappingEditor.qml _say (:1908); confirm.js openTitle, control_menu.js inputTypeOf (UNVERIFIED: Rust may call by name); ResponseCurveAction.qml widgetSize.
2. Unused imports: Main.qml HelpLinks; DeviceMap* parts import 5 modules most don't use; Elite parts Style/Menus; DebugFrame/ScriptManager Helpers; VkbRigEditor Menus. (~70 files import Universal as U unused — UNVERIFIED, not today's.)
3. `_`-private functions called across parts (~40 in Elite), call cycles (DeviceMap Recovery↔EditSession, ViewState↔CommandMenus; Elite several). Main parts are one-directional.
4. Functions that could move into existing parts (editor still 2,292 lines): Recovery, CommandMenus favourites/keys, Pictures, Planes, Pool, ViewState; a DeviceMapExport part (~16 functions, ~200 lines); panels.
5. Naming/pattern inconsistencies: ids (_mainX, _dmX, Elite mixed), file prefixes (Elite has none, *Logic vs role names), header wording, state writes (_root.x vs bare); bare close() in DeviceMapEditSession.qml:206 → _editorWin.close().
6. Elite `_sameSwap` in HardwareLogic.qml:13 and HardwareSection.qml:92 differ — rename or merge (merge = behaviour → USER).
7. Glossary: ConflictsView.qml:278 "Undo accepting %1 as unbound"; WindowActions.qml:358-367 "accepted unbound command" → "not bound" (user-visible text → USER OK; glossary says Not bound).
8. Python-era: MainSearch.qml:20 names gremlin.modules.claim.key_id; theme/Gremlin/Compact/AGENT.md name.
9. 13 windows still call Commands.closeWindow directly; 8 one-line _act wrappers with a different signature — move onto window_actions.js (mechanical).
10. test_spec_test_tags fails on stale tags (test_mode/modules splits).
