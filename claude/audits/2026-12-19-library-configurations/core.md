# A-CORE: Device Library core, function by function (2026-12-19, read only)

Files: `native/crates/core/src/library.rs` (L), `library/record.rs` (R), `library/move_to.rs` (M), `library_json.rs` (J), `library_made.rs` (MD). All paths below are under `native/crates/core/src/`. Not checked: the QML/UI side, `library_copy.rs`/`library_swap.rs` internals beyond the lines named, every test file.

## 1. The exact `library.json` shape

Read: `Library::load` L:889 (via `LibraryFile::read`, `stores.rs:453`); written whole by `Library::save` L:930 (`LibraryFile::write`, `stores.rs:459`, pretty JSON). `load` starts from `empty_doc()` (L:520) and overlays every key found, so **unknown top-level keys survive** (`stores.rs:1909` test pins a `future` key). Records and setups are kept as raw `serde_json::Value` and only edited key by key, so unknown keys inside a record or setup also survive every edit that does not rebuild the object (all of them except `keep_setups`/`import_pack`, which create new objects).

Top level (`empty_doc` L:520):
| key | shape | writer | reader |
|---|---|---|---|
| `format` | 1 (`FORMAT` L:85) | `empty_doc` only | nobody checks it (`LibraryFile::format` `stores.rs:464` unused here, not checked elsewhere) |
| `settings` | `{keep:int>=1 (default 10), default_parts:[PARTS]}` | `set_settings` L:990 | `settings()` L:965, `apply_limits` L:2205 |
| `devices` | list of device records | `record` L:1262, `pack_record` L:1297, `keep_setups`, `import_pack`, rename/describe/keep/delete | `view` L:1062 etc. |
| `lastChange` | null or `{op, autosaves:[setup keys], label, at, undone, detail?{made:{logical,osc,oscTargets,modes,files}}, open?}` | `set_last_change_open` L:1742 (callers `library_copy.rs:2911`, `library_swap.rs:911`) | `last_change` L:1812, `apply_limits`, `Made::of_change` (MD) |
| `seen` | `{<stored guid key>: iso}` | `note_seen` L:1699 | `view` L:1214 |
| `profileRenames` | `[{from,to,at}]`, newest 50 | `note_profile_renamed` L:1777 | `profile_renames_since` L:1800 |

Device record (created L:1262 / L:1297): `key` ("dev-xxxx" or `library_device_key`), `name`, `ownName`, `description`, `guid`, `kind` ("setup" | "pack" | "deleted"), `seen` (iso), `setups` (list). Writers: `record`, `pack_record`, `keep_setups` (sets `ownName` if missing, `kind`/`name` when mark_deleted, `seen`), `rename_unlocked` (`name`), `describe_now` (`description`). Readers: `readable_record` L:635 requires non-empty `key` and string `name/ownName/guid/description/seen/kind`.

Setup (created `keep_setups` L:1925-1957, `import_pack` L:2118-2133): `key` ("set-xxxx"), `name`, `description` (always "" from keep_setups; the file's `note` from import), `created` (iso, = save/import time), `origin` ("user" | "autosave" | "pack"), `own` (bool), `reason`, `holds` (subset of HOLDS), `profiles` ([{name,path,modes,actions}]), `vjoys` ({n: inputs}), `file` (relative `<Device>/<Name> <stamp>.gmap`), `history` ([{at,text}] own log), and for autosaves `covers` + `moduleFile`. `readable_setup` L:618 needs non-empty `key`, string `file`, list/falsy `holds/profiles/history/covers`, dict/falsy `vjoys`. `setup_out` L:654 copies **only these known fields** into `SetupRow` (L:439); `setup_json` (J:24) adds nothing else. So a new key is stored and survives, but is invisible to the window until added to `SetupRow` and `setup_json`.

## 2. Tables (function, line, what, callers, side effects)

### library.rs
Callers are real greps in `native/crates` (outside tests). "lock" = `self.lock` mutex; "act" = a History entry via `fs.action`.

| fn | line | what | callers | side effects |
|---|---|---|---|---|
| collapsed / clean | 91 / 100 | whitespace-collapse (lower / keep case) | everywhere in L, `library_copy` | none |
| pack_file_name / file_name | 106 / 134 | name to a file-safe name, cut to 80 (`NAME_MAX`) | `unique_pack`, `own_dirs` | none |
| short_id | 145 | 8 alnum chars of a guid | `shown`; `ui/device_library_window.rs:310` | none |
| truthy, st, st_or, is_list_or_falsy, is_dict_or_falsy | 156-186 | Python-style value helpers | L, duplicated in R:~620 | none |
| LibraryFs trait / LibraryRoot / DiskFs | 193-345 | folder access; atomic write (temp file, N counter) | `app/library_wiring.rs`, `library_store` | files |
| LibResult::good/bad | 411/418 | answer builders | all | none |
| empty_doc | 520 | blank document | load, merged_list | none |
| devices_of/devices_mut/setups_of/setups_mut | 532-562 | raw list access, creating a missing list | all | none |
| find_setup / find_record | 567 / 579 | index by key | edit fns, `pack_*` | none |
| match_record | 587 | record by id, else by name (kind pack rules S70) | `record`, `view` | none |
| readable_setup / readable_record | 618 / 635 | skip unreadable entries (logged in `view`) | `view` | log |
| newest_first | 648 | sort by `created`, later index first on ties | `view`, `apply_limits` | none |
| setup_out | 654 | raw setup -> `SetupRow`; `holds` ordered by HOLDS; `pack` shown as full path | `view`, `keep_setups`, `import_pack` | none |
| parse_iso | 705 | "YYYY-MM-DDTHH:MM:SS" parse | `tidy_preview` | none |
| write_and_read_back | 747 | writes a pack, reads it back (and the entry bytes), removes it if bad | `write_pack` | file write/remove |
| Library::new | 790 | builds; key = sha1(nanos, counter, pid)[..8] with prefix | `app/library_host`/wiring | none |
| with_recorder/with_offset/with_utc/with_keys | 818-858 | builders (last three tests only; `with_utc`, `with_keys` no non-test caller) | | |
| changing | 825 | one act + `fs.name(titles)` | set_settings, describe, keep, delete_inner, delete_many, tidy | History entry |
| changing_together | 836 | whole closure = one entry; non-empty answer = `take_back` (restores list and files) | `app/modules_world/store_calls.rs:99` | History entry or rollback |
| local_now / iso / stamp | 863-889 | clock in local offset; stamp "YYYY-MM-DD HHMMSS" for file names | many | none |
| load | 889 | read+parse list, damaged => `Fail::Damaged` (never overwritten) | everywhere | none |
| list_error | 914 | "" or the damaged text | `library_build.rs:68`, `keep_setups` | lock |
| read | 923 | `load` or empty doc (logged) | readers | log |
| save | 930 | writes `library.json` inside an act | edit fns | file write (noted for History) |
| editing / editing_unlocked | 941 / 1679 | lock+load+closure+save | edit fns | file write |
| settings | 965 | keep (>=1) and default_parts | `app/library_owners.rs:281` | none |
| set_settings | 990 | writes settings, then `apply_limits`, removes dropped autosave files after the list is written | `library_owners.rs:301` | list, pack removals; own entry |
| devices / device / find_device | 1032-1043 | rows under the lock | UI model, `library_copy`, `library_build:160` | none |
| view | 1062 | joins records + set-up modules + connected sticks + built-ins; sorts built_in last then name | `devices` | none |
| record | 1262 | record for device, created when missing (kind "setup") | keep_setups, rename, describe | in-memory |
| pack_record | 1297 | new "pack" record (Not connected device from an import); **pub, no caller outside L** | import_pack | in-memory |
| own_name | 1333 | device's own name (module, plugged, record) | `library_build:47`, `library_copy`, `library_swap` | none |
| shown | 1364 | name for messages; twin gets `[SHORT]` | `library_build:59`, copy | none |
| rename / reset_name / rename_or_reset | 1399-1415 | device: alias via `env.set_alias` first; setup: `rename_unlocked` | `library_owners.rs:407/411`, `ui/backends/device_library.rs:430` | Home card alias, folder, list; entry with `name` side |
| put_name_back | 1495 | History restore of a rename | restore_history | alias |
| rename_unlocked | 1536 | setup: sets `name`, **`own`=true**, adds history line; device: sets record `name` | rename_or_reset | list |
| describe / describe_now | 1577 / 1581 | description of device or setup (**sets setup `own`=true**) | `library_owners.rs:415` | list |
| keep / keep_now | 1619 / 1623 | autosave -> `own`=true (origin stays "autosave"); refuses non-autosave | `library_owners.rs:419` | list |
| add_history / history_line | 1655 / 1666 | line in setup's own log, quiet (no History entry) | `library_build:438`, `library_copy:2032,2186` | list |
| note_seen | 1699 | `seen[guid]=now`, quiet | `library_owners.rs:310` | list |
| set_last_change(_open) | 1729 / 1742 | writes `lastChange`, quiet | copy, swap | list |
| note_profile_renamed / profile_renames_since | 1777 / 1800 | rename log (50) | `library_host.rs:174`, `library_copy:2849` | list |
| last_change | 1812 | reads `lastChange` | `library_owners.rs:403`, copy | none |
| unique_pack | 1822 | `<file_name(device)>/<file_name(name)> <stamp>[ n].gmap` | keep_setups, import_pack | none |
| write_pack | 1839 | `write_and_read_back` on a program thread (`background`), noted for History first | keep_setups, import_pack | pack file |
| remove_files | 1849 | removes packs ignoring errors | many | file removal |
| keep_setups | 1861 | THE save path: writes packs, then appends setups to the device record, saves, reads back, then applies the autosave limit | `library_build.rs:86` (and tests `library_copy`) | packs, list; entry titled `title` |
| import_pack | 2025 | reads the .gmap head, finds device by id (else name if no id) else new "pack" device, writes a copy, appends setup origin "pack" | `app/library_owners.rs:466` | pack, list |
| autosave_plan | 2185 | trigger check, reason, parts | `library_build.rs:132` | none |
| apply_limits | 2205 | autosave limit (section 3) | set_settings, keep_setups | in-memory; returns files to remove |
| delete / delete_inner / delete_now | 2265-2293 | setup: removes it and its file; device: refuses built-in / connected; module-owning device keeps the record but loses setups | `library_owners.rs:470`, delete_many, tidy | list, pack, empty folders |
| drop_empty_folders | 2269 | removes empty own folders | delete_now, restore_history | folders |
| removal_plan / remove_device / remove_folder | 2385-2432 | plan; remove device (folder first, then list) | `library_owners.rs:398,473` | **device folder removed before the list is edited** |
| delete_saved_setups | 2449 | clears setups of a connected/set-up device | `library_owners.rs:478` | list, packs |
| delete_many / _now | 2467 / 2472 | one entry, setups first, refusals collected | `library_owners.rs:481` | as delete |
| tidy_preview / tidy / tidy_now | 2524-2565 | autosaves older than N months, empty deleted devices | `library_owners.rs:490,494` | as delete |
| restore_history | 2612 | History restore: name, packs (kept copies), list text merged by `merged_list` | `app/history_host.rs:758` | files, list, entry |
| size_bytes | 2737 | size of list + own folders | `library_owners.rs:395` | none |
| search | 2760 | tags + text over device name/description and setup name/description/reason/holds/profile names+modes/vJoy | `library_owners.rs:391` | none |
| pack_bytes / pack_read / pack_path | 2819 / 2828 / 2840 | the setup's file | copy, build, `search_index.rs:535`, `library_owners.rs:170` | none |
| py_int, built_in_refusal, plugged_in, part_label | 2864-2900 | helpers; `part_label` has **no caller outside L** | | |
| OsStyle, os_strerror, winerror_*, getaddrinfo_text, os_error_class/text(_paths) | 2900-2985 | Python-style OS error texts; **not Library code** but used by `module_folders`, `os_win/http.rs`, `osc_net.rs`, `profile_host.rs`, `helper/drivers.rs` | | |
| inside, own_dirs | 2990 / 2999 | rel path safety; device folders the Library made | restore_history, size_bytes, `move_to.rs:136` | none |
| keyed, keyed_slot, key_of, merge, merge_keyed, merged_list | 3023 / 3039 / 3121 / 3170 | three-way merge of the list for History restore; `merged_list` is pub with **no caller outside L** | restore_history | none |
| Steps (new, clear, note, undo_text, redo_text, run, undo, redo) | 3257-3400 | session Undo/Redo stacks over History entries | `app/library_owners.rs` (not checked) | History restores |

### library/record.rs
| fn | line | what | callers | side effects |
|---|---|---|---|---|
| HistoryRecorder::keep_file/record/restore_title | 40-57 | forwards to `History` (weak) | RecordingFs | History entry (area "modules", kind "library") |
| NameChange::side | 105 | entry `name` side json | finish | none |
| RecordingFs::new/set_recorder/recorder/restore_title | 147-176 | construction, recorder access | Library | none |
| gate | 187 | one owner thread, re-entrant, logs after 10 s wait | action, rename | blocks |
| action | 224 | nested act; outermost writes entry on drop | all changes | History entry |
| name | 249 | adds result titles to the act | `changing` | none |
| noting / with_act / list_text / kept | 250-300 | state helpers; `kept` copies pack bytes into History | note_* | History kept files |
| note_list / note_file | 320 / 335 | list text / pack as before the first write | RecordingFs write/remove | History kept files |
| undoable / take_back | 362 / 370 | keep bytes to roll a whole act back | `changing_together` | files, list restored |
| note_name / for_step / note | 410 / 423 / 429 | rename side; step thread notes | rename, write_pack | none |
| finish | 437 | builds entry (before/after: files, list `text`, `name`); skips when nothing changed or quiet | Action drop | `recorder.record` |
| LibraryFs for RecordingFs | 535-580 | every write/remove noted first | all | |
| truthy, text_of, records, devices_changed | 578 / 589 / 599 / 617 | subject `devices` of an entry (guid,name of records changed) | finish | none |

### library/move_to.rs
Library::move_to M:210 (only public fn; caller `app/library_wiring.rs:713`): refuses a target inside the Library folder or holding another `library.json`; copies on a program thread (`background`, no lock), then a second `sync` under the lock, `remember(target)` (settings), `root.set`; failure undoes only what it copied (`undo_copy`); then old own files go on a thread (`remove_own`). Helpers: key_of 31, is_inside 36, below 51, copy_with_time 70, sync 80, undo_copy 109, own_files 131, remove_own 163, start_removal 187, removal_failure_text 192, after_switch 198. Side effects: folders, settings, `library.json` copied; **no History entry** (not checked whether the caller adds one). Nothing here touches a record or setup key.

### library_json.rs
`setup_json` 24 (one setup -> keys key, device, name, description, created, origin, own, reason, holds, profiles, vjoys, pack, history, covers?, moduleFile?), `device_json` 47 (adds `setups` array), `removal_json` 64, `profile_json` 75, `result_map` 86, `LibResult::json` 102, `OpResult::json` 109. Callers: `ui/src/backends/device_library.rs:24,440,444,464,422` (not checked: where `device_json`/`profile_json` are called). Pure; no side effects. Note the module doc still says "saved setup".

### library_made.rs
What a Copy/Restore made outside the stick, kept in `lastChange.detail.made` so Undo works after a restart. `Made::of` 108 (caller `device_pack.rs:4449`), `add` 138, `detail` 165, `of_change` 195 (caller `library_copy.rs:3052`), `used_by` 237, `take_back` 294; helpers `named` 68, `mark` 81 (sha1), `device_folder` 86, `texts` 92, `control` 370, `say_stays` 380, `MadeFile::id` 40, `Made::is_empty` 102. Side effects of take_back: deletes Logical Device/OSC rows and targets, restores or deletes files in device folders, saves OSC/logical. No setup or device record key is read or written here, so none of the redesign changes touch it.

## 3. The autosave limit and origin / own / reason / kept

- `settings.keep` default 10 (`DEFAULT_KEEP` L:75), minimum 1 (`py_int(..).max(1)`, L:2212, L:995). Per device record, not global.
- `apply_limits` L:2205: candidates are setups with `origin=="autosave" && !own` (L:2240). Sorted newest first (`newest_first`), those beyond `keep` are dropped (L:2247) unless their key is in `keep_keys` (the ones just made) or in `lastChange.autosaves` (L:2217-2224) — the change Undo needs. Dropped setups' `file`s are removed after the list is written (`set_settings` L:1027, `keep_setups` L:2005).
- Run when: `keep_setups` after the new packs are read back (L:1990-2005), and `set_settings`. Never on import, rename, delete.
- `origin`: "user" (own save), "autosave" (program), "pack" (import). `own`: true for user saves; becomes true for an autosave by `keep` (L:1623), by rename (L:1556), by describe (L:1594). A "kept" autosave keeps `origin="autosave"` and `own=true`, so it escapes the limit and Tidy (`tidy_now` L:2582 allows only `autosave && !own`). `reason`: only stored when not own (L:1930); an autosave's `reason` is its title ("Autosave: <trigger text>"). `covers`/`moduleFile` only for autosaves (from `device_zip.rs:2306`). `"pack"` setups are never touched by the limit or Tidy (because origin != "autosave").
- Name of a saved setup: `keep_drafts` (`device_zip.rs:2281`) picks first non-empty of `req.name`, autosave reason, profile file stem, device name. `library_build.rs:76` always passes `name: ""`, so **the save path cannot take a name from the user today**; `description` is always "" at save.

## 4. Undo, Redo, last change, History restore and extra keys

- Every change runs in an act (`RecordingFs::action`, R:214). On drop `finish` (R:437) writes one History entry with `before`/`after` = `{files:[{file,exists,keptFile}], text:<whole library.json text>, name?}`. So the **whole list text is recorded** before and after; any new key is recorded automatically.
- `Steps` (L:3257): `note(since, title, undo, redo)` takes the History entries recorded since `since`; `undo`/`redo` call `HistoryPort::restore` (History's Restore, which calls `Library::restore_history`, `app/history_host.rs:758`) unless a step has its own functions (Copy, Swap, vJoy output, Restore).
- `restore_history` L:2612 puts packs back (`keptFile` copies), then merges the list: `merged_list` L:3170 → `merge` L:3039 is a **three-way merge on the JSON tree** (now, was, to): objects merged key by key over keys in `was ∪ to`; arrays whose items all have `key` are merged per item (`merge_keyed`); a value changed since (neither was nor to) stays. Later changes stay.
- Extra keys: a new key on a device record or setup (`active`, `madeBy`, `exportedAt`, `imported`) survives edit functions (raw Value), is stored in History's before/after, and is merged per key by Undo/Redo. **Risk for `active`** (one at most per device): undoing an old entry that set `active` on setup A merges A's flag and others' flags independently; a later move of `active` to B leaves B true (changed since) and A true again → two actives. A repair step after `restore_history` (or deriving the one active from a single device-level key such as `activeSetup: <key>` on the record) avoids this. A device-level key is merged as a plain value (one winner) — safer.
- `lastChange`: separate, written quiet by copy/swap (`set_last_change_open`), holds `autosaves` that `apply_limits` protects; `undone` flag. Not used by save/import/rename. The window's Undo (Steps) does not read it for ordinary changes.
- Deleted setups: History restore re-creates the list entry and file (kept copy). A replaced-in-place setup will need the old pack noted: `write_pack`→`for_step`→`note_file` does that for any file under `fs` (R:423), so replacing a pack through `self.fs` is undoable with no change to R.

## 5. Faults, dead code, doubts

1. `library.rs:2418-2431` `remove_device`: the device's folder is removed (`remove_folder`) **before** `delete_inner` edits the list; if the list save then fails the packs are gone and the entries remain. The folder removal goes through `env`, not `RecordingFs`, so it is probably not in the History entry (not checked in `library_store`).
2. `library.rs:1536-1560` `rename_unlocked` makes a renamed autosave `own` (documented, but it also happens in `describe_now` L:1594) — a side effect of every name or description edit; the new design must decide whether that stays.
3. `library.rs:1402`: an empty setup name is refused ("Type a name."), same function renames devices; the optional name needs a setup-only branch (empty allowed).
4. `library.rs:2538-2545` `tidy_preview` calls `self.read()` (parse of the whole list) inside the loop for every old autosave: O(n²).
5. Dead / misplaced: `pack_record` (L:1297, pub, only used inside L), `merged_list` (L:3170, pub, only inside L), `part_label` (L:2888, used only by `search`), `with_utc`, `with_keys` (tests only), `MAX_PROFILE_RENAMES` outside L not used; OS-error helpers L:2900-2985 are not Library code and are imported from `gremlin_core::library` by five other crates.
6. `library.rs:2118` an imported setup is named by the file stem, `created` = import time; the file's `exportedAt`, `app`, `madeBy` are not stored (`madeBy` only goes into `reason` text, L:2112-2117). The profile entry has `name:""`, `path:""` (L:2122).
7. `library_json.rs:1-5` and many strings still say "saved setup": "Renamed saved setup", "Edited the description of saved setup" (L:1553, L:1593), "Deleted saved setup", "Deleted the saved setups of", `plugged_in` L:2883 ("Clear Setup… or Delete Saved Setups…"), `built_in_refusal` callers' labels "Delete Saved Setups", "Only an autosave can use Keep This Autosave." (L:1632), keep_setups title (`library_build.rs:62` "Saved … to the Device Library"). Glossary rename touches each; tests pin many (not checked).
8. `move_to.rs` writes no History entry and has no rollback of `remember` if `root.set` could fail (it cannot; low risk).

## 6. Changes the redesign needs, by function

Common: add keys to `SetupRow` (L:439) + `setup_out` (L:654) + `setup_json` (J:24) + the UI backend/model (not checked) + `DeviceRow` for any device-level key. `readable_setup` (L:618) needs no change (unknown keys allowed). Search (L:2760) must add the new fields to its words if they should be searchable.

| need | functions to change | risks |
|---|---|---|
| `active` mark, one per device | new `Library::make_active(setup_key)` (+ clear others in the same record, in ONE act); `keep_setups`/`import_pack` must never set it; `delete_now` L:2293 (deleting the active one must clear the mark; autosave Make Active must not be dropped by `apply_limits` L:2205 — add active keys to `kept`); `tidy_now` L:2565 (refuse active); `restore_history` merge L:3039 (two-active repair, see section 4); `view` L:1062 (expose) | Undo produces two actives unless a device-level key or a repair is used; limit could delete an active autosave |
| optional name (<=40, date when empty) + description | `rename_or_reset`/`rename_unlocked` L:1415/1536 (empty allowed for setups, clean + cut to 40 chars), `describe_now` L:1581; the date shown is `created` (UI) or a new `shown_name` in `SetupRow`; `keep_drafts` (`device_zip.rs:2281`) and `library_build.rs:76` (`name: ""`) so Save takes a name; `unique_pack` L:1822 uses the name in the file name, so an empty name needs a fallback ("Configuration"); `search` L:2760; `tidy_preview` L:2549 label uses `setup.name`; History titles L:1553, L:1593, L:2288 | `name` is currently both file name source and title; 40 vs NAME_MAX 80; existing titles/tests pin text |
| `madeBy` | `import_pack` L:2025 (store `madeBy` on the setup instead of only in `reason`), `SetupDraft` L:481 + `keep_setups` L:1925 for own saves (made by = the user's name setting, not checked), `SetupRow`/`setup_json`, `search` | `reason` text for pack origin is shown today; keep or replace |
| `exportedAt`/`created` from the file plus the import date | `import_pack` L:2025-2133 (read `exportedAt` from `head` like `said("madeBy")` L:2063; store `created` = exportedAt, `imported` = now); `newest_first` L:648 sorts by `created` — an old export would sort below newer saves, decide whether list order uses `imported`; `tidy_preview` L:2538 and `parse_iso` L:705 use `created` to age autosaves (autosaves are unaffected, only "pack" has this) | sort order and "newer than" checks |
| import onto a chosen device | `import_pack` L:2025: add a `target_device: Option<&str>` (device key); replace the `target` closure L:2084-2095 (match by id/name) by that key via `find_record`; keep the old id match as default; `app/library_owners.rs:466` and `ui/backends/device_library.rs:459` pass it | S35/S70 (twins) rules: a pack made for another stick's id lands under the chosen device; its `guid`-bound parts (module/vJoy ids) are not rewritten — not checked whether Make Active needs that |
| save with name and description | `keep_setups` L:1861 (`SetupDraft.name` already; add `description`, set at L:1927 instead of ""), `KeepRequest.name` (`device_zip.rs:2217`), `library_build.rs:40-80`/`save_setup` L:100 | the History title uses the device name only |
| replace an existing setup's contents in place | new `Library::replace_setup(key, draft)`: write the new pack with `write_pack` (noted → undoable), update `file`/`holds`/`profiles`/`vjoys`/`created`?/`history`, keep `key`,`name`,`description`,`active`; remove the old `file` after save (cf. `delete_now` L:2347) | the pack file name derives from name+stamp: write the new file and delete the old one in one act; `lastChange`/Steps may point at the old key (kept, because the key stays); the autosave `covers`/`moduleFile` must be dropped or kept deliberately |
