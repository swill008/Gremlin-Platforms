# A-PACK: what the device-file (.gmap) code does, before the Library redesign (2026-12-19)

Read-only analysis (no cargo, no build, no run). Files read: `native/crates/core/src/device_zip.rs` (2359 lines), `device_pack.rs` (4501), `device_pack/{describe,export,facts,new_device,sounds,undo}.rs`, `imported_setup.rs` (628), `share_file.rs` (151). Paths below are relative to `native/crates/core/src/` unless they start with `native/`. "Callers" come from `grep` over `native/crates` with test files left out; a caller is given by file, and by line where one is named. Everything marked "not checked" I did not read.

Reading depth: `device_zip.rs` and `facts.rs` were read nearly whole. The `describe.rs`, `export.rs`, `new_device.rs`, `sounds.rs`, `undo.rs`, `imported_setup.rs` and `share_file.rs` tables come from the signatures and their doc comments plus the bodies of the functions named in the text. Many function bodies in `device_pack.rs` (`merge_module` 2889-3266, `apply_wires`/`wire_steps` 2411-2630, `changes_nothing` 3355-3511, `undo_import`) were not read line by line; their rows give the doc-comment meaning only.

## 1. What is inside a .gmap

A .gmap is a zip. The label file is `gmap.json`. There is no file called `device.gmap`. Names are the constants at `device_zip.rs:38-47`.

| Member | When present | Source |
|---|---|---|
| `gmap.json` | always | `gmap_members_report` `device_zip.rs:1798-1955` |
| `module.json` | when the device has a module file (a damaged file goes in byte for byte, only when `keep_damaged`) | same |
| `pictures/<file>` | every picture the module names, sorted by name (`device-photo.png` is the bottom-background composite, const `DEVICE_PHOTO`) | `carry_pictures` 1649 |
| `bindings/wires.json` | when wires were given | `bindings` 1589 |
| `sounds/<file>` | each sound the actions play (the actions are rewritten to name `<device>\sounds\<file>`) | `carry_sounds` 1955 |
| `bindings/outputs/<slug>.json` and `bindings/outputs/<slug>/pictures/<file>` | one per vJoy or pad the wires send to, when its output module is found | `output_module_of` 1625 |
| `exact/...` | autosaves only: the whole device folder as it was | `build_setup` 2070 with `with_folder` (`library_copy`) |
| `template.json` | only in `.gtemplate` files, not in a .gmap | `device_zip/template.rs` (not read) |

**`gmap.json` keys**, in this order (`device_zip.rs:1825-1844`):
- `format`: "gremlin-device"
- `version`: 1
- `device`: the shown name
- `deviceName`: the device's own name
- `id`: the `id_key`, a 32-hex id
- `direction`: "source" or "dest"
- `exportedAt`: `env.now_iso()`
- `app`: the program version
- `parts`: a list of "folder" (a module file exists) and "bindings" (wires given)
- `madeBy`: the author
- `note`: free text
- `modes`: the mode names, set from the wires; `[]` otherwise
- `damaged`: only for a damaged module file, holding the reason text.

**Dates and texts a .gmap carries:**
- The only date is `exportedAt`. On reading, `read_zip` (`device_pack.rs:1017`) cuts it to its first 10 characters as `pack.exportedOn`.
- The only free texts are `madeBy` and `note`. `read_zip` renames them `author` and `note`.
- A configuration's own name, its description, its `created` date and its history are NOT in the file. They live in the library's `library.json` record (`library.rs:1895-1925`). That record has `key`, `name`, `description` (empty on a user save, the file's note on an import at `library.rs:2137-2165`), `created`, `origin`, `own`, `reason`, `holds`, `profiles[{name,path,modes,actions}]`, `vjoys`, `file`, `history[{at,text}]`, and for autosaves `covers` and `moduleFile`.
- So Export of a stored configuration cannot carry its name or description unless the caller puts them in `note`. Not checked: what `library_build`/`library_copy` do at export.

**`bindings/wires.json`** (built in `collect_wires_report` `device_zip.rs:1329`, trimmed by `bindings` 1589):
- `modes`: `[{name, lines: [text], inputs: [xml text]}]`. `lines[i]` and `inputs[i]` go together. A line is a sentence such as "Button 3 → vJoy 1 B2 + vJoy 1 X". It is only the fallback: the importing PC works out its own wording.
- `actions`: `[xml text]`, each action block written as Python writes it (through the `gmap_write` hooks).
- `outputs`: `["vJoy 1", "Xbox 1"]`.
- `tree`: `{mode: parent_mode_or_""}`.
- `osc`: `[{uid,...}]`, only when non-empty.
- `oscTargets`: `[{id, name, host, port}]`, only when non-empty.
- Not stored: the per-input "friendly name" and the device name. The friendly names are in `module.json` (`claim.friendly`).
- `device_pack.rs:947 wires_problem` is the validity check.

**`module.json` keys** (from `describe.rs`, `contents` `device_zip.rs:2127` and `device_pack.rs`; not a full schema):
- `device`, `direction`, and `pack{}` (put in on read only).
- `claim{buttons, axes, hats, keys, keysChosen, friendly{...}}`. `friendly` keys are `"button:3"`, `"axis:1"`, `"hat:1"`, `"key:<id>"` and `"osc:<uid>"` (`device_pack.rs:56-57`).
- `layout`, `deviceImage`, `nodes` (map chips with `kind`, `hwId`, `src`, `members`...), `view`, `ui{viewPct, printArea, print, gridSize, paper...}`, `groups` (Device Bindings layout), `inputs` (OSC rows, which makes axes "numbered"), `server` (OSC), and `calibration`.
- `calibration` is `{"<axis number>": [min, ?, ?, max, inverted?]}`. Element 0 and element 3 are shown as "X Axis: a to b, inverted" (`describe.rs:169-205`). The meaning of elements 1 and 2 was not checked.
- `boundGuidLocal` and `boundName` are removed on export (`device_zip.rs:1914-1915`).

## 2. Function tables

Callers use short names: lib = `library.rs`, lbuild = `library_build.rs`, lcopy = `library_copy.rs`, ui = `native/crates/ui`, app = `native/crates/app`.

### 2.1 `device_zip.rs` (no disk and no UI: the app gives it `GmapEnv`/`WireEnv`)

| Function | Line | What it does | Real callers | Side effects |
|---|---|---|---|---|
| traits `WireEnv`, `GmapEnv`, `HookEnv` | 94-215, 146 | what the wires and the build read from outside (vJoy module names, claim, OSC, keys, module bytes, pictures, folder files) | the app implements them | none |
| `truthy`, `str_of`, `dumps_indent2`, `dumps_indent`, `entry_json` | 217-260 | Python truthiness, str(), JSON text with indent 2, final newline, `ensure_ascii` | everywhere | none |
| `is_outside_ref`, `last_name`, `picture_ref`, `normal_ref`, `picture_name` | 262-320 | picture reference forms (`pictures/<file>`) | `module_pictures`, `library_store`, `describe`, `history_host` | none |
| `layer_refs_of`, `layer_refs`, `device_image_ref`, `device_photo_ref`, `is_background`, `has_visible_background`, `named_refs_with`, `replace_strings`, `normal_doc_with` | 321-452 | which pictures a module document names, and rewriting them to the file's names | `library_store`, `module_pictures`, `template.rs`, ui `device_map` | none |
| `braced_guid`, `guid_like` | 453-480 | id spellings | `new_device.rs`, `device_pack.rs` | none |
| `mode_name` | 484 | "" becomes "Default" | `device_pack.rs`, `undo.rs`, `library_copy.rs`, many | none |
| `action_id`, `uuid_matches`, `ids_in`, `block_text` | 494-554 | an action block's id and the ids it names | `only_modes` | none |
| `only_modes` | 556 | wires cut to the chosen modes: modes, tree, reachable actions, OSC rows | `gmap_members_report` (1848) only | none |
| `guid_hex` | 650 | 32 lower-case hex of any guid spelling | `export.rs`, `collect_wires_report` | none |
| `property_text`, `axis_short`, `xbox_short`, `vjoy_target`, `vjoy_label` | 657-745 | short words: "vJoy 2 X", "(no output module)", "(not claimed)" | `collect_wires_report`, `wire_dests` | none |
| `action_library`, `wire_dests` | 746, 757 | the file's actions by id; where an input's actions send to ("vJoy 2 X", "Xbox 1 A") | `describe.rs` (wire_lines 409; the library at about 1187) | none |
| `xbox_label` | 776 | "Xbox 1 A" | same | none |
| `container_names`, `hat_directions`, `chain_number`, `reorder_slots`, `typed_property`, `bool_text`, `xbox_rebuilt` | 790-920 | put an action's children in Python's order | `generic_action` | none |
| `read_back` | 921 | `DevicePack::read` of built bytes | lib, `modules`, `history`, `module_sources` | none |
| `is_label_or_mode`, `canonical_values`, `normal_action`, `generic_action` | 935-1080 | one action as Python writes it; false in the second return means "unfinished, leave out" | `collect_wires_report`; hooks in the actions crate `gmap_write/` | none |
| `key_name`, `mouse_name`, `input_word` | 1082-1122 | "Button 3", "Axis 2", key name on THIS PC's layout (fallback "Key 30"), "Mouse Left" | `collect_wires_report` | none |
| `walk`, `mode_tree` | 1124-1165 | depth-first action walk; each mode's parent | `collect_wires_report` | none |
| `with_logical_uids`, `is_osc_block`, `with_osc_uids`, `set_osc_ref` | 1169-1297 | Logical Device and OSC references get permanent ids | `collect_wires_report` | none |
| `left_out_text` | 1298 | "3 unfinished actions (a, b, c, and 2 more)" | build | none |
| `collect_wires`, `collect_wires_report` | 1316, 1329 | the profile's inputs of one device become `wires.json` plus a "left out" report | `export.rs` (plan/assemble), `keep_drafts`, `current_pack` | none |
| `bindings`, `output_module_of` | 1589, 1625 | the wires file part and the output modules | `gmap_members_report` | none |
| `carry_pictures`, `outside_name`, `safe_picture_file`, `free_picture_name`, `unread_text`, `module_unreadable_text` | 1649-1778 | gather and rename the pictures; texts for what could not be read | `gmap_members_report` | none |
| `module_busy_now` | 1780 | the damage reason is a lock, not the content | `export.rs` | none |
| `gmap_members`, `gmap_members_report` | 1787, 1798 | all the zip members and a "left out" list | `export.rs:370` (the report form); `build_gmap`, `build_setup` | none |
| `carry_sounds`, `sound_member_name`, `free_sound_member` | 1955-2035 | pack the sounds and rewrite the actions to name them | `gmap_members_report` | none |
| `build_gmap` | 2041 | zip bytes of the members | **no caller found, tests included (see section 6)** | none |
| `build_setup` | 2070 | the library's `_build`: the .gmap plus the damaged and exact copies | `keep_drafts`, `current_pack` | none |
| `contents` | 2127 | what a pack holds: parts, mode names, count of wire lines, and inputs per vJoy | `library.rs:2089` | none |
| `keep_drafts` | 2229 | one built, read-back .gmap per profile as `SetupDraft`s; name comes from the request, the autosave reason, the profile stem or the device | `library_build.rs:81` | none; the caller writes |
| `current_pack` | 2333 | the device's settings and one profile's bindings as a pack in memory | `lbuild` 174, `lcopy`, app `library_host.rs` | none |

### 2.2 `device_pack.rs` (the import, the check and the undo; 4501 lines)

| Function(s) | Line | What it does | Callers | Side effects |
|---|---|---|---|---|
| traits `PackStore` (136-256), `PackWorld` (209-320 with default bodies) | 136-320 | everything outside: store, live devices, logical, OSC, vJoy/Xbox drivers, key labels | the app implements them | none |
| `truthy`, `py_str`, `first_text`, `py_int`, `py_int_strict`, `collapse`, `object`, `dict_of`, `path_name`, `suffix_of`, `stem_of` | 330-428 | Python-style text and number helpers; a private copy of `device_zip`'s | internal | none |
| `module_text` | 429 | JSON text, indent 2, a final newline | `describe`, `new_device`, `history`, `history_host` | none |
| `uuid_spans`, `swap_ids` | 436, 469 | UUID text spans; replace moved action ids | import | none |
| `find_child_mut`, `find_text`, `parse_id`, `input_ref`, `capitalize` | 493-537 | read an input block's type, number and device | `describe`, `facts` | none |
| `normal_ref`, `picture_ref`, `device_image_ref`, `is_background`, `is_picture`, `layer_refs`, `named_refs`, `replace_strings`, `gmap_ref`, `plain_refs` | 540-674 | picture forms: a second copy of the `device_zip.rs` set | import, describe | none |
| `normalize_layout`, `layout_is_empty` | 675, 726 | the layout normalised as the store does | `describe`, `held_layouts`, `osc_*`, ui | none |
| `doc_direction`, `safe_picture_name` | 736, 767 | "dest" or "source"; a safe file name | describe; `library_store`, `module_pictures`, ui | none |
| `member_kind`, `friendly_kind`, `node_controls`, `claim_ids`, `checked_ids`, `checked_keys`, `controls_of` | 793-893 | which controls a module claims (buttons, axes, hats, keys) | `describe`, `lcopy` | none |
| `Pictures` (set, set_default, get...) | 895-925 | an ordered name-to-bytes dict | `Loaded` | none |
| `wires_problem`, `plain_pack_problem` | 947, 1008 | check `wires.json` and say a failure plainly | `read_zip`, `new_device`, `describe`, `search_index` | none |
| `read_zip` | 1017 | .gmap bytes become `Loaded {doc, wires, outputs, files, sounds, gmap}`; the label becomes `doc.pack` (exportedName, exportedGuid, format, program, exportedOn, author, note) | `describe`, `lbuild`, `lcopy` | none |
| `too_new`, `pack_label`, `item_ids` | 1167-1332 | refuse a newer pack; the window's piece ids | `describe`, `lcopy` | none |
| `device_limits`, `vjoy_number` | 1333, 1360 | the plugged-in device's controls; N of "vJoy N" | `lcopy`, `describe`, `export`, ui | none |
| `Tree` helpers, `is_osc_block`, `osc_uid_of_block`, `set_osc_ref`, `mode_here`, `match_modes`, `modes_to_come` | 1403-1608 | map pack modes onto look-alike modes here | `plan_wires`, `preview` | none |
| `key_of`, `mode_or_default`, `input_xml`, `roots_of`, `parse_guid` | 1609-1650 | one model input as text | import | none |
| `moved_blocks`, `move_library`, `slug_of`, `exported_name_of`, `xbox_number`, `number_moves`, `vjoy_moves`, `output_moves`, `output_clash` | 1654-1796 | which vJoy or pad the wires follow; refuse two outputs on one | import, `facts` | `move_library` edits the model |
| `read_failure`, `shown_path` | 1797, 1809 | "This file can't be read."; `<device folder>\module.json` | `new_device`, `script_list`, ui; many | none |
| `PackImport` methods: `new`, `load`, `direction_of`, `read_doc`, `guid_by_name`, `target_limits`, `vjoy_limits` | 1854-1960 | the importer's state and device lookups | internal | none |
| `missing_logical` 1957, `missing_osc` 2003, `plan_osc_targets` 2071, `other_device_names` 2122, `resolve_osc_inputs` 2139 | 1957-2172 | what the actions name that this PC lacks | `plan_wires` | none |
| `plan_wires` | 2174 | what importing the ticked modes would write | `describe`, `lcopy` | none |
| `action_id_moves`, `ensure_modes`, `apply_wires`, `undo_wire_steps`, `wire_steps`, `not_here_notes`, `moved_actions`, `split_inputs`, `block_id`, `shared_actions`, `not_written`, `put_inputs_back` | 2292-2803 | write the wires into the profile (all or nothing) with the way back | `apply_zip`, `undo.rs` | **edits the profile; creates Logical/OSC rows and targets** |
| `skeleton`, `ids_value`, `copy_names_onto_nodes`, `is_kind` | 2805-2888 | build a module document; copy the names onto the map nodes | `merge_module` | none |
| `merge_module` | 2889 | merge the file's module into the device's (claim, names, calibration, view, map) | `apply_zip` | none (returns the document) |
| `unique_archive`, `write_module`, `write_pictures`, `put_back`, `take_device_photo`, `photo_to_write`, `picture_targets`, `point_pictures_at`, `free_picture_path`, `picture_is_input`, `file_name_of` | 3267-3770 | write files; the previous module goes to `imported/<stem> <stamp>.json` | `apply_zip` | **disk writes through the store** |
| `changes_nothing`, `module_matches`, `output_slug`, `same_document`, `profile_parts` | 3355-3690 | "would this import change nothing?" | describe/preview | none |
| `damaged_text` | 3782 | why a file is damaged, in words | import | none |
| `apply_zip` | 3795 | import the ticked pieces onto a device; the answer feeds the undo record | `lcopy`, ui `backends/device_pack.rs`, `device_pack_window.rs` | **writes module, pictures, sounds, wires** |
| `resolve_target`, `refusal`, `refusal_of`, `ensure_dir_noting`, `undo_writes` | 3811-3925 | the target device; refuse before the autosave | import | folder creation |
| (the rest of the file, past 3925) | to 4501 | `WirePlan`, the `import_*` glue and trait impls (`device_pack.rs:4404` makes `facts`) | not read in detail | **not checked** |

### 2.3 `device_pack/describe.rs` (the window's rows, "what is in this file")

| Function | Line | What it does | Callers |
|---|---|---|---|
| `kind_word`, `base_name` | 15, 26 | "Button 3", "X Axis" (an OSC or Logical axis is "Axis 1") | `facts`, `describe` |
| `friendly`, `label_of`, `control_name` | 56-84 | `claim.friendly` lookup, "X Axis — Fire" | `control_lines` |
| `control_lines` | 86 | the checked controls, keys by name in chosen order | `module_items`, `lcopy` |
| `name_lines` | 116 | the "Friendly names" lines: buttons/axes/hats, OSC by address, keys by name | `module_items` |
| `calibration_lines`, `view_lines`, `chip_lines`, `map_view_lines`, `print_lines`, `groups_lines`, `logical_lines`, `osc_lines`, `ui_of`, `zoom_text`, `layout_input`, `mouse_word`, `clip` | 169-532 | one text block per module part | `module_items` |
| `control_label` | 370 | an input block's shown name (axis from the device, key by name) | `wire_lines`, `facts.place_of` |
| `wire_lines` | 387 | one sentence per input of a mode, worked out on this PC from the input plus the actions it reaches; the stored line is only a fallback | `describe` |
| `item`, `picture_item`, `zip_pictures`, `image_item`, `module_items`, `place_pictures`, `split_sections`, `section`, `is_checks` | 534-898 | build the window's row documents | `describe`, `preview` |
| `history_module_text` | 632 | module rows as text for History's Before and After | `history_host.rs` |
| `action_blocks`, `needs`, `moved_actions`, `driver_notes` | 900-978 | which vJoys and pads the actions need; which drivers are missing | `describe`, `preview` |
| `preview_refusal`, `refusal_as_new`, `shown_photo_ref`, `suggest_name`, `device_for`, `has_module_file`, `pack_drivers` | 1021-1165 | pre-import checks | `describe`, `new_device` |
| `describe` | 1166 | the whole window document: sections Input module, Device map, Map settings, Actions (one row per mode, "Mode (under Parent)"), one section per output, drivers, match, notes (author, note, exportedOn, program) | `new_device.rs`, ui `backends/device_pack.rs`, `device_pack_window.rs` |
| `titles`, `preview_import` | 1348, 1404 | the "this replaces..." warning | ui |

### 2.4 `device_pack/export.rs`

| Function | Line | What it does | Callers | Side effects |
|---|---|---|---|---|
| trait `ExportWorld` | 23-29 | live devices, known devices, picture resolver, trace | app | none |
| `too_big_text`, `vjoy_number_of`, `fold`, `text_or_empty` | 99-140 | helpers | internal | none |
| `pack_mode_inputs`, `pack_modes` | 142, 155 | the device's modes with an input count | `lcopy`, ui | none |
| `export_refusal`, `read_doc` | 185, 209 | why a module can't be exported | ui | none |
| `pack_devices` | 221 | the device list with `damaged`, `canExport`, `label` | ui `device_pack_model.rs` | none |
| `ids_named` | 253 | the id of every device of a name | `plan_pack` | none |
| `plan_pack` | 285 | what Export takes (device, wires, modes, madeBy, note) | ui | none |
| `build_pack`, `build_pack_steps` | 359, 363 | `gmap_members_report`, then `share_file::clean`, size limit | internal | none |
| `write_pack`, `save_pack`, `save_pack_steps` | 401-417 | build and save, then read back | ui, `library/record.rs`, `lbuild` | **disk write, trace** |
| `assemble` | 449 | the .gmap of one device | ui, `search_index` | none |

### 2.5 `device_pack/facts.rs` (what the file would do on this PC; see section 4)

| Function | Line | What it does |
|---|---|---|
| `Facts::to_value` | 36 | `{links:[{kind,path,arguments,inputs}], does:[text]}` |
| `and_list`, `named`, `where_text` | 60-125 | "a, b and c"; "Button 1, Button 2 and Hat 1" (runs of four or more: "Button 65 to Button 128"); "Button 1 in Keys; Button 4 in Default" |
| `PackImport::facts` | 133 | the programs and profiles to link, the keys typed, the addresses, the sounds, the missing vJoy controls. Called only from `device_pack.rs:4404` (inside the wire plan) and tests |
| `place_of`, `address_of`, `missing_on_vjoy`, `Facts::link`, `uses_of` | 202-352 | the pieces of `facts` |

### 2.6 `device_pack/new_device.rs`, `sounds.rs`, `undo.rs`

| File and function | Line | What it does | Callers |
|---|---|---|---|
| new_device `has_folder`, `zip_picture_name`, `braced_guid`, `guid_like` | 48-90 | private copies of `device_zip` helpers | internal |
| new_device `import_device` | 93 | create a new device folder from the file; writes the module, pictures, sounds; History says "Device Export" | `import_as_new` |
| new_device `mark_imported` | 256 | marks the folder of an unplugged stick's setup in `device.json` (says who made it, the file name, today) | `import_device` |
| new_device `new_target`, `preview_new`, `import_as_new` | 296, 324, 364 | the "As a new device" path | ui |
| sounds `safe_sound_member`, `sound_paths`, `sound_in_file`, `sound_owner`, `plan_sounds`, `write_sounds`, `sound_here`, `sound_file_here`, `same_words` | 13-190 | sounds in the file and here; `same_words` makes two actions comparable (no user names, no link marks, sounds by name) | `facts`, import |
| undo `resolve`, `put_file_back`, `is_sound`, `drop_empty_sounds`, `is_played`, `bytes_now`, `written_of`, `home_of`, `homes_of`, `files_paths`, `remove_made_dir`, `has_other_file` | 41-232 | put the files back as they were | `undo_import` |
| undo `has_actions` | 234 | does the profile's input have actions | `export.rs`, `library_made`, `osc_device*`, ui |
| undo `ImportUndo` (`new`, `can_undo`, `last`, `drop_import_undo`, `record`, `add_to_last_import`, `changed_since_import`, `undo_import`, `apply_recorded`, `restore_inputs`) | 245-647 | one-step Undo Import | ui `device_pack_window.rs`, app `imported_setups.rs`, `modules_world` |

### 2.7 `imported_setup.rs` (the "a setup waits for a stick" offer; not the library)

| Function | Line | What it does | Callers |
|---|---|---|---|
| `mark_of`, `mark_doc` | 75, 80 | read the `device.json` mark | `modules.rs:1290` |
| `Offer::question`, `file_line`, `long_date` | 117-145 | the question text and "18 December 2026" | app |
| `waiting` | 146 | the first plugged stick with no module for which a marked setup waits | app `imported_setups.rs` |
| `is_for`, `leave` | 184, 199 | Not Now | app |
| `Adopter::apply`, `steps`, `profiles_with`, `autosave`, `take_own_folder`, `move_folder`, `move_settings`, `move_profiles`, `put_back` | 258-530 | move the setup to the stick's id (settings, profiles, folder); all or nothing; **an autosave first**; **profiles and settings are changed** | app |
| `own_name`, `sentence`, `moved_block`, `moved_text`, `moved_value` | 536-628 | text helpers | internal |

### 2.8 `share_file.rs`

| Function | Line | What it does | Callers |
|---|---|---|---|
| `clean` | 34 | gives a .gmap fit to give away: hides the user's own paths in JSON members. A clean file gives the same bytes | `export.rs`, `library_build.rs` |
| `clean_json`, `hide_paths`, `looks_like_path` | 64, 107, 134 | find and hide paths. `gmap.json["damaged"]` is the program's own text and is left | internal |

## 3. Every function that turns an action or a wire into words

| Function | Signature (short) | Needs | Example output |
|---|---|---|---|
| `usages::actions::summarize` (`usages/actions.rs:655`) | `(&dyn UsageFacts, &Element) -> (label, dest)` | the action element, vJoy claim and module name, key layout, Xbox pad label | `("Map to vJoy", "Stick output · X Axis (Pitch)")`; `("Map to Keyboard", "Ctrl + A")`; `("Change Mode", "Combat")`; `("Play Sound", "boom.wav")`; a blocked vJoy: "⚠ vJoy 2 X Axis" |
| `usages::collect_leaves` (`usages.rs:261`) | `(facts, &Profile, &Element, &mut Vec)` | a `profile_xml::Profile` (`children_of` follows ids through its library) | `[("map-to-vjoy","Map to vJoy","...")]`; passes through root, chain, tempo, condition, double-tap, smart-toggle, description, reference |
| `usages::binding_text` (private, 289) | `(facts, &Profile, &Element) -> String` | same | "Map to vJoy: Stick · X Axis; Map to Keyboard: Ctrl + A" or "No actions" |
| `binding_summary::sequences_for_item` (`binding_summary.rs:95`) | `(facts, &Profile, &Input, input_name) -> Vec<(index, label, dest)>` | `Profile` with the input and its library; `input_name` closure (a stick's own input names) | `(0, "Map to vJoy", "Stick · X Axis")`; `(1, "3 actions", "a, b")`; `(0,"Map to vJoy","Sensitivity · Precision: Button 4 (hold)")`; "No actions" |
| `binding_summary::item_leaves`, `binding_leaves`, `binding_targets`, `action_types`, `item_note`, `binding_note`, `shape_summary`, `recognise` | 212-461 | same | per-input lists; the Notes; "Sensitivity (Advanced)"; "Sensitivity · Precision (Advanced): Button 2 (toggle)" |
| `binding_summary::action_name`, `health::action_name` (`health.rs:473`) | `(tag) -> String` | nothing | "Map to vJoy", "Response Curve" |
| `references::input_to_ui_string`, `input_label`, `control_word`, `axis_long_name`, `device_name`, `builtin_name` (`references.rs:332-470`) | e.g. `(facts, InputType, &IdKey)` | key layout through `Facts::key_name` | "X Axis", "Button 3", "Hat 1", a key name; `control_word` "Axis 1" for OSC/Logical; `device_name` "Keyboard"/"Logical Device"/stored name |
| `dest_text::vjoy_dest_short`, `xbox_dest_short`, `xbox_dest_labelled`, `axis_short`, `xbox_short_name` (`dest_text.rs:222-327`) | `(…) -> String` | a vJoy claim | "vJoy 2 X", "Xbox 1 LSX" |
| `device_zip::vjoy_label`, `xbox_label`, `axis_short`, `xbox_short` (`device_zip.rs:665-790`) | private | `WireEnv` | "vJoy 2 X (not claimed)"; a second copy of `dest_text` |
| `device_zip::wire_dests` (`device_zip.rs:757`) | `(input_block text, &library map) -> Vec<String>` | only the file's own actions; no profile | ["vJoy 2 X", "Xbox 1 A"]. It names only map-to-vjoy and map-to-xbox |
| `describe::wire_lines` (`describe.rs:387`) | `(mode doc, library, &dyn PackWorld) -> Vec<String>` | the file, plus `PackWorld::key_label` | "Axis 2 → vJoy 1 X"; "Space → vJoy 1 B1"; it uses the stored line when the input is not readable |
| `describe::control_label` (370) | `(&Element, &dyn PackWorld)` | the input block | "X Axis", "Button 3", "Hat 1", a key name, "Mouse Left" |
| `device_zip::collect_wires_report` input words, `input_word` (1111) | `(&Input, &dyn WireEnv)` | WireEnv | "Axis 2", "Button 3", "Key 30" |
| `health::display` (`health.rs:700`), `health::control_label`, `vjoy_cant_send_words` | `(&Target, facts, &Profile)` | profile | "vJoy 1 X Axis", "Keyboard Space", "Mouse Left", "OSC target /addr" |
| `references.rs` `Target` forms and `usages/actions.rs` `references()` | the declared uses of an action | facts | `Reference{role "sends-output", target Vjoy(...)}` (a structure, not a sentence) |
| `binding_edit::describe` (`binding_edit.rs:511`) | `(&RowRef, Option<&ProfileModel>, &dyn EditEnv)` | a Search row, `EditEnv` | "the Map to vJoy binding from Z Axis of HID Remapper 2DGG (Default mode)" |
| `history.rs` text (`library_text`, `shown_value`) | trait `HistoryEnv` (192-196) | | History Before and After lines; **not read in detail** |
| actions crate | `native/crates/actions/src/gmap_write/*` write XML only; names appear in the `gremlin_actions::plugin_table` (**not read**) | | |

**Best single owner for the rows {input, friendly name, mode, action, output text, more actions}:** a new function in `core/binding_summary.rs`, a sibling of `sequences_for_item`.
- It reuses `references::input_label` / `control_word` for the input, `usages::actions::summarize` for the action and output, and `collect_leaves` for "more actions" (the count, or leaves 2..n).
- The friendly name comes from `module.json["claim"]["friendly"]`, using the same lookup as `describe::control_name`. Move that lookup into core and share it.
- The mode is the wires' mode name.
- This is the only code that already produces both columns (type label and destination) from the real action XML, and it is the same code the Device Bindings page uses. `ui/src/backends/layout_profile.rs:424` calls `sequences_for_item`.
- Its price: it needs a `profile_xml::Profile` (library of `Element`s plus `Input`s with bindings), and a .gmap holds only XML strings. Building a temporary `Profile` from `wires.json` is the missing step. `action_library` (`device_zip.rs:746`) already parses the action blocks. Not checked: whether an `Input` can be parsed from an input block (`input_element` only writes them, `profile_xml.rs`).
- Do NOT use `wire_dests` or `wire_lines` as the owner. They cover only vJoy and Xbox, and use the short form "vJoy 2 X". The Device Bindings page uses the long form "name · X Axis". Using both gives two different texts for one binding in one window.

## 4. How `facts()` finds things; missing vJoys and Logical Device inputs

`PackImport::facts` (`facts.rs:133`) starts from the plan (`plan.inputs` as input blocks, `plan.actions` as action blocks):
1. `uses_of` (317) walks each input block: the ids in the block, then the action blocks they name, then the ids those name. It uses the UUID text scan `uuid_spans`, not a model. It collects `refs_of(block)` from `pack_refs` for every reached action. The result is a list of (`PackRef`, the inputs that reach it).
2. For each use:
   - Programs and profiles: `PackRef::Program{path,arguments}` and `PackRef::Profile(path)` go to `Facts::link` (282). A link is skipped when the path is empty, or when `selection.keep_links` is set and the path is not marked unlinked (`file_refs::is_unlinked`). The text is "Button 20 in Keys".
   - Keys typed: `PackRef::Keys` becomes "Types keys: <where_text>".
   - Addresses: `PackRef::OscTarget{id}` goes through `address_of` (217), which checks `plan.osc_target_moves`, then the targets here (`world.osc_targets()`), then the ones the plan adds. Text: "Sends to a network address: host, port N (Send OSC)".
   - Sounds: `PackRef::Sound(path)`. `sound_in_file` (`sounds.rs:61`) finds it inside the file: "Brings N sound(s): a, b". Otherwise `sound_file_here` (`sounds.rs:162`) checks the PC: "Plays a sound: <name> (not on this PC)".
3. `missing_on_vjoy` (233): `output_moves` gives where the outputs are put (`device_pack.rs:1740`). `moved_actions` rewrites the blocks. `lcopy::vjoy_sends(node)` lists (vJoy, kind, number) for each. `self.vjoy_limits(n)` gives what that vJoy has here; `None` means the vJoy is not here, and `driver_notes` (`describe.rs:942`) says it, not `facts`. Missing ones: "vJoy 2 here doesn't have X Axis and Button 3. Actions that send to them do nothing."

**Logical Device and OSC inputs not here:** `missing_logical` (`device_pack.rs:1957`) lists the Logical Device inputs the actions name that `PackWorld::logical_exists`/`logical_by_uid` do not have. An input named by its permanent id alone (the axis of a Merge Axis) gets a free number. `missing_osc` (2003) and `resolve_osc_inputs` (2139) do the same for OSC rows (by `uid` through `osc_resolve`). `plan_osc_targets` (2071) handles Send OSC targets. All of this goes into `Plan` (`missing_logical`, `missing_osc`, `osc_targets`, `osc_target_moves`), and `WirePlan` carries it (`device_pack.rs:4404-4413`). The `with_logical_uids`/`with_osc_uids` functions in `device_zip.rs:1169-1297` are the export side: they add the permanent id so these lookups can work.

## 5. Comparing two device files

**Existing code that can supply pieces:**
- **Per input:** `read_zip` gives `loaded.wires.modes[].inputs` (XML) and `.actions` (XML). `describe::wire_lines` and `wire_dests` give a one-line sentence per input. A key for matching an input is (mode, type, number, device id), from `input_ref` (`device_pack.rs:519`) and `find_text(node,"mode")`. `shared_actions` and `same_document` (`device_pack.rs:2718, 3631`) already decide "same action in the file and here" by text. `sounds::same_words` (`sounds.rs:172`) is the right way to make two actions comparable: no user names, no link marks, sounds by name.
- **Names:** `module.claim.friendly` in both files; `describe::name_lines` already makes "label — name" lines to compare.
- **Calibration:** `module.calibration` per axis, in `calibration_lines` form. It is a flat array, so compare element by element.
- **Map:** `module.nodes` and `layout`; `chip_lines`, `map_view_lines`.
- **Curves:** `changes_nothing`/`merge_module` compare module documents; `same_document(existing, merged)` has a `tidy` that drops the differences that are not differences (empty claim lists, empty calibration, order of lists and keys, spaces in names). That is the closest existing comparison, but it returns only a yes or no.
- **Not found:** nothing returns a list of differences. The History window has Before/After text through `history_module_text` (`describe.rs:632`) and `history.rs`, but it diffs text. Not read in detail.

**Where the sensitivity curves live:** in the wires, not in the module. They are `<action type="axis-sensitivity">` (properties `shape`, `gentle-end`, `curvature` -100..100, `output-range` 10..100; `actions/src/gmap_write/axis_sensitivity.rs:26-50`) and `<action type="response-curve">` (point2d properties, sorted and mirrored on write; `gmap_write/response_curve.rs`). `merge-axis` and `split-axis` also hold them. `binding_summary::recognise` (382) finds them on an axis binding. Calibration (hardware min/max) is in `module.json`; a curve is in `wires.json`. A compare tab needs both.

**Normalisation traps:**
1. Ids: a guid is `{UPPER-DASHED}` in some places and 32 lower-case hex in others. Use `guid_hex` (`device_zip.rs:650`) as the key.
2. Action ids are lower-cased in `action_id` but `normalize_uuid` elsewhere; the import re-ids actions on a clash (`action_id_moves`, `swap_ids`), so ids differ between two files of the same setup. Compare by content, never by id.
3. The mode name: "" and "Default" are the same (`mode_name`; `collect_wires_report` does the same for an input's empty mode). A mode may also differ only by look-alike spelling (`match_modes`).
4. The stored `lines` are PC-specific text: key names depend on the exporting PC's layout ("Key 30" fallback), and a vJoy line can end "(no output module)" or "(not claimed)". Never compare `lines`.
5. The input and action blocks are XML text; compare parsed `Element`s. `generic_action` fixes the order of children, puts `action-label` and `activation-mode` last, and `canonical_values` normalises numbers. Compare after that, not on raw text.
6. Axis names: "X Axis" for a real stick, "Axis N" for OSC and Logical Device (`has_numbered_axes`: the document has an `inputs` or Logical key).
7. Kinds: `btn` and `button`; `claim.friendly` keys use "button:3" while map nodes use "btn" (`friendly_kind`). Axis ids can be UUIDs for OSC and Logical (`parse_id`).
8. Floats are written by `python_float_text`; `1.0` and `1` may differ as text.
9. Pictures are renamed on pack (`free_picture_name`) and on import (`write_pictures`), so compare the bytes, not the names.
10. Sounds are renamed on pack ("name (2).wav") and the actions' paths are rewritten, so compare by bytes and content.
11. Autosaves carry `exact/` and a damaged module as bytes (`built.damaged`, `built.exact`); `module.json` may be missing or `{}` (the "damaged" part). Handle "no module", "damaged" and "no bindings" separately.

## 6. Faults, dead code, duplication (file:line)

1. **`device_zip::build_gmap` has no caller** (`device_zip.rs:2041`), not even in tests (grep over `native`). `export.rs:5` still says it is "the one writer", but `export.rs:370` calls `gmap_members_report`. Dead public code. `module_busy_now` (1780), `build_setup` (2070) and `only_modes` (556) are used, but only inside the crate.
2. **`contents()` reads vJoy counts back out of the display text** (`device_zip.rs:2163-2181`): it splits the line at "→" and " + " and then looks for "vjoy N". `wire_lines` already works out the wording again on the importing PC, because the stored line is only a fallback (`describe.rs:387`). Any change to the line wording (the short form, a new suffix) silently changes `Contents.vjoys`, which `library.json` stores. `Contents.actions` is actually the count of wire lines (inputs), not of actions (`device_zip.rs:2161`), although `library.rs:2137` stores it under `"actions"`. Meaning mismatch for a list that will say "N actions".
3. **Three copies of the short vJoy and Xbox words:** `device_zip.rs:665-710` (`axis_short`, `xbox_short`), `dest_text.rs:222-295` and `usages/actions.rs:617` (the long form). `health.rs:235` repeats `axis_long_name` of `references.rs:332`, and `capitalize` exists in `references.rs:321`, `health.rs:253` and `device_pack.rs:529`.
4. **`device_pack.rs` repeats `device_zip.rs` helpers:** `truthy`, `str_of`/`py_str`, `normal_ref`, `picture_ref`, `device_image_ref`, `layer_refs`, `named_refs`, `replace_strings`, `plain_refs`, `braced_guid`, `guid_like` (also in `new_device.rs:48-90`). A grep for `fn truthy`/`fn py_str` over core finds 21 definitions. A fix in one copy will miss the others.
5. **`PackImport::facts` runs only inside the wire plan** (`device_pack.rs:4404`). It cannot be called for a configuration just listed in the Library without a `Loaded`, `Plan` and `Selection`, which need a target device and a profile. A Library "Overview" would need a cheaper path (not a fault, a limit).
6. **The label has no name or description.** The Library keeps them in `library.json` only (section 1). A configuration file moved by hand or exported loses them. The "up to 40 characters" name has nowhere to go in the .gmap, unless `note` is used (`library.rs:2142` already does this for imports, with `"description": note`).
7. **Spec mismatch in the file's header:** `device_zip.rs:5` says the module's "saved setup" wording; the user's decision renames it "configuration". Doc comments in this area say "saved setup" throughout (`device_zip.rs:5, 2051, 2127`, `imported_setup.rs` and the strings "Setup (damaged file, kept as is)" at `library.rs:2890`). These are program-visible words (check the glossary).
8. **`wire_dests` ignores other output kinds:** only `map-to-vjoy` and `map-to-xbox` (`device_zip.rs:763-768`). A binding that sends to a key, mouse, OSC or Logical Device shows only the control name with no arrow in the import window and in the stored line.
9. **`vjoy_label` says "(not claimed)" using the exporting PC's claim** (`device_zip.rs:734`); it is the stored fallback only, but it is also what `contents()` parses.
10. **`gmap.json` `version` and `PACK_FORMAT`:** the file writes `version: 1` (`device_zip.rs:35`), `read_zip` writes `format: 1` into the label, and `too_new` compares with `PACK_FORMAT = 2` (`device_pack.rs:48`). The read-back always says 1, so `too_new` can never trigger from a real file. Not checked: the check in `stores.rs:1214-1224`.
11. The ".gmap exports every mode when `only_modes` is `None`", but `keep_drafts` always passes `None` through `collect_wires(.., None, ..)` (`device_zip.rs:2263`). A configuration is therefore all modes of the profile; a "One save makes one configuration from one profile" fits that.
12. Not read, so no verdict: `device_zip/template.rs`, the part of `device_pack.rs` after 3925, `library_copy.rs`, `library_build.rs`, `history*.rs` internals, `actions/src/plugin_table.rs`.
