# Affected by the Device Library configurations change (2026-12-19)

Read-only search by A-TESTS. Plan: claude/plans/2026-12-19-library-configurations/PLAN.md.
Terms searched: saved setup, Saved setup, Restore to This Stick, Save to Device Library, Keep This Autosave, Autosave(s), librarySaveDialog, DialogLibrary*.qml, the Autosaves chip, Device Library.

Status: PARTIAL. Test, string and help lists are complete by file count. Per-line detail is given for the groups marked below. Rust test-name lists and Python test-name lists for parity_ui and golden_files are not expanded yet.

## 1. Tests

### Python (test/)
- test/unit/test_device_library_DD_menus.py (35 hits). Pins the Device Library menus and their wording. Test names at lines 98-206 include:
  - test_a_stick_card_opens_the_device_library_three_ways (98)
  - test_the_card_routes_to_main_s_open_device_library (128)
  - test_the_toolbar_has_the_device_library_button_not_home (142)
  - test_tools_device_setup_has_device_library_not_swap_devices (156)
  - test_swap_devices_window_and_slot_are_gone (170)
  - test_delete_device_steps_say_an_autosave_is_kept (177): pins "autosave" in Delete Device text.
  - test_help_follows_the_device_library (188): pins Help topic wording.
  - test_every_helper_the_card_menu_calls_is_defined_in_the_card (206)
  - Line 152 pins qsTr("Every device and its saved setups"). Changes with the wording.
- test/unit/test_device_library_setup_wires.py (11 hits). Pins wiring of the Library setup actions. Lines 64, 72, 112, 113 pin "Restore to This Stick".
- test/unit/device_library_LU_fake_smoke.py (26 hits). Smoke test of Library actions; line 276 pins the "autosaves" key.
- test/unit/test_device_class.py (11 hits). Pins device/saved-setup naming.
- test/unit/test_vjoy_guard.py, test/vjoy_guard.py, test/unit/_device_folders.py, test/unit/program_options.py: program_options.py line 108 pins "The Device Library: saved setups and autosaves."
- test/parity_ui/test_share_devices.py (83 hits). Lines 1142 and 1152-1154 pin "the saved setup under the device" and the menu item "Restore to This Stick". Largest UI-parity pin.
- test/parity_ui/test_leave_text.py (46 hits). Leave-with-typed-text checks on Library dialogs (the DialogLibrary* pages). Changes when dialogs become side-pane pages.
- test/parity_ui/test_library_copy_undo_names.py (29 hits). Pins Copy and Undo names in Library dialogs.
- test/parity_ui/test_one_help_window.py (20 hits). Help window checks.
- test/parity_ui/test_edit_unplugged.py (9 hits), test_help_list.py (4), test_history_clear.py (2).
- test/golden_files/*: library_backend_expected.json (517), library_history_expected.json (500), parity_helpers_expected.json (460), history_describe.json (44, includes "Restoring puts back the Device Library's list and its saved setups together" and the "Device Library" title). Golden files pin the strings and need regenerating after the wording change. make_library_*_expected.py generators: make_library_backend_expected.py (30), make_library_copy_expected.py (27, uses the "autosaves" key), make_library_history_expected.py (40), make_library_store_expected.py (14, line 323 "Restore to This Stick").
- test/golden_files/stores/make_samples.py (20) and stores/samples/library/*.json (sample data, names include "saved setup").
- test/behaviour/README.md:41 and test/behaviour/harness.py (3). Behaviour harness mentions the Device Library saving modules.

### Rust (native/crates/**)
- 65 files, 602 hits in total for the terms above. Largest groups:
  - native/crates/core/src/library.rs (147), library_copy.rs (141), library_build.rs (19) and library_build/tests.rs (28), library_swap.rs (21).
  - native/crates/ui/src/device_library_window.rs (36), device_map/delete.rs (22) and device_map/delete/tests.rs (11).
  - native/crates/app/src/library_store/tests.rs (12), library_wiring/tests.rs (9), modules_world/tests.rs (8).
  - native/crates/ui/src/layout_qml_tests.rs (5) pins QML layout text.
  - native/crates/ui/src/gg4g_qml_tests.rs (1), imported_setup_qml_tests.rs (1) pin QML text.
  - native/crates/core/tests/history_golden.rs and device_references_golden.rs: golden text.
- Full per-file list (hit counts): see the terminal output of the Rust search; not expanded here.

## 2. User-visible strings

### QML (qml/*.qml), counts of matching lines
- qml/WindowDeviceLibrary.qml (63): main Library window; holds the Restore / Save / Autosave text and the Autosaves chip.
- qml/DialogLibraryCopy.qml (3): line 413 "...The program keeps an autosave of them first..."; line 26 and 54 are comments.
- qml/DialogLibraryRestore.qml (3): line 9 is a comment with "Restore to This Stick"; line 28 comment; line 95 user text "The program keeps an autosave of the stick first, and Edit › Undo puts everything back." (dialog becomes a side-pane page).
- qml/DialogLibrarySettings.qml (3): line 10 and 12 comments; line 72 label "autosaves per stick".
- qml/DialogLibraryTidy.qml (5): line 10-11 comments; line 54 label "Autosaves older than".
- qml/DialogLibraryOutput.qml (1): line 284 user text.
- qml/DialogLibrarySwap.qml (1): line 238 user text.
- qml/DialogImportedSetup.qml (1): line 93 user text "...keeps an autosave in the Device Library first."
- qml/DialogConfigureModule.qml (1): line 844 user text with "Autosave: module file deleted".
- qml/Main.qml (2), qml/StatusPage.qml (4), qml/main_commands.js (2): menu/command text.
- Dialog files in scope (6): qml/DialogLibrarySettings.qml, DialogLibraryOutput.qml, DialogLibrarySwap.qml, DialogLibraryTidy.qml, DialogLibraryCopy.qml, DialogLibraryRestore.qml. No DialogLibrarySave*.qml file exists; the Save dialog is inside WindowDeviceLibrary.qml.
- objectName librarySaveDialog: not found in qml/ or test/ (search returned no matches).

### Help (qml/help/*.js)
- qml/help/device_library.js (154): the whole Device Library chapter. Key lines: 33 "Saved setups", 34 "autosaves", 38 "saved setup", 40 links to ids device-library-saved-setups and device-library-autosaves, 175 and 241 chapter ids, 222 "device-library-save", 276 "device-library-keep-autosave".
- qml/help/home_devices.js (11), tools.js (2), getting_started.js (1), logical_device.js (1), osc.js (1).
- qml/help/device_bindings_actions.js:87 mentions "the Device Library".

## 3. Help topics about the Device Library (qml/help/device_library.js)
Chapter id: device-library. Topic ids (line): device-library-about (16), device-library-open (41), device-library-window (58), device-library-menus (101), device-library-devices (132), device-library-built-in (156), device-library-saved-setups (175), device-library-rename (205), device-library-save (222), device-library-autosaves (241), device-library-autosave-limit (262), device-library-keep-autosave (276), device-library-delete-device (291), device-library-copy (309), device-library-restore (339), device-library-swap (361), device-library-output (380), device-library-profiles (398), device-library-busy (412), device-library-undo (428), device-library-history (453), device-library-search (470), device-library-filters (493), device-library-select (506), device-library-export (526), device-library-import (541), device-library-share-which (563), device-library-settings (577), device-library-tidy (591), device-library-delete (609), device-library-twins (643), device-library-qa-new-stick (654), device-library-qa-share (664), device-library-qa-cant-copy (674), device-library-qa-where (682), device-library-qa-go-back (692), device-library-qa-grayed (702).
Images: no image file references (.png/.jpg) were found in device_library.js. Image handling not checked further.

## 4. Living documents
- claude/glossary.md: lines 118, 141, 172, 176, 190, 241, 242, 249, 257 (device library and setup terms, one line each); lines 303-308 define Device Library, Saved setup, Autosave, Remove from Library…, Restore to This Stick…, Keep This Autosave, Device Library Guide. Lines 303-308 are the core rows to rename.
- claude/writing-guide.md: 2 lines: 189 and 196 (sample wording for the Device Library).
- claude/program-map/*.md: 388 hits in 13 files. Counts: 01-app-shell 36, 02-devices-input 16, 03-modules 51, 04-profile-modes 16, 05-actions-editors 3, 06-runtime-outputs 1, 07-device-mapping-editor 17, 08-history-pack-automap 44, 09-osc-sound-misc 9, 10-device-library 139, 13-control-api 1, 14-native 48, README 7. The statement numbers (S-numbers) in 10-device-library.md are not yet listed; the lines with the terms are in the file (hit lines start near 17 and run past 193).
- README.md: 1 hit (line not yet read out).
- AGENTS.md: 0 hits.
- claude/README.md: 0 hits.
- claude/todo.md: 1 hit.
- release-notes/DRAFT-next.md: 0 hits.

Left out (not yet expanded): Rust test-name lists, golden_files per-test lists, parity_ui per-test names, program-map S-numbers.

Start 04:18, end 04:19 (clock as read by `date +%H:%M`).
