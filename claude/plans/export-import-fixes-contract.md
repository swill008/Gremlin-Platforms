# Export / Import Device fixes: contract for the agents (2026-12-17)
User, 2026-12-17: "Approved as recommended" (answers 1a, 2a, 3a, and start the fixes). Numbers are those of claude/audits/2026-12-17-export-import-check/REPORT.md; detail in audit-A1..A6.md there. All 37 failures and 17 gripes are in scope. Window LAYOUT changes (7, 36, 37) wait for the user's OK of the pictures.

## Decisions (D-XI-FIXES; spec 08 S117 on, written by agent X7)
1. (1a) A file that can't be opened: "<file name>: <reason> Nothing is open." with the core's own plain reason (newer program, too big, empty, not a device file, can't be read).
2. (2a) While a profile runs, Import and Restore Import are grey with the tooltip "Stop the profile to import."; the note says only "The profile is running." Nothing at all is written (no autosave, no History entry) if an import is refused.
3. (3a) Export refuses BEFORE writing when the content is over the limit: "This device is too big for one file: 72 MB, and the most is 64 MB. Nothing was written." The old file is never replaced by one that can't be read back: the new file is read back as the temporary file, then renamed.
4. The stick's own id: an action that names the exported stick names the target after the import. Another stick stays, and is said: "Uses another device: <name or id>."
5. A vJoy or Xbox pad an output is moved to: every action follows (Macro steps and Conditions too). Export's output modules come from every vJoy or pad an action names. Two outputs onto the same vJoy are refused with a message.
6. Logical Device and OSC inputs named by any action are in the file, listed in the question, and made by the same tick ("Create the missing Logical Device inputs" stays as it is; OSC inputs are listed as "Will be added to OSC: ...").
7. Send OSC targets travel: `oscTargets` in wires.json ({id, name, host, port}). On import: same id, else same name, else the target is added to OSC and said.
8. Unfinished actions are left out of the file and SAID after Export ("Left out: 2 unfinished actions (Play Sound on Button 3, ...)"). An input none of whose actions is written is left out too, so an import never replaces a working wire with an empty one.
9. Images: every image the module names travels; one outside the device's folder is copied into the file as `pictures/<name>` (a free name) and the reference in the file points to it. One that can't be read is said after Export.
10. Keyboard: `claim.keys` and `claim.keysChosen` are part of Checked controls (listed by key name, added to the ones here).
11. Calibration of an axis that isn't chosen: left out and said, like names.
12. A live vJoy is always "vJoy N" (from its number) for module files, lists and cards; the row "vJoy Device" is gone.
13. The open profile has an identity number made at new/load and kept by Save and Save As; Restore Import uses it, never the path.
14. Nothing is told (notices, held layouts) while the profile is lent: it is told right after, on the same thread. A second lend on the same thread logs an error and panics instead of waiting.
15. Export file names: ".gmap" is added to the name as typed ("Throttle v2.1.gmap"), never in place of what follows a dot; if adding it names an existing file the Save dialog didn't ask about, ask first.
16. Wires sentences are worked out on the importing PC from the actions after the moves; stored lines are only a fallback. The list names actions that start a program, play a sound or load a profile: "Runs a program: <path>", "Plays a sound: <path> (not on this PC)", "Loads a profile: <path> (not on this PC)"; Change Mode to a mode that isn't here: said.
17. "Import Ignored" compares documents, not text, and reads "Importing \"<file>\" would change nothing on <device>. Nothing was changed."

## Data shapes
- core `pack_refs::{PackRef, RefMoves, refs_of, rewrite}` (stub in the base commit; X2 fills it in; X3, X5 only call it).
- wires.json new keys: `oscTargets` [ {id,name,host,port} ].
- Preview (JSON) new keys, X3 writes, X5 shows: `refused` (text; "" when the import can be done: same device as new, stick onto vJoy or back, two outputs on one vJoy, no name), `missingOsc` [label], `oscTargets` [name] (to be added), `otherDevices` [name or id], `brings` [sentence], `wrongModes` [name].
- Export result JSON new key: `leftOut` [sentence]. Export info JSON: `noProfile` bool; size = everything that will be written with the ticked modes: `sizeText` is asked again when ticks change.
- Import result JSON new key: `partial` bool (files written, wires not).
- `PackStore::ensure_device_dir` keeps its signature; the folder it made is found by looking before and after (X1).

## Owners (nobody else edits these files; need a change elsewhere: write it in your report)
| Agent | Files |
|---|---|
| X1 | core `device_pack.rs`: merge_module, skeleton, module_matches, changes_nothing, write_*, picture*, put_back, apply_zip*, item ids for keys; `device_pack/new_device.rs`, `device_pack/undo.rs`; core `module_store.rs` (a deleted module file is told like a replaced one) |
| X2 | core `pack_refs.rs`; core `device_pack.rs`: missing_logical, missing_osc, resolve_osc_inputs, plan_wires, action_id_moves, match_modes, ensure_modes, apply_wires, retarget_vjoy, vjoy_moves, put_inputs_back, struct Plan |
| X3 | core `device_zip.rs`, `device_zip/`, `stores.rs` (pack parts), `device_pack/export.rs`, `device_pack/describe.rs`, `library_build.rs`, `module_pictures.rs` |
| X4 | app `profile_host.rs`, `pack_owners.rs`, `search_health.rs` (notice part), `library_store.rs` + folder, `library_wiring.rs`, `osc_*`, core `notices/hub.rs`, `held_layouts.rs`, `osc_files.rs`, `osc_device*.rs`; the real-owner guard tests in app |
| X5 | `qml/DialogDevicePack.qml`, `qml/RunningNote.qml`, the openers in `StatusPage.qml`; ui `device_pack_window.rs` + folder, `device_pack_model.rs`, `backends/device_pack.rs` |
| X6 | NEW tests only: `test/parity_ui/test_device_pack_window.py` (the outdated marks), new ui QML tests `ui/src/export_import_fix_tests.rs` |
| X7 | claude/program-map (08, 01, 03, 04, 09, README), glossary, decisions.md, Help text, release-notes/DRAFT-next.md |
New tests go in a NEW file per agent (`.../xi_fix_x1_tests.rs` and so on), so merges don't meet.

## Second part (user, 2026-12-17: "Approved as recommended": 1a, 2a, 3a; "we need to do them in batches")
18. Change vJoy Output moves every action that names the vJoy (Map to vJoy, Macro steps, Conditions) through `pack_refs::rewrite`; user scripts keep the warning. Changes 10 S30 and S31.
19. A control on the file's map that the target stick doesn't have stays on the map (no wire).
20. Search and the recovery copy still wait while an import writes (accepted).
21. The yellow note of History and the Auto Mapping Tool reads only "The profile is running." (04 S49).
22. A file that can't be opened keeps Restore Import for the import before it (08 S82 changed).
23. A long import report leaves the list its room.
24. Response Times records a freeze also when it never ends.
