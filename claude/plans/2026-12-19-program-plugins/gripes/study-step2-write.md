# Study S2-WRITE: Rebind in Elite, and Make Active (step 2 writing to Elite) (2026-12-19)

Read only. Worktree `E:\RustBuild\wt\plg-merge` (branch plugins/base). Paths under `native/crates/` unless stated. "unverified" = not checked in code or in the game. Started 17:20, ended about 17:32.

Spec change to carry (user, 2026-12-19, "as long as you have a backup its fine"): page 15 S27 "the user's files are never changed" becomes "a dated backup first, then the user's file may be changed by Rebind in Elite". Per CLAUDE.md change control this needs the spec edit (S27, plus a new statement for Rebind) before code. S26/S27 and DESIGN section 4 also say "copy of the keybinds folder"; this study proposes a narrower backup (below) which needs the user's nod.

## 0. Where the pieces are today (facts)

- The plugin (`plugin_elite`, a cdylib) reads only. `binds::read_file` -> `read_text_limited` (util.rs) **strips a BOM and requires UTF-8**, so it cannot be the base of a byte-exact patch. Its only write is `util::write_atomic` (temp + rename, no busy-file wait) for its own settings and `vjoy_order.json` in its data folder.
- `binds::parse` keeps only the FIRST of a duplicated command (`MouseGUI` twice). Rebind must patch the same node the reader showed (first), and must say nothing about the second.
- roxmltree 0.21.3 is in the workspace with default features, so `Attribute::range_value()` (feature `positions`, on by default) is available. Verified in the registry source (`Cargo.toml` of roxmltree: default includes positions; `native/Cargo.toml:40` does not turn defaults off).
- The host (`app/src/plugin_host`) gives a plugin: `previewBindings/addBindings/undo` (profile only, apply.rs), History only for "Plugin X enabled/disabled" (`program.rs` `switched`, `history.record("settings", title, subject, Null, Null, "plugin")`), `profile_running()`, `modes()`, `vjoy_devices()`. **No file write service, no process check, no backup, no History kind for files.** `HostWorld` (mod.rs:36-62) is the seam; `ProgramWorld` (program.rs:88-) the real owner, tests use a fake.
- History: `History::record(area, title, subject, before, after, kind)` (history.rs:670), `keep_file(bytes, name) -> kept name` (:1283, by content, "" on failure), `begin_group/end_group` (:745/:782, one entry). Restore dispatch `restore_one_in` (history.rs:2225) has branches for group, profile input/section/profile, area `settings`, kind `library`, else a module file with `side.text` (`restore_module`). Area `settings` goes to `restore_settings(side)` (the plugin switch entries rely on a Null side). **There is no branch that restores a file outside the program's folders**; AREAS is a fixed list of 5 (history.rs:51-57).
- Process list owner: `os_win/src/process_paths.rs`: `running_programs(source: &dyn ProcessSource, names: Option<&[&str]>) -> Vec<(path, start)>` (ToolHelp snapshot, case-folded exe names, `ProcessSource` is a fake seam). No existing caller for a game; `game_path_problems` is for HidHide. Nothing about Elite in Rust code.
- Atomic write owner: `core/src/module_file_io.rs`: `write_bytes(path, data, &dyn Clock) -> Result<(), WriteError>` (temp then swap, 4 waits ~0.75 s for antivirus). Three older copies exist; use this one. The plugin DLL does not link `core`, so the plugin cannot call it.
- The press listener (`ui/src/plugin_bridge.rs:265-300`) listens to `["axis","button","hat"]` only, `set_multiple_inputs(false)`, and `controlPressed` JSON carries `device` (guid), `deviceName`, `kind`, `id`, `isVjoy`, `vjoyId?`, `direction?`. The listener module knows the types `key` and `mouse` (`ui/src/input_listener.rs:23-31`) and has a multiple-inputs mode; the plugin bridge does not use them. Esc held = "nothing pressed" (bridge line 277).
- Device ids: the dill `DeviceSummary` has `vendor_id`, `product_id`, `joystick_id` (drivers/src/abi.rs:40-52); the host does NOT hand them to a plugin (`HostWorld::vjoy_devices` gives id/buttons/axes/hats only). `joystick_id` (DirectInput order) is dropped by the Rust device list (code/bindings.md risk 4).

## 1. Exact-text patching of one slot (plugin side, pure functions)

Why not re-serialize: our XML writers drop comments, change indent, drop the XML header (code/share.md section 4; the user's file: `<?xml version="1.0" encoding="UTF-8" ?>`, CRLF, tabs, `Value="1.00000000"`). So: patch the original bytes.

Design: new `plugin_elite/src/patch.rs` (own owner of "text edit of a .binds file"), no I/O.

```rust
pub struct SlotPatch {                 // what the user chose
    pub command: String,               // "LandingGearToggle"
    pub slot: SlotName,                // Primary | Secondary | Binding
    pub new: Option<NewSlot>,          // None = clear the slot ({NoDevice})
}
pub struct NewSlot { pub device: String, pub device_index: Option<u32>, pub key: String, pub modifiers: Vec<(String, Option<u32>, String)> }
pub fn patch(original: &[u8], p: &SlotPatch) -> Result<Vec<u8>, PatchError>;
pub fn verify(original: &[u8], patched: &[u8], p: &SlotPatch) -> Result<(), PatchError>; // used for the read-back too
```
Algorithm:
1. Take bytes, remember BOM (do not strip; parse the str after the BOM, add the BOM length to every range). UTF-8 check as today. Limits as `binds::parse` (size cap, `nodes_limit`, DTD off).
2. Parse with roxmltree; find the FIRST child element of the root with tag = command whose children include the slot element (same rule as `binds::parse`: first wins).
3. The slot element (`<Primary .../>` or `<Primary ...>children</Primary>`): use `node.range()` (`Node::range`, byte range of the whole element incl. children) to get the old text. Cases:
   - Attribute-only change, no modifiers before and after (the common case, "Primary Device=Keyboard Key=Key_L" -> another key): replace only the quoted values with `attr.range_value()`, from the end of the file backward so ranges stay valid. Attributes absent on the old tag (`DeviceIndex` is absent for Keyboard/Mouse) need an insertion point: insert ` DeviceIndex="N"` right after the `Device="..."` attribute's value end (+1 for the closing quote); delete `DeviceIndex` (remove the leading space plus the attribute) when the new device has none.
   - Modifier change: the `<Modifier .../>` children. Rewrite the whole slot element text: open tag (patched as above, with `>` instead of ` />` when modifiers exist, or back to ` />` when none), then children, each on its own line with the same indent and line ending as the existing children or, when there are none, the slot tag's own indent + one more unit. **Detect, don't assume**: line ending = `\r\n` if the slot's own text region or its preceding whitespace contains it, else `\n`; indent unit = the whitespace string between the previous line break and the slot tag (the file's real tab or spaces), child indent = that + the same unit found between the command tag's indent and the slot's indent (one level). The user's real file uses tabs (observed in code/share.md); the fixtures use spaces, so test both.
   - Clearing a slot: Elite writes `Device="{NoDevice}" Key=""`; patch the two values, delete `DeviceIndex` and the modifier children.
4. Nothing else in the file is touched: bytes before the first changed range and after the last are copied byte for byte (comments, CRLF, BOM, the other `MouseGUI`, the final line ending).
5. Attribute value escaping: values we write come only from our own tables (key names `[A-Za-z0-9_]`, device names `[A-Za-z0-9_{}]`), so refuse anything with `& < > " '` or control characters (`PatchError::BadText`). No escaping code needed.
6. `verify(original, patched, p)`: parse both with `binds::parse`; the patched file must (a) parse, (b) equal the original parse except for that command's slot, which must equal the wanted control and modifiers (compare `BindsFile` structs: `PartialEq` is already derived), and (c) differ from the original bytes only inside the patched region: `common prefix + common suffix` length check (prefix/suffix of the two byte strings must cover everything outside the slot element's old range). This one function is both the pre-write self-check and the read-back check (item 4).

Duplicated-slot hazard: Elite sometimes writes the same `Primary` twice for a command? Not seen; the parser's `find` (first) is the rule; the patch uses the same first. If `<Primary>` is missing (a command with only `<Secondary>`), the patch inserts nothing and refuses ("this command has no Primary line"): inserting new elements is out of scope for step 2a; for axes `Binding` is always there. Unverified: whether Elite ever omits a slot element for a button command. Recommend refusing (clear message) rather than guessing.

## 2. Backup: name and place

User's wording: "a dated backup of the file (or the Bindings folder)". Recommendation: **the file, not the folder**, for Rebind; **the folder's changed files** for Make Active.

- Place: `<plugin data folder>\backups\<yyyy-mm-dd_hh-mm-ss>\` ( = `<data folder>\plugins\elite-dangerous\data\backups\...`, E: or wherever the user's data folder is; never inside Elite's folder, so the game's own `*.backup` files and Elite's folder stay clean). Inside: a copy of each file about to change under its own name (`Custom.4.2.binds`, `StartPreset.4.start`) plus `backup.json` `{when, reason: "rebind"|"make-active", files:[{name, sha256, bytes}], path_of_origin}`.
- Why not inside Elite's Bindings folder: Elite lists every `*.binds` it finds there as a selectable preset and writes its own `.backup`; our extra files there would show up in the game. (Observed in code/share.md: the user's folder already holds game-made `*.backup` files and `BindingLoadingErrors.log`.)
- Why the file and not the folder for Rebind: the folder holds every area's file and the user's others (could be hundreds of KB each; the user's own is ~200 KiB). Copying only what changes is smaller and each backup says exactly what it protects. Make Active also copies the whole Bindings folder (it adds a file and switches `StartPreset.4.start`): since it writes two files, back up those two (the added file does not exist yet: record `"created": ["Mining.4.2.binds"]` in `backup.json`). A full folder copy is not needed to restore and is more I/O; offer it only if the user asks (the spec says "folder": decision for the user).
- Limit: keep the last N=30 backup folders, never delete the one an Undo needs; pruning is the plugin's, and only inside `data\backups`. Removal goes through the host's recycle-bin call, never `remove_dir_all` of anything outside our data folder.
- Who writes it: the **host** (item 5). Backups need `Clock` (dated name) which the host has; the plugin DLL has none besides `SystemTime`.

## 3. "Elite is running" check

- Host-side, `HostWorld::process_running(&self, names: &[&str]) -> bool`, real implementation `os_win::process_paths::running_programs(&WinProcesses, Some(names))` (non-empty = running); test fake returns a set value. Read only.
- Which names: the plugin asks (in its manifest or in the write request: `"gameProcesses": ["EliteDangerous64.exe", ...]`), host does not know Elite. Name `EliteDangerous64.exe` is from memory: **unverified**, must be confirmed in the game (also the launcher `EDLaunch.exe`: Elite's launcher writes nothing to Bindings, so refuse only on the game process; unverified whether the launcher can rewrite `StartPreset.4.start` on start).
- Check twice: at the popup's "Press" step (so the user learns early), and again inside the write function right before the backup (the race window is small; do not rely on the UI check).
- Failure of the check itself (snapshot fails -> empty list): ToolHelp failure looks identical to "not running". Treat `running_programs` empty after `CreateToolhelp32Snapshot` failure as unknown: add `ProcessSource::processes` returning `Option` or a separate `snapshot_ok` (small change in os_win). Risk if skipped: writing while the game runs, where Elite rewrites the file on exit and wipes our patch. Also a "Elite closed after we wrote" case is harmless.
- Text for refusal (plain): "Elite Dangerous is running. Close it first: it saves its keybinds when it closes and would undo this change."

## 4. Read-back check

After `write_bytes` (host) re-read the file from disk: bytes must equal what was written (compare SHA-256 of the written bytes with a fresh read). Then ask the plugin (`verify_rebind {file, expected}` or have the host call the same `patch::verify` through a plugin method) to parse it and confirm the slot reads as chosen. On any mismatch or a read error: restore the backup's bytes with `write_bytes` at once and report "Elite's file did not read back as written; your file was put back from the backup." Also: re-stat before write; if the file's size or modified time changed since it was read for the patch (another program, a second Gremlin), refuse ("the file changed while you were choosing: try again").
- A game-side read-back (Elite really accepts it) cannot be done offline; Elite writes `BindingLoadingErrors.log` when it rejects a file: that log is readable but after a game start; mention as a live check with the user (not in tests).

## 5. Undo and History: who owns the file restore

Recommendation: **the host owns every write, backup, History entry and restore; the plugin owns only the knowledge of Elite's format** (patch and verify as pure functions, key and device tables). Reasons:
1. History, Clock, the process list, the recycle bin and the real-mode guard are host things; the plugin DLL has none and must stay a library of pure functions that never touches a path outside its data folder in real mode (rules: "Elite's file writes are real ports", code/rules.md line 56).
2. A third-party plugin should not be able to write arbitrary paths: a generic host service with an allow-list is the same safety as the existing "plugin never changes the profile itself" rule (DESIGN 1).

Contract addition (CONTRACT section 5/6, needs the lead): new host call on the `plugin` bridge and a new `HostWorld` method:

```
plugin.writeFiles(json) -> string     // {ok, text, undo: bool}
{ "title": "Rebind Landing Gear in Elite",            // the History title (plugin-named)
  "folder": "<abs path of the folder the files are in>",   // must equal the folder the plugin told the host at start/settings ("allowedWriteFolders" in the manifest 'writes')
  "gameProcesses": ["EliteDangerous64.exe"],
  "files": [ {"name": "Custom.4.2.binds",
              "baseSha256": "<hash of the bytes the patch was made from>",
              "newBase64": "<whole new file>",             // or "create": true for a new file
              "verifyMethod": "verify_rebind", "verifyArgs": {...} } ] }
```
Host steps (one function, new owner e.g. `app/src/plugin_host/files.rs`, trait method `HostWorld::write_files(&self, plugin, request) -> Result<WriteDone, String>`):
1. Checks: plugin on; `folder` is one the manifest `reads/writes` lists (add a `writes` list to `Manifest` next to `reads`; shown in the Plugins window details and in the Turn-on question: that is a spec change, "can write files in: ..."); file names have no separator or `..`, extension in the manifest's list (`.binds`, `StartPreset.4.start`); size cap 4 MiB; `real_mode::refused()` respected (a test-mode run only inside `GREMLIN_TEST_PLUGINS_DIR`, same rule as `settings::folder_allowed`).
2. Game-running check (item 3).
3. Re-read each file, compare `baseSha256` (stale = refuse).
4. Backup (item 2) with `write_bytes`; also `history.keep_file(bytes, name)` of the before-bytes (History keeps its own copy, 90 days / 20 MB defaults, history.rs:61-62).
5. `write_bytes(path, new, clock)` per file. Make Active writes the added file FIRST and `StartPreset.4.start` LAST (so a failure in between never leaves the switch pointing at nothing).
6. Read-back (item 4); on failure restore from the backup.
7. History: `begin_group(title, "settings", None)` ... `record(...)` for each file ... `end_group` = **one entry**. Kind: new kind `plugin-file` (next to `library`) with `subject {plugin, folder, files:[{name, beforeKept, afterKept, existedBefore}]}`; area `settings` is the nearest existing (plugin switch entries already live there with kind `plugin`). A `restore_one_in` branch `kind == "plugin-file"` -> `host.restore_plugin_files(entry, which)` in `app/src/history_host.rs` (next to `restore_library` :739) which: refuses while the game runs, refuses if the file's current sha256 is neither the entry's "after" nor "before" (someone else changed it: say so, ask), then writes back kept bytes (`keep_file` content read via `files.kept_read`) with the same write/backup path (a restore is also a write: backs up first). "Created" files: Undo deletes them (to the recycle bin through `to_recycle_bin`) only if their sha256 is still the one written. This is new code in `core/src/history.rs` (shared file, lead owns), `app/src/history_host.rs`.
   - Also `is_library`-style helpers (history.rs:1840) classify entries; add the new kind where `kind == "library"` is checked (history.rs:1945, 2021, 2081, 2888) so the entry reads and lists right: **risk: at least 6 `kind ==` sites** need a look (not read in full).
8. Return `{ok: true, undo: true}` and remember a plugin-level Undo step: `Applier`'s `undo` map is for profile inputs; add a second stack `files_undo: HashMap<plugin, Vec<FileStep{entry_id, backup_dir}>>`, `undo()` pops whichever of the two is newer (keep one timeline per plugin, so the "Undo" button in the plugin window takes back the last thing, profile or file). The simplest honest rule: Undo in the window is for the last file write only while it's the plugin's newest step; otherwise "Undo" in History's Restore is the way. Decide with the user.

History vs rule "History is configuration only" (memory): a rebind is configuration of the game's keybinds, same class as a Library write; fine. No logging of key values beyond the title.

The plugin side stays simple: `rebind_prepare {area, command, slot, input|clear}` -> `{file, baseSha256, newBase64, verifyArgs, title, text: "Landing Gear: Primary L -> K"}` (does the patch, runs `verify` against its own result), and `verify_rebind {file, expected}` (parses a path under `eliteFolder`, returns ok or the difference). The window then calls `plugin.writeFiles(...)`. Dry-run preview (what will change) is the plugin's `text`.

Make Active (item 6) uses the same `writeFiles` with `create:true`.

## 6. Make Active (S26/S27)

- File name: own name inside and outside. Outside: `<Name>.<major>.<minor>.binds` (e.g. `Mining layout.4.2.binds`), the same version the user's Elite uses (take from the highest-versioned file the user's current preset has; the user's `Custom` is `Custom.4.2.binds`). Inside: `PresetName="Mining layout"` attribute patched on the root (an attribute-value patch like item 1 on the root element). Name collision (file exists, any case): add " 2" ... until free; never overwrite (the user's own `Custom` is taken, DESIGN 4). Reject names with `/ \ : .. ` and over 100 chars, same as `binds::parse_start_preset`'s rule.
- Content = the imported file's bytes with the vJoy/device substitutions applied (step 2 import work; patched with the same `patch` module extended to "replace every Device attribute value for index X", driven by the Choose-your-controls table). Nothing about this is built; reuse `binds::parse` for validation and `verify`.
- Switching: `StartPreset.4.start` is 4 lines (General, Ship, SRV, On Foot), LF, no final line end, 38 bytes in the user's file (code/share.md section 3). Patch by lines: replace only the lines of the chosen areas (S26's example: General, Ship, SRV, not On Foot), keep each line's text for the others, keep LF and NO final newline. Plugin function `start_preset_patch(original, [Option<new name>;4]) -> Vec<u8>` plus a test on exactly 38 bytes. Existing reader `binds::parse_start_preset` drops names with `/ \ :` (so a name that survives the reader is the same rule for writing).
- "Only add the file" = `files:[the new file]`, no StartPreset. "Change nothing in Elite" = nothing written (only the profile changes).
- Warning box content = `LibraryWarnings` (drawing 8) lines come from the plugin plan (`make_active_plan`): amber box says the file added, which areas switch, closed-Elite, commands without a control, and now **also the backup place** ("A copy of the files it changes is kept in <backup folder>").
- Both are one History entry (item 5): group of {added file, StartPreset}.
- Order/crash safety: write the added file, read it back, then write StartPreset, read it back; if the second fails, restore StartPreset from backup and leave (or delete) the added file per the same Undo.
- Elite takes the added file and the switch, whether it sees vJoy buttons above 32, which index it gives each vJoy device: all **still to be checked in the game** (DESIGN section 7); Rebind to vJoy buttons has the same index question (`vjoy_order.json`, the "confirm once" step; vJoy_for default N+1 is unconfirmed).

## 7. Where "a heard control -> Elite's device/key text" lives

Recommended owner: **the plugin** (`plugin_elite/src/control_text.rs`, new), because Elite's names are Elite knowledge (like `keys.rs` and `offer.rs::parse_vjoy_key`, which does the reverse direction today). The host only supplies facts. Function:

```rust
pub struct Heard { device: String /*guid*/, device_name: String, kind: Kind /* key|mouse|button|axis|hat */, id: i64, direction: Option<String>, is_vjoy: bool, vjoy_id: Option<u32>, vid: Option<u16>, pid: Option<u16>, same_model_index: Option<u32> }
pub fn to_elite(heard: &Heard, order: &VjoyOrder, seen_devices: &[EliteDeviceName]) -> Result<(Control /*device, device_index, key*/), String>
```
Mapping:
- **Keyboard**: `Device="Keyboard"`, no DeviceIndex, `Key_<name>` from scan code + extended flag via `keys::name_of_scan`-inverse: a new `keys::elite_name_of_scan(scan, extended) -> Option<&str>` (the existing `name_of_scan` returns the SHOWN name, not the `Key_` id: add the raw one). Keys with `NoCounterpart` entries (reason set) are not offered. **Esc cannot be heard** (it cancels): Esc stays unbindable by this popup (mention it; a "Choose key..." list from `keys::entries()` in the right-click menu is the fallback, cheap, and also the only way to type keys the user's keyboard lacks). Modifiers: Elite's slot = main key + `Modifier` children: capture with the listener's multiple-inputs mode (several keys held; the last non-modifier key pressed is the Key, the held Ctrl/Shift/Alt are Modifiers), or press-modifier-then-key within the popup. Needs the bridge to add `key` (and `mouse`) to `set_event_types` for rebind mode: a new bridge call `pressControlFor(kinds)` or a `pressKey()` — change in `ui/src/plugin_bridge.rs` (HOST owner). Today `controlPressed` cannot report a keyboard key at all.
- **Mouse**: `Device="Mouse"`, `Key=Mouse_1..` (Elite names; the listener's mouse button identifier to Elite's number is unverified, code/bindings.md "Mouse_4 means is not checked").
- **vJoy** (a press on one of our vJoy devices: only possible when the user presses on the vJoy side; typically nobody presses vJoy directly, but the listener can hear vJoy feedback): `Device="vJoy"`, `DeviceIndex=<elite index for that vJoy>` from `VjoyOrder` reversed (`entry.vjoy == vjoy_id` -> `elite_index`; default N-1; unconfirmed rows flagged), `Key=Joy_<n>` (button), `Joy_POV<h><Up|Right|Down|Left>` (hat; diagonals have no Elite name: refuse "Elite has no diagonal"; the listener's `direction` is one of eight), `<axis name>` from the reverse of `axis_number` (1..8 -> X,Y,Z,RX,RY,RZ,U,V + "Axis"), `Pos_`/`Neg_` prefix = half axis (only when asked: the popup would need an "axis half" choice).
- **A physical stick by VID/PID**: Elite's file then names the stick itself: `Device="<VVVVPPPP>"` hex uppercase (vendor then product, 4 hex digits each) or a friendly name Elite knows for some devices (the fixture has `ThrustMasterWarthogJoystick`; DirectInput product names vs Elite's names list: **unverified**). Proposed order: (1) if the user's own file already has a Device whose name matches this stick (the plugin can't know which is which except via `VVVVPPPP` format: match by `VVVVPPPP` equality with the heard VID/PID); (2) else the `VVVVPPPP` form; (3) the friendly-name table is out of scope until a live check shows the game's own file (the user's file can say, read by the user, never by tests). `DeviceIndex` = 0-based position among devices with the same VID/PID in Elite's DirectInput order, which **Gremlin does not know** (`joystick_id` is dropped; code/bindings.md risk 4). Mitigation: for a single stick of its model leave DeviceIndex off (Elite omits it for index 0? unverified: the fixture's vJoy rows always carry DeviceIndex even for 0); for two sticks of one model, refuse with "two sticks of the same model: rebind in Elite itself" until the order is known. Button number: Gremlin's `id` for a button vs Elite's `Joy_N` (1-based in Elite; Gremlin's button identifiers 1-based? **unverified**, the vJoy side's offer.rs uses `Joy_<id>` with ids 1..=128 and the Map to vJoy `vjoy-input-id`, so the same base is used there; assume the same, verify live). Axis: heard `id` 1..8 as above; hat: `Joy_POV<id><Dir>`.
- Host supplies VID/PID: add `vid`, `pid`, `sameModelCount` to the `controlPressed` JSON (`pressed_json`, plugin_bridge.rs:173) from `DeviceSummary.vendor_id/product_id` through `plugins_port` (`vjoy_number` is the model: add `device_ids(guid) -> Option<(u16,u16)>` to `HostWorld`, `ProgramWorld` reading the device list; fake in tests). That is a small, backward compatible JSON addition (contract section 5). Without it the plugin cannot name a stick.
- Plugin method: `rebind_prepare {area, command, slot: "primary"|"secondary"|"binding", input: <controlPressed json + modifiers[]>}` -> as in item 5. The hearing itself stays host-side (`pressControl`), the QML popup: "Press a control. Esc cancels." (user-approved wording: "Press a control with Esc to cancel"), shows live `control_text` of what was heard, then confirm (or auto on release). An "In use" check (same control already used by another command in the same area, Elite allows it? unverified; the file `parse` can say which other command holds that control and the popup shows it) belongs in `rebind_prepare` as a warning line: "This control is also Gear Up in Ship."

## 8. Test plan (fake Bindings folder only, never the real one)

All under `CARGO_TARGET_TMPDIR`, as `tests/common/mod.rs::started` already does (fixtures copied into `<test_root>/<test>/Bindings`, `GREMLIN_TEST_PLUGINS_DIR` set; the plugin refuses the real standard folder in test mode: `settings::folder_allowed`). Host tests with a fake `HostWorld` (tests.rs pattern) and a temp USERPROFILE. No test starts a real Elite or enumerates real processes: `process_running` is a fake returning true/false.

Plugin crate (`plugin_elite/tests`): each says why it fails on the old code (no `patch` module).
1. `patch_changes_only_the_slot`: for Custom.4.2, fixture with CRLF and tab indentation (new fixture `Tabs.4.0.binds`: header, BOM variant, comments, duplicate `MouseGUI`): result differs from the input only inside the slot; prefix/suffix check; `verify` ok.
2. Cases: key->key, key->vJoy (adds DeviceIndex), vJoy->key (removes DeviceIndex), add modifier(s), remove modifiers, clear slot, Secondary slot, Binding slot for an axis, a command with `Primary` self-closing vs with children; file with and without final newline; BOM kept; the second `MouseGUI` untouched.
3. Refusals: unknown command, missing slot, bad characters (`"`, `&`), DTD file (`fixtures/dtd.binds`), oversized, non-UTF8.
4. `patch_then_parse_round_trip` property test over every command of every fixture and every slot: patch to a fixed control, parse, compare to expectation; patch back, bytes equal the original (idempotent round-trip where the original used the same style).
5. Key table: every name in `keys.json` round-trips `elite_name_of_scan(lookup(name))` (extends `key_table.rs`).
6. `control_text` mapping tests: keyboard with modifiers, vJoy button/hat/half axis with a confirmed and an unconfirmed order, hat diagonal refused, physical stick VID/PID (`231D0200` style), two-same-model refusal, Esc not offered.
7. `start_preset_patch`: exactly 38-byte fixture, LF, no final newline, only the chosen lines change.
8. Make Active preset file: new name, `PresetName` patched, collision gets a suffix, name rules.

Host (`app/src/plugin_host/tests.rs` pattern + a new `files` tests module):
9. `write_files` refuses while the fake says the game runs; refuses a stale `baseSha256`; refuses a folder not in the manifest's list; refuses `..` and separators; refuses over 4 MiB; refuses outside test dir when `real_mode` is off.
10. Happy path: backup folder made with `backup.json` and the old bytes; new file equals expected bytes; read-back ok; one History entry (fake `History` or the real one in a temp home, group count == 1).
11. Failure paths: read-back mismatch (fake writer corrupting) restores from backup; second file of Make Active failing restores StartPreset and leaves state as before; write failure leaves the file untouched (atomic).
12. Undo: restores exact before-bytes; refuses when the file changed since (sha mismatch); deletes a created file only when unchanged; Undo while the game runs refuses; History Restore of the entry works from the History window path (`restore_one_in` branch), including the entry surviving a restart (kept files).
13. Backup pruning keeps the newest N and never deletes outside `data\backups`.
14. End-to-end window test (the planned one in CONTRACT section 7): test-mode program with the example/Elite plugins and a fake Elite folder: right-click "Rebind key...", simulated press via the test hook for `controlPressed`, confirm, file changed, Undo, History shows one entry. Needs a test hook for the press (listener is real hardware otherwise): a plugin-bridge test method gated on `GREMLIN_TESTS=1`, like the other tests' injected inputs (not looked for in the code: unverified that one exists).
15. Guard tests: `test_real_mode_guard.py` list (code/rules.md line 56) gains the new write port; a test that no code path writes under `%LOCALAPPDATA%\Frontier Developments` when `GREMLIN_TESTS=1` (a unit test with the standard folder set to a temp one and `real_mode` off).
16. Spec/map: `test_spec_line.py`, `test_program_map_covers_files.py` (new files `patch.rs`, `control_text.rs`, `files.rs`), page 15 sections 2/3/4/5/10/11.

## 9. Risks, worst first

1. **Writing the user's real bindings**: a wrong patch loses their keys. Mitigations stack: dated backup outside Elite's folder, stale-hash check, exact-patch self-check (`verify`), read-back, one-click Undo, History keep. The backup must be written and read back BEFORE the first byte of the real file changes.
2. **The game is running or the launcher rewrites StartPreset**: refusal is only as good as the process name (unverified `EliteDangerous64.exe`); also Elite writes its keybinds on exit only when changed in game; if Elite is open the user's change is lost. Check by name list from the manifest, and re-check at write time.
3. **Device naming for physical sticks** (VID/PID text, friendly names, DeviceIndex order unknown to the program): wrong names make Elite ignore or reject the binding; Elite "rejects a whole file that names a device it doesn't know" (DESIGN 4), so a bad physical-stick name could make Elite reject the user's whole file (a bigger risk than for the add-a-file flow because it hits the user's own file). Mitigation: for physical sticks offer Rebind only after a one-time check against a device name already present in the user's file (same `VVVVPPPP` seen) or after the user confirms in the game; the first version could limit Rebind to keyboard, mouse and vJoy (the three the plugin already understands) and refuse sticks with "rebind a stick in Elite". Recommended, ask the user.
4. **Keyboard capture** needs listener kinds `key`/`mouse` and multiple inputs, which the plugin bridge does not do; Esc is both cancel and a valid Elite key; layout-independent scan codes are ok (places), but the shown name depends on the layout.
5. **History restore branch for files outside the program's folders is new code in shared files** (`history.rs`, `history_host.rs`, ~6 `kind ==` sites); rule: lead owns shared files.
6. **Host write service widens what a plugin can do** (S1/S5 say a plugin is a program that can do anything the user can; the manifest `writes` list and the Turn-on question must say it writes files, and where). A spec statement to add.
7. **Byte-exact patch edge cases**: BOM, CRLF vs LF mixing, tabs vs spaces, files with comments inside the slot, a slot written as `<Primary ... >` with children vs self-closing; XML entities in attribute values we don't touch (we copy bytes, safe); an attribute order differing from fixtures (we patch by node ranges, not by text search).
8. **Two writers**: Gremlin and Elite or a second Gremlin: stale-hash check and atomic swap with waits (module_file_io) cover it; antivirus holds are retried 4 times (~0.75 s) then an error with the file name.
9. **Backups growing unbounded**: prune N=30, show the place in the success text.
10. **The old S27 text "your own file isn't changed" in drawing 8** stays true for Make Active (adds a file) but for Rebind it is not: the Rebind popup needs its own warning text ("This changes your own keybinds file. A copy is kept in ...").

## 10. Files and signatures (summary of what would be added; nobody edited anything)

| Owner | File | Change |
|---|---|---|
| plugin (pure) | `plugin_elite/src/patch.rs` (new) | `patch`, `verify`, `start_preset_patch`, `preset_name_patch` |
| plugin | `plugin_elite/src/control_text.rs` (new) | `to_elite(heard, order, seen)`; `keys.rs`: `elite_name_of_scan` |
| plugin | `plugin_elite/src/dispatch.rs` | methods `rebind_prepare`, `verify_rebind`, `make_active_plan`, `make_active_prepare`; the first-wins rule shared with `binds::parse` |
| plugin | `binds.rs` | a raw reader (`read_bytes_limited`) that keeps the BOM; `Slot` unchanged |
| host | `app/src/plugin_host/files.rs` (new) | `write_files`, backup, process check call, History group, `restore_plugin_files` |
| host | `plugin_host/mod.rs` (trait `HostWorld`), `program.rs` | `process_running(&[&str])`, `write_files`, `device_ids(guid)`; `apply.rs` Undo stack extended |
| core | `core/src/plugins/manifest.rs`, `protocol.rs` | `writes` list, `gameProcesses`; Turn-on question text |
| core (lead) | `core/src/history.rs`, `app/src/history_host.rs` | kind `plugin-file` restore branch |
| ui | `ui/src/plugin_bridge.rs` | `writeFiles`, `pressControl` with kinds `key`/`mouse` + multiple, `vid`/`pid` in `controlPressed` |
| os_win | `process_paths.rs` | snapshot-failure signal (small) |
| QML | `plugins/elite-dangerous/ui/*.qml`: the "Press to Rebind Key" button (user wording), right-click menu "Rebind key..." among the other items the user wants, popup "Press a control" + "Esc cancels" |
| docs | `claude/program-map/15-plugins.md` S27 changed + new statements, section 12 decision, glossary ("Rebind"), Help | needs the user's answer first (change control) |

Open questions for the user: (a) backup: the file(s) that change (recommended) or the whole Bindings folder? (b) first version of Rebind: keyboard, mouse and vJoy only, physical sticks later after a live check (recommended)? (c) Esc cannot be bound from the popup; add a "Choose key..." list? (d) Undo button in the plugin window or History Restore only? (e) which Elite process names to treat as "Elite is running" (needs the game).
