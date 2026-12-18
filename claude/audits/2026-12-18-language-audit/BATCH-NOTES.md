# Batch build notes for the language rewrite (lead, 2026-12-18)

Merged 2026-12-18 09:36 into lang/batch (E:\RustBuild\wt\lang-batch), no conflicts. Branches (all cut from dec0e285a):
lang/qml1 5d131b0ae · lang/qml2 58fd27333 · lang/ui f5a34e6d8 · lang/core 2c4029e0b
· lang/rest d5c94a5dc · lang/help1 22e17692f · worktree-agent-a752593be66fb0985 a42bf738f (help2)
· lang/help3 009c98143 · lang/news 274a510f7 · lang/docs 27fde37a2

## Frozen references (D-WRITING-GUIDE 2, user 2026-12-18)
Change the same reader-facing strings in the frozen Python copies
(`native/crates/ui/src/**/testdata/frozen_*.py`, `test/unit/frozen_backend.py`,
`test/unit/frozen_input_identifier.py`; text only), regenerate the stored
answers with the `gen_*.py` / `make_*.py` generators, and update the Python
unit tests of the frozen code that pin old text (test_ssm_scan.py,
test_osc_pattern.py, test_trace_hidhide.py, test_ctl_client.py, …).
Then reapply the RS-UI rows held back for goldens: row 5 (export_failure
lead in device_map/hardware.rs), rows 55-57 (group-name errors, three copies:
osc_layout.rs, hardware_layout.rs, keyboard_layout.rs), row 13 fallbacks.

## Consistency pass (the same message in two places must read the same)
- "would change nothing on" — QML changed; core describe.rs still old.
- "The file wasn't saved: it couldn't be written…" / "Not written. It is
  still only on this screen." — QML fallbacks changed; Rust copies and tests
  (module_file_io, main_window backend, osc_monitor_window) old.
- "Automatically Start" — QML changed; ui options_window/layout.rs,
  app options_host.rs, hidhide_setup.rs old.
- OSC address errors — actions validity.rs/send_osc.rs new; core osc.rs:537-538
  and app script_osc/tests.rs:167 old.
- Macro "kept as it was, does nothing" — actions new; ui macro_tag.rs:427-431,
  ui action_editors/macro/tests.rs, core rules/tests.rs:315,325 old.
- OscPage.qml (QML-2 file) "Its inputs stay, in Ungrouped", "It goes from this
  input", "action editor… not saved" — match QML-1's new wording.
- QML-2 list: osc_feedback_window.rs VARIABLE_NOTE; core osc_device_model.rs
  deadzone errors and "already in the list"; ui device_map/delete.rs "Stop the
  profile first…" / "The device was not deleted"; app options_host.rs "Voice
  settings are in…"; installer "own number of axes" (test_installer_drivers.py).
- Help quotes of on-screen text (osc.js "Could not start OSC listener",
  "Could not bind OSC"; getting_started.js; options_profile.js; tools.js) —
  match the new Rust wording.
- Glossary rows 46 (Steam), 55 (macro text), 51 (Input Tester restart
  message), second-copy box wording — match the screen.
- Program map quotes: QML-2 and Rust agents didn't check claude/program-map/.

## Lead fixes
- Help links to the moved Tag explanation: qml/help/device_library.js:465 and tools.js:676 point at getting-started-menus; repoint to getting-started-search-boxes.
- Sensitivity window Help topic: W-HELP1 cut the chart-size, scrollbar, window-size and "reads back what it wrote" bullets. Facts never change: restore them, reworded to the guide (unless the user approves the cut).
- HELP-1 row 92: "doesn't drop your changes" vs "keeps your changes" — check the code, word it to the fact.
- Remaining Help sentences over 25 words (Appearance table cells, Sensitivity/Response Curve/Keyboard bullets, Device Mapping Editor lists): fix what the guard test flags.
- core device_pack/describe.rs:1241 section label "Wires" → "Actions" (decision 1a; matches the window's "Actions in these modes").
- Damaged-module messages (core export.rs:202, device_zip.rs:1765, module_file_io.rs:465): "Choose Start Fresh on the device's card first (the damaged file is kept)." → guide wording, all three the same.
- "Export failed. X could not be written to…" shared by core, ui, os_win: one wording for all (with RS-UI row 5).
- RS-CORE rows 27, 54, 76, 79: left by W-CORE (27 needs glossary row 324 text; 54 fact unclear; 76 unconfirmed; 79 duplicate) — check and settle.
- New text 8 (Search window "Nothing matches. Try other words, or change
  Look in.") — qml/DialogSearch.qml / SearchBox, Search window only.
- New text 11 (Run Command program box hint "Choose the program to run.").
- New text 6 dropped (the live log file is created at start, not on the first
  line; the screen keeps "No file yet").
- Row 50 log line repeats: "The program couldn't start: The program couldn't
  start." (app shell/startup) — fix.
- Help OSC Server topic: restore "the window opens tall enough to show the
  whole Server tab" (W-HELP2 row 146 dropped a fact).
- One-word buttons and labels in QML files 91-181: read and fix by the guide.
- HELP-3 rows 19 and 134 (Appearance/Calibration glosses; tray mouse
  sentence): check against code, then word.
- cargo fmt, clippy (strict and plain), all suites; guard test from the
  writing guide section 8 (after all text is in).

## Small details decided by the lead (report to the user)
- "claim" stays in What's New only where the screen shows it ("(not claimed)").
- The "Activate" ban covers starting the profile only; "Activate between/on"
  labels stay.
- "How do I…?" titles stay in Common questions; Related topics stay.
- Bold markers: QML and Rust strings are plain text, so on-screen names are
  not starred there (Help keeps <b>).
