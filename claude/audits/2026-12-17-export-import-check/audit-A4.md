# Audit A4: locks, notices and device identity around import and export

Read from the code only, at 631533a20; nothing was built or run. CONFIRMED means traced through the code, not reproduced live. Paths are under `native/crates/`. Known faults (KF) are the numbered ones in `README.md`.

## How the freeze class works
- `ProfileHost::lend` (app/src/profile_host.rs:501) holds a plain `Mutex`. A second `lend`, or any of the plain `lock(&self.slots)` reads (`looks_unsaved`, `profile_path`, `mode_names`, ...), on the same thread waits forever. Only `profile_devices` and `device_name` are answered from the lend (F-EXPORTHANG).
- `AppPackOwners::with_profile` (app/src/pack_owners.rs:114) lends for the WHOLE import or Restore Import: reading the zip, pictures, backups, module files, History and wires.
- `Hub::send` (core/src/notices/hub.rs:145) runs Direct and (on the main thread) Auto subscribers at once, inside the send.
- So any notice or listener reached under the lend that reads the profile freezes the program. The header of profile_host.rs (lines 26-28) already states the rule "no lock is held while a notice is sent"; the import breaks it.

Three things run listeners at once under the import's lend:
1. `LibraryStore::replace_file` (app/src/library_store.rs:324) -> `reload_internal` -> the two `on_file_replaced` listeners (app/src/program_owners.rs:235-240) -> `OscFiles::reloaded` (core/src/osc_files.rs:1170) or `LogicalFile::reloaded` (core/src/logical_store.rs:155).
2. `ModuleStore::write` / `delete_path` (core/src/module_store.rs:333, 389) -> `drop_replaced` -> `HeldLayouts::tell` (core/src/held_layouts.rs:541). This is a listener list, not a hub notice.
3. `ShowNotification`, from 1 (inputs that can't be read) and 2.

## Findings

### A4-1 FAILURE, CONFIRMED (traced): importing Logical Device.gmap freezes when the Logical Device page is open
- User: the main window shows the Logical Device page; Tools > Export / Import Device; import a Logical Device file with any module piece ticked (as new or onto existing). Restore Import of it does the same when the file existed before. The program hangs for good, as KF1.
- Why: `file_replaced` (core/src/logical_device.rs:304) sends LogicalDeviceReloaded and LogicalDeviceModified under the lend. `follow_hub` (app/src/layout_pages/install.rs:278-285) calls `deliver_notice`, which runs at once on the main thread (ui/src/binding_pages.cpp:57) -> `on_reloaded` -> `rebuild` -> `rebuild_rows` -> `other_modes` -> `has_profile` (ui/src/binding_pages/control_layout.rs:1265, 1588, 1468) -> `AppLayoutWorld::with` -> `with_open` (app/src/layout_world.rs:43).
- Same notice, other open screens: the OSC page when it edits a feedback row or has a Logical Device feedback row (`on_logical_changed`, ui/src/binding_pages/osc_layout.rs:1798): CONFIRMED. An open Map to Logical Device editor (`pickers_changed` -> the picker's choices read again -> `own_control`, app/src/editor_worlds/picker.rs:37) and the Xbox page ("logical"): PLAUSIBLE, they depend on QML reading the value again at once.
- With none of these open no subscriber was found that takes the profile, so this import works from Home. That would explain a live test passing.
- Fix: the shared fix below. Tests miss it: `pack_owners/tests.rs` has no hub subscribers and no page.

### A4-2 FAILURE, CONFIRMED (traced): importing onto a stick freezes when its Device Bindings page has unsaved layout changes
- User: on a stick's Device Bindings page, move a row or rename a control and don't save; leave the page showing; import a file onto that stick that changes its claim or layout. It freezes. An ordinary stick, no OSC involved.
- Why: the write sees the held change is out of date -> `drop_replaced` -> `tell("replaced")` -> `HardwareNotices::pending` -> `deliver_notice("_on_pending")` (app/src/layout_pages/install.rs:216) -> `on_pending` -> `on_reloaded` -> `rebuild` (ui/src/binding_pages/hardware_layout.rs:972) -> `with_open`.
- This does not pass through the notice hub, so a fix in the hub alone leaves it. The Keyboard page has the same listener (install.rs:227): PLAUSIBLE. Create 1:1 Actions writes output claims under a lend too (app/src/mapper_wiring.rs:266, 203), but held layouts are only made by the input and Keyboard pages, so no freeze was found there.

### A4-3 FAILURE, CONFIRMED: KF1's cause, and fixing `follow_osc` alone is not enough
KF1 is confirmed as described (app/src/search_health.rs:675). The same OSC notices reach these too, so patching that one handler moves the freeze:

| Notice under the lend | Subscriber | Result |
|---|---|---|
| OscDeviceReloaded, OscDeviceModified | `follow_osc` (always on) | freezes |
| both | OSC page `on_file_read` / `on_osc_modified` -> `rebuild` -> `with_open` (and `AppOscActions`, app/src/layout_pages.rs:517) | freezes when the OSC page is open |
| both | `OscDeviceManagementModel::reset_rows` -> `description` role -> `with_open` (app/src/shell/program.rs:586) | PLAUSIBLE: a view that reads that role |
| OscServerSettingsChanged | open Send OSC editors, `_targets_changed` | PLAUSIBLE: if the editor reads its action again at once |
| both | main window `unsavedChanged` | safe: QML uses `Qt.callLater` |
| all | `OscListenPart` (reload, `sync_bind`), can't-send ask, `pairing`, search index, Home, logical selector | safe: no profile read, or queued / on a timer |

### A4-4 FAILURE, PLAUSIBLE: the lend blocks other threads for the whole import
- While an import writes files, every other thread that needs the open profile waits: the search index timer, the recovery copy and, with the Input Monitor or Trace labelling inputs, the input thread. `shown_name` (app/src/module_sources.rs:291) -> `device_name` -> `profile_devices` takes the lock when the name isn't cached, and the cache is emptied by each ConfigChanged / ProfileChanged.
- A files-only import is allowed during a Run, so input could pause for the rest of the import. Afterwards it goes on; in a freeze (A4-1 to A4-3) it never does. To settle: a Run with the Input Monitor open and a large import.
- Fix: lend only for the wires, not for the file work (second part of the shared fix).

### A4-5 FAILURE, CONFIRMED: Restore Import leaves the imported Logical Device or OSC inputs in the program
- User: on a PC with no Logical Device module file yet, import Logical Device.gmap, then Restore Import. The file goes, but the page still shows every imported control. The next Logical Device edit and Save writes them all back.
- Why: the record says "no file before", so the undo calls `delete_path` (core/src/device_pack/undo.rs:231). `ModuleStore::delete_path` (core/src/module_store.rs:380) never calls `reload_internal`; only `replace` does. `logical_changed` / `osc_changed` cover only inputs made for wires. OSC is the same once KF1 is fixed.
- Reach: any other delete of those files through the store (`module_folders::delete`, `move_aside_path`) also sends no reload; whether another step covers those was not traced.
- Fix: `delete_path` and `move_aside_path` call `reload_internal` for a module file. Test gap: the Restore Import tests compare files, not the rows in memory.

### A4-6 FAILURE, CONFIRMED: KF3 has a second source; hiding the extra row won't fix the import
- `match_known` (library_store.rs:500-516) answers a live device's id with the driver's name. For any vJoy that is "vJoy Device" and the folder `vJoy Device`. `apply_zip` then replaces the target name with it (core/src/device_pack.rs:3309-3323), as do `preview_import` (describe.rs:1250) and `autosave_before_pack` (ui/src/device_pack_window.rs:752).
- The module written this way carries vJoy 1's id. `refresh_claims` (core/src/modules.rs:2157) takes the first folder by name for a vJoy number, so with a `vJoy 1` folder present the import has no effect on a Run; without one, "vJoy Device" becomes vJoy 1's module.
- With two or more vJoys, `known_devices` merges them into ONE "vJoy Device" row holding the first one's id (library_store.rs:371-392: output names are grouped by name). Other vJoy cards find their row by name, so Export works for them, but Import still passes their id and lands on "vJoy Device".
- Fix: one function that names a live device for the module store ("vJoy N" when virtual, from `vjoy_id`), used by `known_devices`, `match_known` and `live_names`. The golden test `known_devices_and_matches_match_python` (library_store/tests.rs:408) pins the "vJoy Device" row, so it must change with it.
- Where the raw name does NOT lead wrong: the Device Library list (virtual devices and output modules are left out, library_store.rs:1284, 1301), Change vJoy Output (works by number), an output's target by name (`vJoy N`), `suggest_name` (exact names only), the control API's plugged-in names.

### A4-7 FAILURE, CONFIRMED: a twin imported as new is missing from the window's list
- User: import "Stick" as a new device when another "Stick" is here and the file's stick isn't plugged in, without wires (or open another profile afterwards). The folder `Stick (2)` is made, but the lists show only the first Stick. The new one can't be exported or chosen as a target. If the first Stick has no module file, its row still says it can be exported, then "This device has no module file yet."
- Why: `known_devices` adds module files with an empty id (library_store.rs:448), although the folder holds one; a single row of the same name swallows it and gets `has_file = true`. S106a asks for one row per device by its id.
- When the open profile does know the new twin there are two rows of one name: `suggest_name` (describe.rs:943) then gives "", so the name box is empty (wider reach of KF5).
- Fix: pass the folder's id (`read_folders` has it). The same golden test pins the empty id.

### A4-8 FAILURE, CONFIRMED: actions on a vJoy used as an input are never exported, with no word
- User: vJoy 1 is set as an input in this profile and has actions; export vJoy 1 from the list. No modes are listed, the file has no wires, and it says "Wrote".
- Why: the "vJoy 1" row has no id (library_store.rs:371), so `pack_mode_inputs` and `collect_wires` (core/src/device_zip.rs:1191) return nothing. Importing wires onto "vJoy 1" by name says "This name has no device id.", untrue for a connected vJoy. S53 asks for each mode with actions.
- Fix: the naming function of A4-6 also gives the "vJoy N" row its id.

### A4-9 FAILURE, CONFIRMED: OSC inputs made by an import are not heard until a Run or another OSC edit
- User: import only the wires of an OSC file; the report says "Added to OSC: ...". The OSC page shows them, but while stopped the live values and OSC matching don't know them.
- Why: `osc_create` + `osc_save` send no notice, and `announce(Imported)` (app/src/library_wiring.rs:689) sends only ConfigChanged and ProfileChanged; `AppOscHost::reload` runs only on the three OSC notices (app/src/screen_ports.rs:277) and at Run start (test_mode.rs:1823). Restore Import does send OscDeviceModified.
- Fix: `Changed::Imported` carries `logical` and `osc` flags as `Undone` does.

### A4-10 FAILURE, CONFIRMED: a wire import that fails leaves the OSC inputs it made
- `apply_wires` removes the Logical Device inputs it made when the modes or the inputs can't be added, but not `created_osc` (core/src/device_pack.rs, both error returns after `osc_create`). They stay in memory and the next Save writes them. S79 asks that everything is undone.
- Fix: `osc_delete` each made uid in both returns.

### A4-11 FAILURE, CONFIRMED (needs a panic to happen): a panic in the export thread leaves "Exporting..." for good
- `threads::start` catches and logs the panic, but `finish` (ui/src/backends/device_pack.rs:440) is then never called, so `pack_done` never runs: Export stays disabled until the window is opened again, with no message.
- Fix: catch the panic around `write_pack` and pass it to `finish` as an `Err`. No panic was found in the build itself.

### A4-12 GRIPE, CONFIRMED: closing the window or quitting during an export
- Closing the window: the export finishes, but its result is dropped (ui/src/device_pack_model.rs:279). A failure is told nowhere except an "error" line in the activity log.
- Opening the window again gives a new "one at a time" flag, so a second export of the same file can run beside the first. Both use the same temporary name (`<file>.<process id>.tmp`, core/src/library_build.rs, `write_file`), so they can spoil each other.
- Quit: nothing asks or waits beyond the 2 s of `threads_shutdown` (app/src/shell/mod.rs:98). A longer export is cut off: no broken `.gmap` (written aside, then renamed), but a `.tmp` file can stay and the user isn't told.
- Fix: keep the exporting state and the result in the backend, not the window's model; a unique temporary name.

### A4-13 GRIPE, CONFIRMED: "Folder of X looked up without its device id" is logged for an import that has the id
- `apply_zip` checks stick against vJoy with `direction_for(&target)`, which looks the folder up with an empty id (device_pack.rs:1694, 3300), although `target_guid` is known. For twins it reads the first twin's file.
- Fix: `direction_of(&target, &target_guid)`.

## Every path asked about

| Path | Holds the profile while it writes or tells? | Verdict |
|---|---|---|
| Import as new / onto existing: ordinary stick | yes, all of it | freezes in A4-2 only |
| ... OSC file | yes | always freezes (KF1, A4-3) |
| ... Logical Device file | yes | freezes in A4-1 |
| Restore Import | yes | same as the import when it puts an old file back; a deleted file sends no reload (A4-5) but can still meet A4-2 |
| Logical Device inputs made or removed for wires | yes | safe: the notice waits for the next turn (`Burst`), `save_rows` sends none |
| OSC inputs made or removed for wires | yes | safe: no notice at all (A4-9) |
| Preview, export plan | yes, reads only | safe: names and device list come from the lend |
| Autosave before an import | only while each setup is built | safe: the `.gmap` is written after the lend |
| Device Library Copy, Restore, Undo | module file: no. Bindings: yes, wires only | safe, also for OSC and Logical Device. README's guess about Device Library Restore is not borne out by the code |
| Device Library Swap | module files before the lend; `swap_devices` inside | safe |
| Device Library Delete, forget a device | no | safe |
| History Restore: module file | no | safe; the notices come after the write |
| History Restore: one input | `put_input` only | safe; told afterwards |
| Device Library background work that turns the event loop | no lend held in any caller | safe (a lend there would freeze on the 1.5 s title timer) |
| Search and Health fixes | yes | safe: `HeldNotice` holds the notice back; index listeners are queued |
| Delete Device's actions, Scripts page, Viewer, Reset Devices, Home, mode list | short, no notice inside | safe |

Two threads, opposite lock order: `OscDevice::update_settings` takes OSC's rows, then the profile (core/src/osc_device_model.rs:581); the import takes the profile, then OSC's rows. Both run on the main thread, and no other thread was found taking them in the import's order, so no deadlock today.

## The fix at the shared owner (not per caller)
1. **The lend holds notices back.** `lend` opens a hold on this thread; while it is open, `Hub::send` and `HeldLayouts::tell` put their calls in a list, in order; when the outermost lend has let the lock go, the list runs on the same thread. This cures A4-1, A4-2, A4-3 and future subscribers, and makes `HeldNotice` (search_health.rs:123) unnecessary. `OpenProfile::with` still hears its ProfileChanged, because the list runs before it unsubscribes.
2. **A second lend on the same thread is an error, not a wait.** `LENT` already knows it. Log it with the caller and panic: the hub catches a handler's panic, so the import finishes and the log names the culprit.
3. **Lend less.** The import does its file work without the profile and lends it only to plan and apply the wires (A4-4). This is the larger change; 1 and 2 stand alone.
4. **Guard test** over the real hub with every page model installed: import, onto existing and Restore Import of a stick with a held layout, OSC and Logical Device, each under a time limit. Today's `pack_owners` tests use a world whose `announce` only records and has no subscribers, which is why all of this passed.

## Background export: the rest
- Profile change during an export: right. The wires are taken from the open profile before the thread starts (`plan_pack`).
- The module file and images are read by the thread, not by the plan, so an import onto the same device in that moment can go into the file. Very short window; not counted as a finding.
- The thread takes the profile's lock only briefly (`known_devices`) and the main thread never waits for it: no deadlock.

## Checked and right
- The notice hub holds no lock while a handler runs and survives a handler's panic; a lend's record is removed on a panic too.
- `ModuleFilesChanged`, can't-send and bindings-changed are posted or wait for the next turn; output claims are read again without the profile.
- History's writer thread names devices without taking the profile's lock.
- Twins that are plugged in or known to the profile are matched by id throughout import, export, Copy and Swap.
