# Code audit before the sharing fixes (2026-12-18)

User: "approve all, do a code audit to ensure we have understand all of the code before proceeding." Approved: 1a, 2a, 3a, 4a, 5a, 6a of the six questions (REPORT.md). Three read-only agents (AU-STICK, AU-LIB, AU-PATH), then checked by the lead; nothing is changed.

## 1. Choose the stick (1a)
- describe.rs:1332 asks for a folder with the sender's id; DialogDevicePack.qml:813 trusts it, so the search by name never runs.
- `suggest_name` (describe.rs:1116) already answers only when exactly one device has the name. Use it, and send that row's id along (twins). Two sticks of the name: nothing is chosen, the person picks.
- A connected stick that was never set up is in the list (hasFile false) and can be the target.
- Tests to change: device_pack/tests.rs:2560, export_import_fix_tests.rs:466, test_device_pack_window.py:326 and :387. Spec 08 S59a.

## 2. Plug in later (2a)
- find_device_dir takes the imported folder by name, but device.json keeps the sender's id: the stick's controls are never stored (module_folders.rs:125, :160) and the bindings stay behind.
- Nothing in the program tells an imported folder from the user's own spare stick. An import as a new device must write a mark in device.json; `write_id` (module_store.rs:476) must keep it. The question comes only for a marked folder, once; No removes the mark.
- No function moves every reference. `swap_devices` (profile_model/mod.rs:1718) covers inputs, ids in actions and script variables; the device names list, twin names and profiles that aren't open need their own step. New owner, autosave first.
- Never while a profile runs (02 S32); after the main window is up (as 02 S21).

## 3. Library warnings and choices (3a)
- The Library already uses the importer (`PackImport`), but the port drops most of its plan (device_pack.rs:4269) and passes neither outputs nor "create" (4281). `preview_import` gives everything and is a plain function.
- The Logical Device sentence exists, in `notes`, which the window doesn't show (library_copy.rs:1223, DialogLibraryCopy.qml:166).
- **Undo must grow with it**: Library Undo puts back the stick's file and bindings only. Logical Device and OSC inputs, modes and a replaced vJoy module would stay. Restore Import (device_pack/undo.rs:271) takes all of these back; share that code. Creation runs once, not once per profile.
- **Found by the lead, seen**: Copy while a profile runs changes the stick's module but not the open profile, and starts with "Copied." Import refuses the whole thing (08 S118). Copy and Restore should too.

## 4. Restore (4a)
- A file setup has an empty profile path, which is skipped silently (library_copy.rs:1291). Use `origin == "pack"`; also a setup saved from a profile that was never saved. With no profile open: say so.

## 5. What a file brings (5a)
- `brings` (describe.rs:1016): arguments are in the action, host and port in `oscTargets`, typed keys in Macro and Map to Keyboard.

## 6. What leaves the PC (6a and the user's rule: relative paths, one self-contained file)
| What | Today |
|---|---|
| Images | In the file, relative. One that can't be read leaves its full path |
| Sounds | Not in the file; full path |
| Programs | Not in the file; full path; arguments as typed |
| Profiles (Load Profile) | Not in the file; full path |
| Hidden details of photos | Kept |
| Library's own export | Extra copy of the folder (`exact/`) with the Windows id |
- Nothing expands `%USERPROFILE%` or any placeholder; a relative sound path is looked for in the program's working folder (play_sound.rs:28).
- Only the export may leave out `exact/`; the Library needs it for autosaves and Undo. The user's 15 device files hold no full path.
- Photo details: remove the metadata parts of JPEG and PNG byte by byte; re-encoding could change the picture. No image library is in the workspace.
- The stick's Windows id stays: it is how the file finds its own stick again. It names no person.

## Also in the batch
- Library record with the file's own id, so two people's sticks stay apart. `remove_device_folder` (library_store.rs:1496) finds a folder by name: with a separate record it could delete the user's own stick's folder. Not possible today (seen: the imported device joins the user's own stick once that is set up); needs a guard and a test before this change.
- vJoy buttons, axes and hats this PC lacks are named; a hard limit on what is read from a zip (stores.rs:1483).
