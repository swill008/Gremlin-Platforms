# A6: spec against code, Help, and tests (Export / Import Device, 2.0.3)
Agent A6, 2026-12-17, started 10:51, ended about 11:05. Read only: no program run, no test run, nothing changed except this file. Code read: `qml/DialogDevicePack.qml`, `qml/RunningNote.qml`, `ui/src/device_pack_window.rs` (+ `paths.rs`), `ui/src/backends/device_pack.rs`, `app/src/pack_owners.rs`, `app/src/library_store.rs`, `app/src/library_wiring.rs`, `core/src/device_pack.rs` + `describe.rs`, `export.rs`, `new_device.rs`, `undo.rs`, `core/src/osc_files.rs`, `app/src/profile_host.rs`, `app/src/search_health.rs`. Spec: `08-history-pack-automap.md` sections 8 to 12, `04-profile-modes.md` S49. Help: `qml/help/home_devices.js`, `device_library.js`. Tests: names and set-ups of `core/src/device_pack/tests.rs`, `export_tests.rs`, `app/src/pack_owners/tests.rs`, `ui/src/device_pack_window/tests.rs`, `test/parity_ui/test_device_pack_window.py` + `pack_helpers.py` + `j3_pending.py`.

Legend for the table: BUILT = built as the statement says (read in code); DIFFERS = built, but not as said; CONTRA = contradicts another statement; ? = can't be told from code.

## 1. New findings (worst first)

**A6-1 FAILURE, CONFIRMED. An import makes a Device Library autosave and a History entry before it knows the import can happen.**
- `device_pack_window.rs:729` (`import_inner`) calls `autosave_before_pack` (-> `PackOs::autosave`, `library_wiring.rs`) and only then `apply_zip` (`:733`). Every refusal that `apply_zip` makes afterwards (`device_pack.rs:3279-3307`: a vJoy file onto a stick, newer file, no device name, nothing ticked; `:3354` damaged module file) and the silent refusal during a Run (`:3332-3335`) leave the autosave "Autosave: before Import Device X" behind.
- The user sees: a Run is going, they click Replace, nothing happens and nothing is said (known fault 9), but the Library now holds a new autosave and History a new entry for it. Repeated clicks make one each time. Same for the known "asks first, refuses after" cases.
- Spec: no statement says an autosave is made for an import that does not happen; Help (`device_library.js:252`) says "Before an import onto the stick".
- Smallest fix: refuse first (a check function that `apply_zip` and the window both call), autosave second; or delete the autosave when the import fails.
- Why the tests miss it: the `Rig` in `pack_owners/tests.rs:30-46` makes `autosave` return "" and records nothing; no test asserts "refused import leaves no autosave".

**A6-2 FAILURE, CONFIRMED (function) / PLAUSIBLE (Qt side). A dotted file name loses what follows the dot.**
- `paths.rs:106` `with_suffix` replaces the suffix like Python's `Path.with_suffix`. `pack_dest` (`device_pack_window.rs:593-595`) calls it when the suffix is not `.gmap`. A name typed as `T.16000M left` has the "suffix" `.16000M left` and is saved as `T.gmap`. Qt's `defaultSuffix` (`DialogDevicePack.qml:658`) is only expected to add `.gmap` to a name with no suffix; whether it treats `.16000M left` as a suffix is the part that needs a live check.
- Spec S57 says "a name without .gmap gets .gmap" (reads as added, not replaced). Help `home_devices.js:551` says "added".
- Fix: append `.gmap` instead of replacing when the suffix is not `.gmap`.
- Tests: `device_pack_window/tests.rs::path_words_match_python` pins the Python behaviour on purpose (golden of Python's output), so it passes the fault.

**A6-3 FAILURE, CONFIRMED. An import that could not write its wires is reported as a success, and the window never warns that no profile is open.**
- `apply_wires` (`device_pack.rs:2112-2132`) answers only a note ("The wires were not written. No profile is open." / "This name has no device id.", or `not_written(..)` after a rollback) with `wires_undo = None`. `apply_zip_steps` (`:3542-3553`) still returns `ok: true` when any file was written. The QML says `say(report, !info.ok)`, so the line is not red and the failure sentence is in the middle of the report.
- `preview_import` already returns `profileOpen` (`describe.rs:1373`) and `deviceKnown`, but `DialogDevicePack.qml` never reads them (grep: no `profileOpen` in any QML). The warning lists "The wires and actions of X in Mode: 0 here, 12 from the file." and then nothing is written.
- Spec: S64 (warning lists wire counts here and in the file) and S79 ("say so"): says so, but as a success.
- Fix: mark the result partial (amber or red) when a ticked piece was not written; put "No profile is open: the wires will not be written" in the warning.
- Tests: `wires_without_a_profile_are_reported_not_written` (`tests.rs:1044`) pins the note, not the colour or the warning.

**A6-4 FAILURE (PLAUSIBLE for the rollback, CONFIRMED for the silence). Missing OSC rows are created without a question and are not taken back when the import fails later.**
- `apply_wires` `:2179-2196` calls `world.osc_create(row)` for every `plan.missing_osc` row, with no tick (the Logical Device has a "Create" tick, `DialogDevicePack.qml:721`), and `preview_import` does not list them (`describe.rs:1374-1384`: only `missingLogical`). S72a says an id OSC's file doesn't have "is flagged as missing, never re-pointed". Built: created. Spec/code differ (or the word "flagged" means something else: ?).
- On a later failure (`:2211-2216` modes, `:2241-2250` `add_inputs`) only `created_logical` is removed; `created_osc` is not (S79: "undo everything it did"). `osc_save` is called only on success (`:2285`), so what stays is in OSC's memory until another OSC save writes it. The real owner's rows (`library_wiring.rs:166-195`, `osc.with_rows`) are not touched by any pack test (`FakeWorld::osc_create` returns `None`, `tests.rs:334`, `:2145`).
- Fix: list "Add to OSC: ..." in the warning (and a tick, like the Logical Device), and remove `created_osc` on every failure path.

**A6-5 GRIPE, CONFIRMED. Export with no profile open writes a file with no wires and says nothing.**
- `pack_mode_inputs` returns `None` with no profile (`export.rs:102-106`), so `modes` is `[]`; the QML shows the "Wires in these modes" row only when `exportModes.length > 0` (`DialogDevicePack.qml:871`). `plan_pack` writes `{"modes":[],...}` (`export.rs:271`). "Wrote X.gmap (about 1 MB)" follows. The user cannot tell "this device has no wires" from "no profile is open".
- Fix: a line under the device name: "No profile is open, so no wires will be in the file." (S53 covers modes only.)

**A6-6 GRIPE, CONFIRMED. Twin sticks get the same default file name.**
- `DialogDevicePack.qml` never calls `setDeviceGuid` (grep: only the Module Setup and Device Mapping Editor windows do), so `defaultExportUrl` calls `shown_name_of(name, "")` (`device_pack_window.rs:458`); both "VKBsim Gladiator EVO" and "(2)" suggest `VKBsim Gladiator EVO.gmap`. The map lists this as AU-64 (open, part, `08` section 10). Still open at 2.0.3. A user taking the default overwrites the first twin's file.

**A6-7 GRIPE, CONFIRMED. Stale wording under "As a new device".**
- `DialogDevicePack.qml:996-1002`: "Windows name in the file. The device you choose below is the one that is written." is shown for both targets (`visible: importName.length > 0`); under "As a new device" there is no device to choose below, only a name box.

**A6-8 GRIPE, CONFIRMED. A failed output module write is a note, not a refusal.**
- `device_pack.rs:3507-3515`: an output module whose file or pictures can't be written is put back and noted, but the import goes on, the wires that send to it are still imported, and the result is `ok: true`. S76 reads "When a module file or picture can't be written, what was written for it should be put back and nothing replaced". The input module's failure does refuse (`:3392`). Test `an_output_that_cannot_be_written_is_reported_and_the_rest_stays` (`tests.rs:1256`) pins the current behaviour. Needs a decision: DIFFERS or intended.

**A6-9 GRIPE, PLAUSIBLE. A calibration whose axis is not claimed is dropped without a word.**
- `merge_module` `:2588-2590`: `if !axes.contains(&number) { continue; }`, with no note, unlike the curve that can't be used (`:2597`) or the names (`:2573`). Settle by importing a file with Calibration ticked but Checked controls unticked onto a device that does not claim that axis.

**A6-10 GRIPE, PLAUSIBLE. Held exports leak.**
- `export_pack_async` (`device_pack_window.rs:641-651`) holds the plan (`RustPackBackend::hold`, `backends/device_pack.rs:152`) before `pack_dest` can refuse the name; the refusal returns without `take`. Same when `start_export` fails (`:659-666`). `export_pack` (sync) holds a whole built `.gmap` (`Held::Built(Vec<u8>)`). Small, but the map never empties until the window's backend ends (the backend is one per program).

**A6-11 GRIPE, CONFIRMED. Raw exception text can reach the window.**
- `import_pack` (`device_pack_window.rs:691-697`) puts `({why})` into "This file can't be read (...)." for every error `import_inner` raises: "(os error 32)" (known) but also `default_selection`'s Python-style texts "'id'", "'dict' object has no attribute 'get'". S79a: "never the parser's ... the exact cause goes to the log". The log line is there; the window text should not hold `why`.

## 2. The ten known faults: exact cause, reach, second place

1. **FREEZE (OSC.gmap).** Cause confirmed by reading. `ProfileHost::lend` (`profile_host.rs:501-509`) takes `lock(&self.slots)`, a plain lock. `profile_devices` has a thread-local way round (`:514-523`), `with_open` has none. `follow_osc` (`search_health.rs:668-681`) subscribes `OscDeviceModified` and `OscDeviceReloaded` with `Delivery::Auto` and calls `profile.with_open(refresh_osc_items)`. `OscFiles::reloaded` (`osc_files.rs:1170-1189`) sends both, and `say()` (`:859`) sends `OscDeviceModified` too. So any sender of these two topics on a thread that already holds `with_open` hangs.
   Wider reach (PLAUSIBLE; settle with a hub that delivers synchronously in a test): every pack path that touches OSC inside `with_profile`: `apply_zip` writes OSC's file (`osc_save`, `device_pack.rs:2285`), `osc_create` (`:2181`), and Restore Import's `osc_delete` + `osc_save` (`undo.rs:288-311`, called under `with_open` in `backends/device_pack.rs:359-363`). Also `announce(Changed::Undone{osc})` is after the lock is dropped, which is right. So Restore Import of an import that made OSC rows is a second place. The Device Library's Restore and History Restore are the other writers named in the README.
2. **STALE MODES.** `refreshExport` runs only from `onCurrentIndexChanged`, `openFor`, the tab change and `reloadDevices` (`DialogDevicePack.qml:188, 788-791, 812`). `exportOptions` sends the stale tick list as `modes`; `plan_pack` filters by those names against the *now open* profile (`export.rs:269-270`) and writes "Wrote ...". Two more effects: `exportTicks` also survives a *Run edit* or a later Save As (same list, wrong counts); and the device list (`reloadDevices`) is only read at open and after an import.
3. **vJoy FROM A HOME CARD.** Cause: `known_devices` touches every live device by its Windows name (`library_store.rs:426-428`); `is_output_name("vJoy Device")` is false (`:371`), so the live vJoy becomes a row named "vJoy Device" keyed by its id with `has_file` false. `rowFor` (QML `:530-540`) matches the card's id to that row. The fixture in `library_store/tests.rs:68-70` has this exact live vJoy; the Rig's golden compares with what Python answered, so the fault is pinned as correct.
4. **KEYBOARD KEYS.** Exact cause: `checked_ids` (`device_pack.rs:827-834`) reads only buttons, axes and hats; `item_ids` (`:1137`) makes no row for keys; `merge_module` creates an empty `claim.keys` (`:2466-2470`) and never copies the file's; yet the friendly names `key:<id>` are copied whenever "Names" is ticked (`:2567-2572`), whether or not their keys are claimed. So a keyboard file lands with names for keys that are not claimed. Also `changes_nothing` and the preview don't see keys. Every module fixture in `tests.rs` has `"keys":[]`.
5. **NAME BOX EMPTY.** Exact cause: `describe.rs:942-959` `suggest_name` is "the one known device of this name, or ''" and the QML `openFile` uses it as-is (`DialogDevicePack.qml:598-600`), while `setTarget("new")` uses `packInfo.suggestedName || importName` (`:559`). Fix: the same fallback in `openFile` (and in `openFor`).
6. **REASONS LOST.** Exact cause: `openFile` `:578-585` throws away `info.error` (which holds S60/S110/S79a texts from `peekPackZip`'s `fail(error)`, `device_pack_window.rs:580-583`) and writes "<name> can't be read. Nothing is open." This follows S115 literally; the contradiction is in the spec (section 3).
7. **MANY MODES.** `Flow` of check boxes in a `ColumnLayout` with no `ScrollView` (`DialogDevicePack.qml:875-895`); the Export button sits below in the same column; there is no scroll area on the Export page at all.
8. **IMPORT IGNORED RARELY SHOWN.** Exact cause: `module_matches` (`device_pack.rs:3090`) compares the file's bytes with `module_text(&merged)`, a re-serialisation. Anything the Device Mapping Editor or Module Setup wrote differently (key order, number formats, the capitalisation of ids, spaces) counts as a change. `merge_module` also always sets `kind`, `device`, `direction`, and, when the device has an id, `boundName` and `boundGuidLocal` (`:2446-2460`), and `base.insert("calibration", ...)` even when nothing is ticked there (`:2603`): a file that never had those keys is always "changed" the first time. The two tests that say "twice" (`tests.rs:2612`, `:2785`) import the file the import itself wrote, so the text is equal by construction. Fix: compare parsed documents (`Value` equality), not bytes, and set `boundName` / `boundGuidLocal` only when they differ.
9. **DURING A RUN.** Exact chain: the question is asked because `preview_import` knows nothing about the lock (`describe.rs:1217-1415`; `changes_nothing` never calls `refuse_edit`); `apply_zip` returns `ApplyOutcome::default()` (`device_pack.rs:3334`); `applied()` (`backends/device_pack.rs:179-181`) turns an empty error into `silent`; QML returns at `if (info.silent) return` (`:385`). Restore Import the same (`undo.rs:200-204`, QML `:412`). Spec 04 S49 asks for "no new message text", so the silence is built as approved; the wrong part is the note and the question (see 04 S49 and A6-1). Second place: the note text is the default "Changes here take effect the next time it starts." in all three windows that S100 names: `DialogDevicePack.qml:775`, `DialogAutoMappingTool.qml:64`, `DialogHistory.qml:396` (`RunningNote.qml:34`). Only `DialogManageModes.qml:126` uses `onlyRunning`. The Auto Mapping Tool and History Restore are locked too (`auto_mapping.rs:298`), so the same sentence is false there.
10. **SAVE AS then Restore Import.** Cause: the token is `profile_path()` (`pack_owners.rs:115-119`), `undo_import` compares `last.profile_token == *token` (`undo.rs:245`). Save As changes the path, so the same open profile reads as "another profile is open now". Reach (PLAUSIBLE): the first Save of a new unsaved profile (token "" to a path); and the opposite: opening the same file again gives the same token for a different in-memory model, and `put_input(snapshot)` writes the old inputs over whatever the reloaded copy holds. The test `the_wires_are_not_put_back_into_another_profile` (`tests.rs:2076`) uses made-up tokens.

Smaller points, causes: "ask first, refuse after" for same-device-as-new = `preview_new` (`new_device.rs:283-309`) never calls `existing_device_folder`; `import_device` refuses later (`:144-157`). "An output moved to vJoy 4 listed as vJoy 2": `titles` (`describe.rs:1174-1212`) reads the file's section titles. "File size leaves out output modules and wires": `peek_pack_device_by_id` sums the module file and its pictures only (`device_pack_window.rs:528-548`), the label says "File size: about X". "Put it on falls back to (the name typed below)": `reloadDevices()` clears `_deviceModel` after every import (`DialogDevicePack.qml:129`), which resets `_importDevice.currentIndex`; only `_exportDevice` is restored by key.

## 3. Spec: statement by statement
(The `[test: none (Python test removed at the J3 gate; Rust tests cover it)]` marks are the same text on almost every statement; where the marks hide a hole this is said.)

| Statement | Result | Where / note |
|---|---|---|
| S49 one `.gmap`, wires, outputs, pictures | BUILT | `export.rs`, `device_zip::build_gmap`; keys of a keyboard file are carried by Export, dropped by Import (fault 4) |
| S49a one window; card menus open it set to the device and tab | BUILT; DIFFERS for a vJoy card (fault 3) | `openFor` `:608-630` |
| S51 no module file: "This device has no module file yet." | BUILT | `export.rs:80, 146`; the vJoy card row (fault 3) |
| S53 modes with actions, all ticked | BUILT; DIFFERS when no profile (A6-5), stale list (fault 2) | `pack_mode_inputs` |
| S54 Made by, Note | BUILT | `export.rs:286-287`, label `device_pack.rs:1037-1043` |
| S55 format, version, date, parents, modes | BUILT | `device_zip.rs:1460-1493` |
| S56 no bound id/name | BUILT on export (`device_zip.rs:1416-1417, 1509`); the import writes them on the target (`:2457`) as meant |
| S57 not inside modules; .gmap added; filter | DIFFERS: suffix replaced (A6-2) | `device_pack_window.rs:587-600` |
| S58 Show Folder | ? only the call is visible; the folder URL is `dest.parent()` (`export.rs:356`) |
| S59 sections, ticks | BUILT (`describe.rs:744-746`: Map view and Print area default off); keys have no row (fault 4) |
| S59a default target | BUILT; Name box empty for "new" (fault 5) |
| S59b new device: folder, "(2)", one step, plain Import button, no autosave | BUILT, DIFFERS in order: the refusal for a device that has a folder comes after the question (`new_device.rs:144-157`); wires in a Run: see CONTRA below |
| S59c onto an existing device | BUILT | |
| S60 newer file refused | BUILT (`device_pack.rs:1112-1129`) but its text never reaches the window (fault 6) |
| S61 drivers when opened and in the warning | BUILT | `packDrivers` label, `p.drivers` |
| S62 device row suggests the file's name | BUILT | `suggest_name`; only when exactly one device has that name |
| S63 stick/vJoy refusal | BUILT, after the question (`:3298-3304`) |
| S64 red warning with all listed things | DIFFERS: no OSC rows (A6-4), no "no profile open" (A6-3); the rest BUILT (`warningText`) |
| S65 added to what is here | BUILT (`merge_module`) |
| S66 controls the device doesn't have are left out and said | BUILT only when the device is plugged in (`device_limits`); by design |
| S67 names for checked controls only; bad curve doesn't replace | BUILT; an unusable axis for calibration is silent (A6-9) |
| S68 mode replaces the device's wires there | BUILT (`apply_wires`) |
| S69 only the actions the imported inputs use | BUILT (`plan_wires` reach) |
| S70 moved output takes its wires | BUILT (`retarget_vjoy`) |
| S71 missing modes under their parent, else Default, said | BUILT (`ensure_modes`); note: Run, see CONTRA |
| S72 Logical inputs only when ticked, new permanent ids | BUILT |
| S72a OSC file carries inputs/settings; id missing is "flagged" | DIFFERS or ?: rows are created (A6-4) |
| S72b OSC targets/feedback | ? not read here (Library side); `OSC_KEYS` copy in `merge_module:2753` |
| S73 previous file kept in the device's folder, dated | BUILT (`write_module`, `unique_archive`) |
| S74 profile in memory only | BUILT (`apply_wires`: no save) |
| S75 appearance, backgrounds, Device image row | BUILT |
| S76 failed write puts back, nothing replaced, previous import undoable | DIFFERS for output modules (A6-8); BUILT for the input module |
| S77 nothing to import keeps Restore Import; compared "as the import works them out" | BUILT but the comparison is bytes (fault 8) |
| S78 damaged file refused, Start Fresh | BUILT (`:3354`); asked first |
| S79 wire import that fails partway undoes all and says so | BUILT for inputs, modes, Logical; DIFFERS for OSC rows (A6-4); reported ok (A6-3); no test in Rust for the partway failure |
| S79a "file" not "pack"; plain reasons | BUILT in core (`xml_error::plain_read_reason`), lost in the window (fault 6), raw `why` (A6-11) |
| S79b blank line between files part and wires part | BUILT (`:3533-3537`) |
| S80 Restore Import both targets | BUILT |
| S81 offered until an import changes something, another file, close | BUILT (`record`, `drop_import_undo`, QML `onClosing`) |
| S82 another file ends it | BUILT; `_importedUrl` exception: the same file again keeps it |
| S83 another profile: only files, said | BUILT, wrong token for Save As (fault 10) |
| S84 a file it can't put back is named | BUILT (`undo.rs:234-236`); the record is dropped at the first try (`self.last.take()`, `:219`), so the user cannot retry |
| S84a texts | BUILT (`warningText`, `newDeviceText`, `undo.rs:210`) |
| S85 Module Setup's Undo | ? not in this window; not read |
| S89 deleted device's `.gmap` can be imported | BUILT: same path |
| S100 note in the window | CONTRA/DIFFERS: see section 4 and fault 9 |
| S102 Esc and Enter don't close | BUILT (`:33-35`), live-confirmed |
| S106 opens on the first exportable device, damaged marked | BUILT (`reloadDevices`) |
| S106a one row per id, twins | BUILT for lists and imports; the default file name is by name (A6-6) |
| S107 background export, busy, one at a time | BUILT (`exportPackAsync`, `packExporting`) |
| S110 over 64 MB; bad `outputs/*.json` | BUILT in `DevicePack::read` (not read here; tests in `device_zip`); reason lost (fault 6) |
| S111 zip a folder, Save dialog, not in modules | BUILT, suffix (A6-2) |
| S112 "done" | BUILT |
| S113 every layer and picture carried | BUILT; `claim.keys` not (fault 4) |
| S115 empty list, Import off, message names the file | BUILT (`:578-586`) |
| S116 Import Ignored popup | BUILT (`:502-508`); text exact; rarely reached (fault 8) |

## 4. Contradictions inside the spec
1. **S100 body against its own note and 04 S49.** The body (08 S100) says "show a note that changes take effect the next time it starts"; the note added the same day says the windows keep only "The profile is running."; 04 S49 says the same. Section 12 has no row that settles it. The code follows the old body (`RunningNote.qml:34` default, three windows). Decision wins: fix the code; and delete the old sentence from S100.
2. **S59b / S71 / S80 notes against 04 S49.** The 08 notes (dated 2026-12-13, D-04-NO-MODE-EDITS-RUNNING) say an import that adds modes "is refused while a Run is going (stop the profile first)"; 04 S49 (later the same day, D-04-NO-PROFILE-EDITS-RUNNING) says the controls "do nothing, with no new message text" and the whole import "does nothing for any step that would change the profile". The code does the second, and the 08 text with "stop the profile first" has no matching message anywhere (grep: none). A refusal sentence is the user's real wish (README fault 9); the spec needs that decision, and 04 S49's "no new message text" would then have to give way for Export / Import Device.
3. **S115 against S60, S79a, S110 and Help.** S115 fixes the message as "<file> can't be read. Nothing is open." S60, S79a and S110 say the message gives the reason (newer program, too big, empty / not a device file). Help (`home_devices.js:584-589`) promises both. No statement says how to combine; one possible wording: "<file> can't be read: <reason>. Nothing is open."
4. **S115 against S79a's wording.** S79a says a file that can't be read "says it in plain words" ("The file is empty." and so on) and the window "says the reason"; S115 gives the one sentence for every cause. Same cause as above.
5. **S116 against S77.** S116 says the popup shows "whenever nothing ticked would change the device or the profile, whatever the file is called; it doesn't mean it is the same file", while the text says "is already on this device". S77 says "nothing ticked would change the device". For a file made for another device the sentence "<file> is already on this device" is wrong in the case S116 describes. Needs wording.
6. **S115 / S79a against S59b.** S59b says an import "as new" of the same id "can't be imported ... while it has a folder", but nothing says the question comes first. Fine by S59b; it is the gripe in the README.
7. **S81 (was "until the file is imported again", now "until an import changes something") against S84a's older text** is cleaned up in S84a; but S80's tail still reads fine. Not a real contradiction.
8. **S64 against S72a.** S64 lists what the warning shows and has no OSC; S72a says OSC ids missing are "flagged as missing". Built as "created" (A6-4).
9. **S106's `[code: ...]` pointer** names Python files (`store.py known_devices`, `ui/device_pack.py`, `DialogDevicePack.qml reloadDevices`); only the last still exists. And S75 carries `[test: to be renamed by T-SWEEP)]` (a broken bracket, never done). The map note at section 10 (last line) still says comments cite "08 S84b" and "S84c" which are S115 and S77/S116; `DialogDevicePack.qml:504` does cite "(08 S84c)".

## 5. Help
Topics: `home-devices-device-pack` (Share a device, `home_devices.js:531-554`) and `home-devices-device-pack-import` (`:555-601`); `device-library-share-which` (`device_library.js:549-553`); `device_bindings_actions.js:86`, `logical_device.js:84`, `osc.js:155` mention it.
- **H1 wrong, `home_devices.js:589`.** In the device-file topic the plain-words list reads "The file is empty.", "This isn't a profile file.", "This profile was made by a newer version of the program.", "This file can't be read.", "This isn't a device file." Two of five are the profile loader's words and are never shown for a device file (S79a gives three: empty, isn't a device file, can't be read; the newer-version text is "This file was made by a newer Gremlin-Platforms...").
- **H2 wrong, `:590`.** "A save that fails names the file and the reason, for example name.xml wasn't saved: the file is read-only." This is the profile save message, not an import message.
- **H3 not true today, `:587`, `:585`, `:584`.** "A file that can't be read shows the reason and names the file", "The message gives its size", "The message names that version": the window shows only "X can't be read. Nothing is open." (fault 6).
- **H4 overclaims, `:588`.** "If an import fails partway, everything it did is undone, and the message says so": an output module that fails is only put back (A6-8), OSC rows made are not removed (A6-4), the report is a success (A6-3).
- **H5 missing: the Run.** Nothing says an import that changes wires or modes does nothing while the profile runs, or that Restore Import is the same. (Matters once fault 9 is decided.)
- **H6 missing: "Save the profile to keep the wires" (S74).** The import warning says it; Help does not. Also missing: Import changes the profile in memory only; with no profile open the wires are not written.
- **H7 missing: As a new device is refused when the file's device already has a folder** (S59b): the "(2)" bullet at `:571` reads as if it always works. Add it to the refusal list at `:581-586`.
- **H8 missing: the output-module name box** ("Output name on this machine", in each Output section, `DialogDevicePack.qml:1182-1188`), the "Open All / Close All" buttons, the preview of images (row opens), the Made by / Note line on the Import tab (S54), the "File size: about" being an estimate of the module file and images only.
- **H9 out of date / unclear: `:572`** "If the file's device isn't here yet, As a new device is already selected" with no word that the name box then starts empty (fault 5).
- **H10 Export side `:538`** doesn't say the mode row is absent when no profile is open (A6-5), and doesn't say Keyboard keys are carried but not imported (fault 4).
- **H11 menu path.** "Tools › Device Setup › Export / Import Device" matches `main_commands.js:91`. Fine.
- Where it matches the code: Export steps, "(file damaged)", "Exporting…", Show Folder, Restore Import lines (`:591-596`), Import Ignored (`:597`), `Left out, because the mode isn't in the profile`.

## 6. Tests: what should have caught each, and why it did not

Levels in this repo: **core** (`core/src/device_pack/tests.rs`: `FakeStore`, `FakeWorld`, a `ProfileModel` read from XML, `FakeWorld::osc_create` returns `None`); **window rules** (`ui/src/device_pack_window/tests.rs`: a `FakeBackend` that answers from a Python golden, no owners); **app** (`app/src/pack_owners/tests.rs`: the real `RustPackBackend` and `LibraryStore` and a real `ProfileHost`, but `FakeOutside` with `NoWorld` (no Logical Device, no OSC), an `Os` that returns "" for the autosave, an empty open profile, and every answer compared with what Python answered: `pack_backend_expected.json`); **window** (`test/parity_ui/test_device_pack_window.py`, 17 tests through the control API).

**First finding: the window level does not guard anything today.** `test_device_pack_window.py:43` is `pytestmark = PACK_WINDOW`, from `j3_pending.py:36`: a strict `xfail` ("J3: window.open, the 'commands' call and Home's device cards are not built (TMP-81, TMP-83)"), added 2026-12-12. The map (`14-native.md`, CTL-WIN) says `window.open` etc. were built; Home's cards were wired after. Either the 17 tests now XPASS (strict: they would fail the run) or they are still excluded; I could not run them (read-only). Either way the only tests that drive the real window are not counting. They also use the Test Stick, a vJoy output and a Logical Device only; no OSC, no keyboard, no run, no second profile.

**Second finding: the app level compares with Python.** Anything Python did wrong (faults 3, 5, 6 as written in the QML of Python's time, 8, and the suffix of A6-2) is "right" in `pack_backend_expected.json`. A golden cannot catch a fault the original had.

Per statement (the strongest existing test; "none" = nothing found by name or content):

| Statement | Existing test | Hole |
|---|---|---|
| S49, S111 | `export_tests::plans_and_their_gmaps_match_python`, `assemble_gives_the_gmap_or_the_reason`; app golden | none for keys on Export-then-Import |
| S49a, S106 | parity `test_home_card_*` (xfail) | window level pending; vJoy card not tested (fault 3) |
| S51 | `export_tests::pack_devices_marks_damaged_files_and_labels` | the vJoy row |
| S53 | `export_tests::pack_modes_counts_the_modes_with_actions`; parity `test_export_lists_the_modes_...` | no profile, stale profile, 43 modes |
| S54-S56 | `export_tests` goldens | none for `boundName` after a Library round trip |
| S57 | `path_words_match_python` | pinned to Python's `with_suffix` (A6-2) |
| S58 | none | `show_folder` is a fake |
| S59, S59a | `run_new`, `peek_says_whether_the_device_has_a_folder`; parity `test_a_file_whose_device_has_no_folder_...` (xfail) | name box (fault 5) is asserted equal to `STICK` only where the device exists (`:333`) |
| S59b | `a_pack_imported_as_a_new_device_and_undone`, `..._whose_name_is_taken_gets_a_number`; parity `test_as_new_device_for_a_device_with_a_folder_is_refused` | the test accepts "question then refusal" (`:352-356`); nobody asserts "no question" |
| S60 | `a_newer_pack_label_is_refused` | not through the window (fault 6) |
| S61 | `driver_notes_use_the_output_modules_words` | the window label, no |
| S62, S106a | parity (xfail); app golden | twin default file name (A6-6) |
| S63 | `the_refusals_say_what_is_wrong` | asked-first order |
| S64 | `run_window` goldens (`tests.rs:1701-1729`) | OSC rows, `profileOpen` ignored (A6-3, A6-4) |
| S65-S72 | goldens (`golden_every_piece_onto_a_stick_with_a_file`, `golden_output_module_put_on_another_vjoy`), `a_ticked_mode_replaces_only_that_devices_wires`, `modes_are_made_under_their_parent_...`, `missing_logical_inputs_are_named_or_created` | OSC missing rows (stub), keys, calibration of an unclaimed axis (A6-9) |
| S72a/S72b | none for the pack path | the owners of OSC are never in a pack test |
| S73 | file-tree comparison in the goldens | |
| S74 | none | nothing asserts the profile file on disk is unchanged |
| S75 | `a_device_photo_the_import_would_not_write_...` | |
| S76 | `a_picture_that_cannot_be_written_puts_everything_back`, `a_module_file_that_cannot_be_written_...`, `an_output_that_cannot_be_written_is_reported_and_the_rest_stays` | the last pins A6-8 |
| S77 | `an_import_that_changes_nothing_is_found_before_it_is_asked`, `a_file_with_wires_imported_twice_changes_nothing_the_second_time`, `the_same_exported_file_twice_...` | imports the file the import wrote itself; never a module file written by another owner (fault 8) |
| S78 | `an_import_onto_a_damaged_module_file_is_refused` | |
| S79 | none for a failure after `drop_inputs` (the Python test was removed at the gate; `tests.rs:1500` fails at the merge stage, before the profile is touched) | A6-4; the whole rollback |
| S79a | `file_problems_are_said_in_plain_words_gripe_92` | the window drops the text (fault 6); no test starts from the window |
| S80-S84a | `run_undo` goldens, `undo_import_*`, `restore_import_follows_a_renamed_mode_...`, `an_undo_that_cannot_put_a_file_back_says_which` | Save As (fault 10); "retry after a failed put-back" |
| S100 | none | the note text is untested (no QML test reads `RunningNote`) |
| S100 + 04 S49 (Run) | `an_import_and_a_restore_that_edit_modes_are_refused_while_a_run_goes` (core; edit lock as a closure) | not at the window; not "the preview asks nothing"; not "no autosave" (A6-1); `FakeStore` has no autosave |
| S102 | none outside parity (xfail) | |
| S107 | `the_exporting_flag_blocks_a_second_export_until_done`; app `the_export_thread_writes_while_an_import_runs` | |
| S110 | `device_zip` and Library tests | not through the window |
| S113 | goldens | keys |
| S115 | parity (xfail) ?: `test_a_damaged_device_stays_listed_and_says_why` is about the device list | no test of "file can't be read" at all that I found |
| S116 | `as_a_new_device_an_identical_file_is_never_ignored`, `a_changed_action_makes_the_same_file_ask_again`, ... | rare real case (fault 8) |

Per known fault:

| Fault | Which test should have caught it | Why it didn't |
|---|---|---|
| 1 freeze | `pack_owners::a_device_known_only_by_its_module_file_exports_and_previews_without_hanging` (the F-EXPORTHANG pattern: 20 s bounded wait) is the model | Its Rig has `NoWorld` (no OSC file, no `OscFiles`), no hub with `follow_osc` subscribed, and no OSC.gmap; the deadlock needs `OscFiles::reloaded` -> hub -> `follow_osc` -> `with_open` on one thread. Wrong level (a pretend owner for OSC) |
| 2 stale modes | window | one profile per test; no test opens another profile with the window open; `plan_pack` golden has no stale mode names |
| 3 vJoy card | app (`known_devices`) / window | the golden pins Python's rows; the fixture has the live "vJoy Device" and nobody asserts it must not be a row |
| 4 keys | core merge test with `"keys":[1,2]` | all fixtures have `"keys":[]` |
| 5 name box | window | parity test asserts the box only where the device exists (`:333`); the QML function has no test |
| 6 reasons lost | window | `peekPackZip` is tested through the fake backend (right text); the window's line is untested; all window tests xfail |
| 7 many modes | window layout test (`test_the_window_has_no_layout_loop_...`) | tests a long name and a photo, not 43 modes |
| 8 import ignored | core `module_matches` with a module file written by the module store / mapping editor, not by the import | the "twice" tests re-read what the import wrote |
| 9 run | window / app | core test uses a closure lock; no test asks "what does the user see"; A6-1 untested |
| 10 Save As | app with a real `ProfileHost`: `profile_path()` after `save_as` | token tests use literals ("profile-1" / another string) |

## 7. The tests that matter most (missing)
1. **App, real owners, bounded wait (20 s):** a Rig with `OscFiles`, a hub with `follow_osc` subscribed (as `search_health` does), a real `ProgramWorld`: import `OSC.gmap` as new and onto OSC; Restore Import of an import that created OSC rows; Device Library Restore of OSC. Must fail (time out) on the old code. (Fault 1, A6-4.)
2. **App, real ProfileHost, wires:** import a file with wires into a profile with the real world; then Save As and Restore Import (fault 10); then a failed `add_inputs` (S79 rollback incl. OSC and Logical rows, A6-4); a Run going: assert no autosave, no file written (A6-1).
3. **Core:** `claim.keys` through describe, merge and Restore Import (fault 4); an existing module file written in another key order / without `boundName` imported unchanged -> "unchanged" (fault 8); unticked Checked controls with Calibration ticked (A6-9).
4. **Core / window rules:** a failed read shows its reason (fault 6, after the decision); `suggestedName` empty gives the name box the file's name (fault 5); `pack_dest("T.16000M left")` ends in `.gmap` appended (A6-2).
5. **Window (after the strict xfail mark is lifted, or a new file):** the Run note text equals "The profile is running." in all three windows (S100 + 04 S49); no wires row note with no profile (A6-5); 43 modes keep the Export button reachable (fault 7); a second profile opened with the window open (fault 2); a vJoy card (fault 3); an OSC file; a keyboard file.
6. **Housekeeping:** remove or change `PACK_WINDOW` in `j3_pending.py` and say in `claude/plans/rust-port-window-tests.md` whether the 17 run; decide which goldens that copy Python are not allowed to pin (`known_devices`, `suffix`).

## 8. Checked and right
- Export plan and `.gmap` content (modes, parents, Made by, Note, format, date, no `boundName`/`boundGuidLocal`), read back after writing, a failed write named with file, folder and reason (`export.rs:331-360`).
- The background export: one at a time, the busy label, the result on the main thread (`device_pack_window.rs:626-676`).
- `peekPackDeviceById` for a module-file-only device (F-EXPORTHANG's `lend` read, `profile_host.rs:514-523`).
- The Run refusal is placed before anything is written, so a refused import leaves no module file and no new device folder (`device_pack.rs:3332-3336`; `new_device.rs:358-363` removes the folder it made).
- Restore Import: reverse order, `changed_since_import` question, mode renamed / deleted, Logical inputs with actions kept, "Another profile is open now" (apart from the token).
- Wires follow action ids (`action_id_moves`), reach by id, missing modes under their parent.
- Texts of S84a, S115, S116 match the QML character for character.
- Esc and Enter shortcuts (S102); the `Windows name` label is the only stale text in the window.
- `changes_nothing` returns "changed" on anything it can't compare (safe direction).
