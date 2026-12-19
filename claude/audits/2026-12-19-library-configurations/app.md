# A-APP: Device Library code analysis, app + ui layers (2026-12-19, read only)

Scope read: `native/crates/ui/src/{device_library_model,device_library_window,device_library_ops}.rs`, `backends/device_library.rs`,
`app/src/{library_host,library_owners,library_wiring,pack_owners,imported_setups}.rs`, signatures of `library_store.rs` (+ `known_devices`, `set_up`, `connected` read in full).
NOT checked (signatures only / not opened): bodies of `library_store.rs` outside lines 385-470 and 1425-1475, `library_store/import.rs`, `library_store/pictures.rs`, `history_host/library_text.rs`, `core::library::Library`, `core::library_build`, `core::library_copy`, QML files of the window.
Everything below is cited `file:line` relative to `native/crates/` unless it starts with `qml/`.

## 1. Call chain of every window action

Shape (same for all): **QML invokable** (`ui/src/device_library_model.rs:90-243`, Qt thread) -> `ops::` step on `Ops` (`device_library_ops.rs`) -> `Backend::call(method, args JSON)` (`device_library_ops.rs:118`) -> `RustLibraryBackend::call_inner` string match (`ui/src/backends/device_library.rs:~330-580`) -> `LibraryOwners` trait method (same file :58-175) -> `AppLibraryOwners` (`app/src/library_owners.rs:208-613`) -> `LibraryHost` (`app/src/library_host.rs`) -> `core::library::Library` / `LibraryBuild` / `Copier` / `Swapper` / `Profiles`.
Return: backend returns `Value` (JSON object); `ops::finish` (`device_library_ops.rs:1547`) -> `Ops::finish_begin` (`:1095`) adds `"ticket"` -> `Effect::Result(res)` -> QtHost::perform (`device_library_model.rs:491`) -> signal `result(QMap)` (`:65`). Also signals `busyChanged`, `stepsChanged`, `changed` (list/details), `planningChanged`.

Threads:
- **Reads** (`rows`, `details`, `device_target`, `removal_plan`, `tidy_preview`, `settings`, `connected_sticks`, `copy_targets`, `vjoy_numbers`, `find_device`, `newest_setup`): Qt thread, `read()` (`:614`) via `try_borrow_mut`; returns default if state is busy.
- **List steps** (`refresh`, `toggleOpen`, `setAllOpen`, `select`, `pick`, `setFilter`, `setSearch`): Qt thread; `refresh` calls `be.call("devices")` + `be.call("settings")` on the Qt thread (`device_library_ops.rs:928`), then `measure` -> program thread "Device Library size" (`device_library_model.rs:~560`, `size_bytes`).
- **Quick writes** `rename`, `reset_name`, `describe`, `keep` (`:803-826`): `ops::now` (`device_library_ops.rs:1509`): Qt thread, synchronous; then stepsChanged, refresh, Result.
- **Changes** (`save_to_library`, `copy`, `swap`, `change_output`, `export_setup`, `export_current`, `import_pack`, `delete_item`, `remove_device`, `delete_saved_setups`, `delete_many`, `tidy`, `set_settings`, `restore_to_stick`, `undo`, `redo`): `Ops::start` (`device_library_ops.rs:1043`), refused (ticket 0 + Result `{ok:false,error:BUSY}`) while busy. `main=true` for the `start()` helper (`device_library_model.rs:829-845`) => `Effect::Main` => `run_main` (`:1531`): runs ON THE QT THREAD inside `responsive_enter/exit` (event loop pumped, `library_profiles::set_pump`, `program_screens.rs:~399`). Work wrapped in History group via `grouped` (`:433`: `begin_group`/`end_group`). Autosaves (undo steps) are the History entries since `since`.
- **Plans** (`plan_copy`, `plan_swap`, `plan_output`, `plan_restore`, `profilesUsing`): `Ops::plan` + settle timer (`PLAN_SETTLE_MS`), `run_plan` (`:1584`) on Qt thread inside responsive().
- Size measure and `Effect::Thread` jobs: `gremlin_core::threads::start`, answer queued back via `qt_thread().queue`.

### Request/answer JSON per call (backend `call_inner`, `backends/device_library.rs`)
(args are positional arrays.) Answers are `LibResult::json()` = `{ok,error,warnings[],notes[]}` (`core/library_json.rs:86-105`) plus:
| method(args) | answer extra keys |
|---|---|
| `devices()` | array of `device_json`: `key,name,description,state,guid,module,builtIn,ownName,renamed,seen,setups[]` (`library_json.rs:47`); each setup `setup_json`: `key,device,name,description,created,origin,own,reason,holds[],profiles[],vjoys{},pack,history[]` + (`covers[]`,`moduleFile` only when `covers` is Some) (`:24`) |
| `settings()` | `{keep, default_parts, folder}` |
| `inputs(key)` | `{buttons,axes,hats,from}` or `{}` (library_owners.rs:313) |
| `photo(setupKey)` / `device_photo(folder)` | string path / file URL `?t=mtime` |
| `save_setup(name,guid,paths[])` | + on ok: `setups[],setup,keys[],device,paths[]` (backend :~395) |
| `export_setup(key,dest)`, `export_current(key,dest)` | `{ok,error,warnings,notes}` + on ok `path,folderUrl,device,sizeText` (`exported` :~215) |
| `import_pack(path)` | + on ok `setup, device` (single `setups.first()`; no stick choice) |
| `copy(source,name,guid,parts[],paths[],modes[],choices{})`, `restore_to_stick(key,choices)`, `change_output`, `undo_change`, `undo_last` | OpResult json + (if ok or any of autosaves/changed/failed non-empty) `autosaves[],changed[],failed[]` (`done` :~230) |
| `plan_copy` / `plan_restore` | OpResult json + on ok `target,source,items[],modes[{name,count}],profiles[]`, `before.json()` keys, and `holds[],sourceModes[]` when `holds` is Some (`plan_of_copy`) |
| `plan_output(name,guid,moves[[a,b]],other,paths[])` | on ok `rows[{vjoy,inputs,to,changes,text}]`, `others[{guid,name,vjoy,to,inputs}]`, `moves{from:to}` |
| `plan_swap(first[name,guid],second,parts,paths)` / `swap` | plan: OpResult json only; swap: + `autosaves[],label` |
| `removal_plan(key)` | + `name,shown,setups,module_file,connected` |
| `remove_device` | + `module_file:true` when refused for a module file |
| `delete_many(keys[])` | + `removed[], refused[{key,error}]` |
| `tidy(keys[])` | `notes:[]`, `removed:count` (count taken from `notes[0]`) |
| `tidy_preview(months)` | `[{key,label,bytes}]` |
| `set_settings({keep,default_parts,folder})` | `null` or Failure raised (`LibraryDamaged`, folder-move errors) |
| `open_profile_row(guids,alwaysOpen)`, `saved_profiles_using(guids,openPath)` | `profile_json`: `path,name,open,actions,problem` |

## 2. Function tables

### ui/src/backends/device_library.rs (663 lines)
Dispatch only; no rules. `bad_args` :~143 (dead, see 6). Helpers `text/texts/flag/number/stick/moves/object/list_of` (:148-215) parse JSON args. `RustLibraryBackend::{new, exported, done, plan_of_copy, plan_of_output, swapped, lib, call_inner}`; `Backend::call` (:~600) -> `call_inner`; `new_model` (:~620) makes a model for the app; `install(history)` (:~630) registers `history_cleared` listener. Side effects: none beyond what the owner does. Callers: model (via `Backend`), `program_screens.rs:~395`.

### ui/src/device_library_window.rs (1449)
Pure data rules (no I/O): `Library` struct (:668) with `refresh`:742, `note_seen`:786, `rebuild`:844 (rows), `select`:980, `pick`:1002, `set_filter`:1060, `set_search`:1068, `details`:1128, `device_details`:1143, `setup_details`:1177, `find_device`:1301, `newest_setup`:1324, `target`:1332 (ownName if set, else name, + guid), `shown`:1345, `device_target`:1356, `copy_targets`:1377, `connected_sticks`:1412; formatting helpers `date`:270, `date_time`:275, `inputs_text`:281, `twin_label`:336, `setup_sub`:403, `is_autosave`:397, `vjoy_text`:419, `image_url`:244, `result`:526 (op result mapper), `part_list`:636. Callers: model get_* and invokables; side effect: only in-memory caches (`inputs`, `photos`, `thumbs`, cleared at each refresh :778).

### ui/src/device_library_ops.rs (1632): `Ops` state machine (start :1043, finish_* :1095-1140, plan* :1144-1211, take_step/undo/redo :1222-1290, begin_remove/end_remove/begin_clear_setup :1328-1359, removing :1374, settings :1389, tidy_preview :1397, vjoy_numbers :1412, profiles_using :1438), `Steps` undo/redo lists (:605-760), host fns (:1476-1632). Not detailed further (outside the requested list).

### ui/src/device_library_model.rs (1373): see section 1; get_* properties :629-688; `refresh_all` :1371 (any thread -> every live model's `refresh`), `history_cleared` :1364, `for_each_live` :1357 (`LIVE` list pushed at `initialize` :1349).

### app/src/library_host.rs
| fn | line | does | callers | side effects |
|---|---|---|---|---|
| `HistorySteps::new/recorded_since/restore/begin_group/end_group` | 48/62/79/88/102 | History as Undo port: entries since t, restore one, group put-backs ("modules" area) | `LibraryOwners::put_back`, `Library::Steps` | History restore writes files |
| `text_of` | 53 | JSON field as text | recorded_since | none |
| `LibraryHost::new` | 129 | builds Library+Profiles+Steps, History recorder, cleared listener | library_wiring::build:~875 | subscribes History cleared, profile rename |
| `follow_renames` | 168 | Save-As path rename -> `note_profile_renamed` | new | writes undo records |
| `with_library` | 187 | tests only | tests | - |
| `library/library_shared/profiles/steps/profile` | 197-218 | accessors | owners, search index | - |
| `build` 222, `copier` 316, `swapper` 326 | | assemble core operators | below | - |
| `autosave` 236 | | `LibraryBuild::autosave` | `ProgramPackOs::autosave` (library_wiring:741), tests | writes pack |
| `copy` 251, `plan_copy` 341, `plan_restore` 275, `restore_to_stick` 286, `swap` 298, `plan_swap` 417, `plan_output` 365, `change_output` 380, `undo_change` 396, `follow_profiles` 406 | | thin wrappers over Copier/Swapper | AppLibraryOwners | edits profiles (open in memory / others on disk), module files, autosaves |
| `save_setup` 432 | | `build.save_setup(name,guid,profiles,true,"",None)`: own=true, reason "", parts None | owners.save_setup | writes a `.gmap` setup |
| `export_setup` 444 / `export_current` 457 | | export; current builds pack under `profile.with_open`, writes after releasing | owners | writes file |

### app/src/library_owners.rs
`AppLibraryOwners::new` 74, `places` 107, `sharing_root` 118, `with_world` 124 (builds `StoreWorld`), `told` 136 (calls `os.logical_changed` if `out.logical_changed`), `counts` 144, `claim_counts` 149, `mtime_ns` 160, `take_photo` 169 (reads setup `.gmap`, extracts shown photo to temp cache named by sha1 of pack+mtime; temp dir `%TEMP%\Gremlin Platforms\device library photos`, library_wiring:~865). Trait impl 208-613: each method a one-line delegate to `host.library()` / `host.<op>` except: `has` 209 (static name list), `started` 223, `put_back` 238, `devices` 276 (= `host.library().devices()`, core builds rows each call), `settings` 280, `set_settings` 289 (folder via `os.move_folder`), `inputs` 313 (3-step: live controls -> module claim -> first saved setup claim), `device_photo` 358, `import_pack` 430 (.gmap extension check, read on a program thread via `background`, `Library::import_pack(file_name, stem, data)`), `forget` 617 (keeps Home card settings if another device with same slug), `vjoy_ids` 627. Callers: backend only. Side effects: through host.

### app/src/library_wiring.rs (949)
`ProgramWorld` (62, PackWorld impl 148-310: Logical Device / OSC row create/remove/save, driver checks), `ProgramWires` (WireEnv 330-415), `ProgramOutside` (Outside 463-566: live devices, aliases, now_iso, moment, `civil_from_days` 568), `ProgramForget` (ForgetPort 596-665), `ProgramLibraryOs` (LibraryOs 678-735; `move_folder` 709 sets config `device-library-folder`), `ProgramPackOs` (738-840; `autosave` 741 passes open profile path or "" as the open-profile mark; `announce` 781 sends ConfigChanged+ProfileChanged; `trace_save` 791), `build` 843 (assembles everything; returns `ProgramLibrary{owners,store,host,library_owners,pack_owners}`). Helper fns `vjoy_problem_of` 89, `osc_ident` 101, `osc_targets` 106, `target_text` 114, `resolve_osc` 124. Callers: `program_screens.rs` (install), startup.

### app/src/pack_owners.rs (161): `AppPackOwners::{new 51, places 80}`; `ExportWorld` impl 86-112 (live names, known devices, `resolve`, `trace_save`); `PackOwners` impl 114-160 (`with_profile` 132 hands the open profile with token = profile id; `autosave` 144 -> `PackOs`; `drop_preview`, `show_folder`, `announce`). Used by Export/Import Device window, not by the Library window.

### app/src/imported_setups.rs (206): `ImportedSetups::{new 41, offer 63, apply 70, follow 108}`, `done_text` 128, `SetupQuestions::{next 143, answer 151}`, `install` 189. Purpose: a stick's waiting imported setup question at plug-in; `apply` refuses during Run / if the device map editor is open; groups History "Applied an imported setup"; `follow` moves in-memory ids (`engine.id_moved`) and sends ConfigChanged. NOT the Library's Import (that is `import_pack`).

### app/src/library_store.rs (1610): module-store side. Key: `known_devices` 394 (one row per device, name-sorted; folder reuse by file_name; connected flags), `known_rows` 539, `match_row` 545, `input_ids` 635, `LibraryEnv::connected` 1427 (non-virtual live sticks), `set_up` 1444 (module files whose kind is absent or `control.hardware`; guid falls back to folder_id), `remove_device_folder` 1511; plus port impls PackStore 772, PackWorld 961, StickPort 1033, SwapStore 1112, WireEnv 1223, GmapEnv 1261, LibraryEnv 1425 (not read in detail).
### library_store/import.rs (171) and pictures.rs (169): signatures only (ImportEnv for LibraryStore :38-170; `find_picture` :30, `free_picture_name` :54, `plan_copy` :100, `sizes_of` :142, `key_view` :156). Not read.
### history_host/library_text.rs (78): `history_text(side)` :30 renders a Library History entry's side as text (devices, setups, packs). Not read in detail.

## 3. Rows and details (all keys)

Source: `devices()` -> core `Library::devices()` on every refresh (Qt thread, through `ops.refresh` :928). `Library::rebuild` (`device_library_window.rs:844`):
- **device row**: `kind:"device", key, device(=key), name, label (twin-disambiguated), description, state, stateLabel, count, countText, open, hasChildren, builtIn, icon, photo (thumb URL from module folder), section ("builtin"|"")`.
- **setup row**: `kind:"setup", key, device, name, description, sub, date, mark ("autosave"|"own"), state, builtIn, section`.
- Filters: state filters + `"autosaves"` filter (:~860); search matches keep setups; setups listed only if device open.
- **device details** (:1143): `kind, key, deviceKey, crumb:"Device", name, description, state, stateLabel, guid, module, inputs, lastSeen, hasCurrent, emptyText, countText, count, connected, renamed, canDeleteDevice, builtIn`.
- **setup details** (:1177): `kind:"setup", key, deviceKey, deviceName, crumb, name, description, kept (text), own, origin, holds[], holdsLabels[], bindings[] (STRINGS only: "Bindings from <profile> · modes … · N actions"), modes[], sends (vJoy text), history[{at,text}], photo, state, guid, connected, module, hasCurrent, builtIn`.
- Refresh triggers: window open/`refresh()`; after every change (`finish` :1547 -> refresh); after quick writes (`now` :1509); `refresh_all` on notices `DeviceNamesChanged` and `ModuleFilesChanged` (`program_screens.rs:384-390,~405`) and `engine.follow_device_changes` (device plugged/unplugged, :~408). Refresh while `lib.busy` is skipped (`device_library_ops.rs:929`). **Not triggered by `ProfileChanged`/`BindingsChanged`.** Caches (`inputs/photos/thumbs`) cleared each refresh. `details` is computed lazily in `get_details` (`:637`) on each read (calls reads->`inputs`, `photo` owners on Qt thread; `photo` unpacks a `.gmap` -> disk work on property read).

## 4. Notifications available for an "edited since saved" mark
- `Topic::ModuleFilesChanged` (`core/notices.rs:~57`): one per burst, main thread, from `store_env.rs:115-123` after any module-store write. **No payload** (no path/device) and not file-watching: external edits to a file are not seen. The Library already listens (`program_screens.rs:384`) and rebuilds; a mark can be computed in `devices()`/`device_details` by comparing the setup pack's stored module-file hash/mtime with the current module file (core `module_file` bytes via `StickPort::read_module`/`SwapStore::read_module`, library_store.rs:1148; `LibraryOwners::inputs` already reads module.json).
- `Topic::BindingsChanged` (`notices.rs:53`, sent only by pairing, once per burst, main thread) and `Topic::ProfileChanged` (sent e.g. `profile_host.rs:1076`, `ProgramPackOs::announce`): for the open profile. Library does NOT subscribe; add one `notices.subscribe(..., Delivery::Direct, refresh_all)` next to `follow_library_changes` (`program_screens.rs:382`). `ProfileHost::on_path_renamed` exists (`library_host.rs:168`). Not checked: whether a "dirty/saved" notice for the open profile exists (grep only showed ProfileChanged/BindingsChanged).

## 5. Opening
- Home -> Library: `qml/Main.qml:1343 openDeviceLibrary(deviceName, guid, action)` -> `qml/device_library_open.js:9 openDeviceLibrary` -> `WindowDeviceLibrary.qml` `openOn(name, guid, action)`; action "" | "copy" | "swap" | "output". Callers: Main.qml:1668, :2279, :2769; card menus `qml/StatusCard.qml:724-728`. Model helpers to find the row: `findDevice(name,guid)` (`device_library_window.rs:1301`).
- Library -> main window: `device_library_open.js:toMain(action, target)` -> `Main.qml libraryAction` (deleteDevice, moduleSetup, deviceMappingEditor, home). **No "editBindings" action exists** — add one.
- Device Bindings for a device: `qml/Main.qml:606 openDeviceBindingsNow(card)` (needs a card map: `_moduleModel.cardMap(slug)` / `_cardForGuid(guid)` :640, also `uiState.setCurrentDevice(guid)`, `setCurrentTab("physical")`, `setCurrentRoom("configuration")`); guarded by `leaveDisplayThen` (unsaved page prompt) as in `openLogicalDevice` (:595-603). A new `libraryAction("editBindings", target)` can call it with `_root._cardForGuid(target.guid)`; `deviceTarget(key)` (`device_library_window.rs:1356`) already supplies `slug, guid, name`.

## 6. Faults / dead code
1. `backends/device_library.rs`: `fn bad_args` defined (~:143) and silenced by `let _ = bad_args;` in `Backend::call` (~:600): dead code.
2. `device_library.rs` `"track"`/`"untrack"` always return `Null` (comment says nothing to list): `model.rs track/untrack :582-598` do work for nothing (dead round trip) per thread start.
3. `library_owners.rs:209 has()` is a hard-coded name list; `"library","profiles","copy","swap"` appear unused by ui (only history/forget/vjoy_ids/undo_change are asked in `device_library_ops.rs:122,~270`). Not verified exhaustively.
4. `library_host.rs:15-19` header says RUST-LIBRARY-PROFILE-OPS "waits for the store's folder rules, which no Rust owner has yet" — stale; `LibraryStore` implements them (library_store.rs:772-1425).
5. `library_owners.rs:577` `plan_swap(first, second, parts, paths)` calls `host.plan_swap(world, first, second, paths, parts)`; host signature is `(profiles, parts)` (library_host.rs:417). Consistent but argument order differs between the two layers (trap for edits).
6. `backends/device_library.rs` `set_settings` builds `default_parts` via `texts(&[values["default_parts"].clone()],0)` (indexing panics if the key were removed between `get` and index; safe today).
7. `get_details` does disk work (unzips a `.gmap` in `photo`) on a QML property read on the Qt thread, uncached across `changed` emissions except via `photos` map (cleared at refresh).
8. `setup_details.bindings` is only strings; no data for a bindings list. `import_pack` takes no stick/target.
9. `save_setup` hard-codes `own=true, reason="", parts=None` (`library_host.rs:439`); `description` and a user "name" are not carried (name passed is the DEVICE name, `device_library_model.rs:855` `st.lib.target(&key)`); description exists only via `describe(key,text)` after save.
10. `history_cleared`/`refresh_all` use a global `LIVE` list; handles of closed windows are dropped lazily (fine).

## 7. What must change/add (for D-LIB-CONFIGS)
New backend methods (each = trait method in `LibraryOwners`, a match arm in `call_inner`, an `AppLibraryOwners` delegate, a `LibraryHost` method, core support), and a model invokable + `ops.start`:
- **details extra keys** in `setup_details`/`device_details`: `active` (bool: this setup is the stick's current one), `diff`/`edited` (module file / open-profile bindings changed since saved), `needs` (what Make Active would replace: modes, missing sticks), `activity` (history). Requires owners to give per-setup current-vs-pack comparison: new `LibraryOwners::setup_state(key) -> {active,edited,needs,modes}` and `Reads` entry (ui `Reads` trait :649) with cache cleared in `refresh`. Mark `active` must live in the Library's device JSON (core `SetupRow` + `setup_json`), since rows are built from it.
- **bindings list**: `bindings(key) -> [{mode,input,label,action...}]` (read the pack's profile, `core::library_profiles`), and map document with image paths: `device_map(key) -> {document, images[abs paths]}` (reuse `take_photo`'s extraction, library_owners.rs:169, extend to all pictures; `file_url` model fn :1267 exists). Both lazy, read on a program thread, not in `get_details`.
- **compare**: `compare(key, other_key|"current") -> {rows:[{input,mode,a,b}]}`.
- **save with name/description**: `save_setup(name,guid,paths)` -> `save_setup(deviceName,guid,paths,configName,description)`; pass through `LibraryBuild::save_setup`/`keep` (core) instead of `""`/default; model `save_to_library(key, paths)` :846 gets extra args; 40-char short name rule.
- **import onto a chosen stick with edited texts**: `import_pack(path)` (owners:430) -> two steps: `plan_import(path) -> {device, name, description, candidates:[sticks]}` and `import_pack(path, targetName, targetGuid, name, description)` (core `Library::import_pack(file_name, stem, data)` takes none).
- **make active with unsaved-edit choice**: `restore_to_stick(key, choices)` exists (:561; plan `plan_restore`); add `choices` key e.g. `edits: "saveNew"|"replace"|"discard"` handled in core `Copier::restore_to_stick` and an `edited(key)` answer in `plan_restore` (add key to `plan_of_copy`).
- **refresh on bindings change**: subscribe `BindingsChanged`/`ProfileChanged` -> `refresh_all` (section 4).
- **Autosaves foldable child**: `rebuild` rows (`device_library_window.rs:844`) must emit a group row (`kind:"autosaves"`) per device and drop the `"autosaves"` filter / View item (`FILTERS`, `filters_map`:1081; `is_autosave`:397).
- **Edit Bindings**: new `libraryAction("editBindings")` (section 5); stored one needs Make Active first (model flow), and "saved back to Library" needs a new save-back/replace step (above).
- New tests: window `tests.rs`, `ui/.../device_library_ops/tests.rs`, `app/.../library_owners/tests.rs` pin current row/details keys (checked only by name, not read).
