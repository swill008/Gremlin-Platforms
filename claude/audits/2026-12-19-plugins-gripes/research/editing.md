# How existing tools write Elite Dangerous keybinds (.binds, StartPreset.4.start)

Research by R-EDIT, 2026-12-19, read-only (GitHub API and raw files; nothing cloned or run).
Paths below are repo-relative. B = `SudoKrondor/EliteIntel` `app/src/main/java/elite/intel/bindforge`; D = `SudoKrondor/EliteIntel` `docs/02-features/bindforge`.
Line numbers are from the files as fetched today; "~" means counted from a grep, not exact.

## Summary table (tool x the 7 points)

| Tool | 1 How it edits | 2 Backups | 3 Game-running check | 4 New preset / StartPreset | 5 Device names | 6 Read back / undo | 7 Warnings |
|---|---|---|---|---|---|---|---|
| EliteIntel BindForge (Java, B/**) | Exact-text patch of the bytes (regex), not a DOM rewrite; keeps BOM, CRLF, unknown XML, `PresetName`, versions. Edits held in memory, written only on APPLY | Zip of the whole config set before every write; 4 kinds (daily 30 d, before-changes newest 100, user, first-setup forever); outside the game folder | None found. Only a user warning: "Close the game's controls screen before applying" | Copy factory file as `<Name>.<major>.<minor>.binds`, set root `PresetName`, point all 4 StartPreset lines at it; `StartPreset.4.start` is the default new name; rename changes file name + PresetName + lines together | Reads/writes `Keyboard`, `Mouse`, `{NoDevice}`, 8-hex VID+PID, names from `DeviceMappings.xml`, `GamePad`; `Joy_N`, `Joy_POVnDir`, `Joy_XAxis`..`Joy_VAxis`; `Pad_*`/`GamePad_*` | Check of "what changed outside"; atomic temp+rename; restore from any backup zip (also backed up first). No re-parse proof after write found | "Elite only re-reads .binds when its Controls screen is opened"; game rebuilds the file and drops comments; updates can wipe files |
| ED-AFK (Python, `Quadstronaut/ED-AFK`) | Whole-file copy of a bundled `ED-AFK.4.2.binds`; StartPreset edited by line (line 2 only) | `StartPreset.4.start.ed-afk-backup`, once only | None | Installs `ED-AFK.4.2.binds`, swaps line 2 on launch, restores on exit | n/a (bundled file) | Restore = copy backup back | None |
| EliteBindings (Python, `drraccoony/EliteBindings`) | Full ElementTree rewrite, re-indented with tabs and CRLF | Timestamped copy before rename and restore | None | Import copies a file as `<stem>.<major>.<minor>.binds` and sets `PresetName`; never touches StartPreset | `Keyboard`, `Mouse`, 8-hex from VID+PID (Linux) | Soft-delete trash, restore | None |
| elite-dangerous-binds-editor (Python, `mholtmanns`) | Full ElementTree rewrite | `<stem>.<yyyymmdd-HHMMSS>.bak` beside the file, every save | None | None | Free-text `Device` | `.bak` copy | None |
| JoystickGobloon export plugin (Luau, `h0useRus`) | Host XML parse + write of the one active ship preset; fills only slots it owns | Not in the plugin (host) | None | Never writes built-in presets; errors and asks the player to save once in-game | `Keyboard`, `Mouse`, `{NoDevice}`, `1234BEAD` for vJoy, `DeviceIndex` attribute for twins | Returns a change list (added/changed/removed) | Needs the game to have written the player's own preset |
| EDFlightControl, EDLD, EliteNexus (`nexus-binds`) | Read only (resolve preset, parse) | n/a | n/a | Read `StartPreset.4.start`; highest `<name>.<major>.<minor>.binds` wins | - | - | - |

## Details

### 1. EliteIntel BindForge (the most complete)

How it edits
- Text patch, not a rewrite: "Surgical regex-based XML text editor - does not use a DOM Transformer so unrelated XML bytes are preserved byte-for-byte" (B/PACKAGE.md:111). A UTF-8 BOM is kept (PACKAGE.md:112).
- Writer methods take bytes and return `EditedBinds` (result + changed bytes): B/io/BindingsWriter.java; results `SAVED, NO_CHANGE, UNKNOWN_KEY, KEY_OCCUPIED, BINDING_NOT_FOUND, UNSUPPORTED_XML`, all but SAVED leave bytes unchanged (PACKAGE.md:129-131).
- It refuses to rewrite a slot with attributes other than `Device`/`Key`/`Hold`, or children other than `<Modifier>` and `<Hold>` (BindingsWriter.java:459-490, ~780).
- Slot write: keyboard slot, up to three `<Modifier Device="Keyboard" Key=.../>` children (BindingsWriter.java:561-563); user-edit path may write any device and Hold as `<Hold Value="1" />` child, or keep an existing `Hold` attribute (PACKAGE.md:133-144; BindingsWriter.java:823-839). `ToggleOn` is never touched (PACKAGE.md:143).
- Clear a slot: `Device="{NoDevice}" Key=""` (PACKAGE.md:127; BindingsWriter.java:237-238).
- Axis: rewrites `<Binding Device Key/>`, `<Inverted Value>`, `<Deadzone Value>` in place; deadzone as `%.8f` unless unchanged, in which case the original text is kept (BindingsWriter.java:853-876).
- Missing element: appended before `</Root>` with the file's own line ending, both slots `{NoDevice}` (BindingsWriter.java:228-241).
- Settings such as `MouseGUI` that appear twice are written in every copy (BindingsWriter.java:245-260 doc).
- Whole-file rules it follows (D/domain-knowledge/EliteDangerous-BindsFileFormat.md section 10, ~560-585): preserve unknown elements/attributes/order/formatting, validate XML, "Write atomically", keep the BOM.
- Root `PresetName`/`MajorVersion`/`MinorVersion`: kept; only `PresetName` is changed by create/rename, "every other byte kept" (B/storage/Create.java doc ~44-46; `withPresetName` ~103).

Backups
- One system, zip files, "every backup a zip" containing every `.binds`, `StartPreset.N.start`, and each installation's `DeviceMappings.xml` and `.buttonMap` (B/storage/Backups.java:38-45).
- Four kinds (Backups.java:96-111): Daily (first start each day, by age, default 30 days; options 30/60/90/180), Before changes (before every APPLY, RESTORE, check; newest 100 by default, 10-1000), User ("Backup Now", kept until deleted), First setup (forever). Defaults: D/file-manager.md:29-30, 445.
- Name `yyyy-MM-dd_HH-mm-ss.zip` plus `-N` if two share a second (Backups.java:74, 78). Written to a temp file then renamed (Backups.java:419-421). Never inside a game installation folder (D/file-manager.md:444).
- Backup is taken before anything is written (B/storage/WritePath.java:16-20, 33-36). A `backup-info.txt` in each zip records kind and what it was taken before (Backups.java:58, 558-559).

Game-running check
- Searched the files fetched (Apply, WritePath, LiveCopies, Backups, BindingsMonitor, BindingsWriter, PACKAGE.md) for `EliteDangerous`, "process", "running": no process check found. Only a user warning in APPLY's confirmation: "Close the game's controls screen before applying. Changes made in BindForge and in the game at the same time can be lost." (D/storage.md:571), which can be switched off per dialog (storage.md ~574-580).
- Elite overwriting on exit is not claimed; what is documented is that the game rebuilds the whole file from memory when a binding is changed in-game: an XML comment was gone afterwards (BindsFileFormat.md ~588-600, test 2026-09-01). So anything extra put in a `.binds` does not survive the next in-game change.

New preset vs edit in place
- Edit in place is the normal path (edits held, then APPLY). New preset = CREATE: copy a Frontier factory binds file, name `<name>.<major>.<minor>.binds` (version from the factory root, fallback 4.2), `PresetName` set to the name, all four lines set to the name (Create.java doc ~44-47, `fileName` ~83-91, FALLBACK_MAJOR/MINOR "4"/"2" at ~38-40). Name rule `[A-Za-z][A-Za-z0-9_-]*` (Create.java ~55).
- Rename = file name + `PresetName` + every preset line, together (B/storage/Rename.java:17, 168).
- `StartPreset`: "the set's highest-numbered `StartPreset.N.start`" is the preset file (B/storage/PresetEdits.java:18-19, 36-40); if none, added as `StartPreset.4.start` (PresetEdits.java:27). Four lines General, Ship, SRV, On Foot (PresetEdits.java:30). Written "CRLF between them, no line ending after the last" (PresetEdits.java:80-82). Unchanged lines are compared by value, not bytes (PresetEdits.java:60-62). APPLY refuses a preset file with an empty line or a name that matches no binds file it offers (PresetEdits.java:86-96). Real specimen: D/reference-data/StartPreset.4.start has lines `KeyboardMouseOnly`, `Custom`, `Custom`, `Custom`.
- Lines name factory presets too: a line resolves to the `<name>.<major>.<minor>.binds` in the bindings folder (highest version) else the factory `<name>.binds` in an installation's `ControlSchemes` (PACKAGE.md:51-57).

Device names in the file
- `Keyboard`, `Mouse`, `{NoDevice}` are the game's own spellings, never accepted in another case (PACKAGE.md:141-142).
- Controllers: "VID then PID, the order the game writes", upper-case hex (PACKAGE.md:149); e.g. `Device="334443F4"` (BindsFileFormat.md ~241, 298, 315); also a logical name from `DeviceMappings.xml`, e.g. `RVWAP`, `T-Rudder`, `vJoy`, `SaitekX52` (BindsFileFormat.md ~75-95, 288). Rule: a `Device=` is "either a name or an 8-hex-char ID" (BindsFileFormat.md:95). `DeviceMappings.xml` match is case-insensitive (BindsFileFormat.md ~356).
- Gamepad (Xbox etc.): `Device="GamePad"` with `Pad_A`, `Pad_LStickX`, `GamePad_FaceDown`, `Pos_Pad_LTrigger` tokens, never `Joy_N` (BindsFileFormat.md section 5.6, ~492-510).
- Keys: `Key_W`; `Joy_1` ("Off-by-one warning": game is 1-based, ~422); `Joy_POV1Up/Down/Left/Right`, POV2...; axes `Joy_XAxis, YAxis, ZAxis, RXAxis, RYAxis, RZAxis, UAxis, VAxis` (~390-397); half axes `Pos_Joy_XAxis`/`Neg_Joy_YAxis`, also valid as button `Key=` (~405-410). A non-English keyboard writes `Key_ß` itself (PACKAGE.md:139-140).
- Modifier cap is 3, enforced by press order (BindsFileFormat.md section 3.1, summary point 2).
- vJoy: the file may hold `Device="vJoy"` (BindsFileFormat.md ~209 `<Secondary Device="vJoy" Key="Joy_11" />`) because of a `DeviceMappings.xml` name, or a hex id; see JoystickGobloon below for `1234BEAD`.

Read back, validation, undo
- Writes go through one path: back up, save the working copy, write every live copy; "A failure in the first two stops it with nothing after written" (B/storage/WritePath.java:20-24).
- Live file written with `AtomicFiles.write` (temp then rename) after clearing and re-setting a read-only flag (B/storage/LiveCopies.java:413-436). A write is skipped if the bytes already match (LiveCopies.java:404).
- Pre-write check of the preset file (PresetEdits.check) and of what changed outside BindForge since last time (B/storage/BindingsCheck.java, Leftovers); files that are not the game's are moved, never deleted (D/storage.md ~833).
- Undo: RESTORE from any zip, and RESTORE itself takes a before-changes backup of what is there now (B/storage/Restore.java; Backups.java:122-126).
- A re-parse of the written bytes to prove the file loads: not found in what I read.

Warnings
- "Elite only re-reads `.binds` when its own in-game Controls screen is opened ... the single most important lifecycle gotcha for any external editor" (BindsFileFormat.md:533 / section 7, 11 point 3).
- A game update can overwrite or erase `.binds`, `StartPreset.4.start`, `DeviceMappings.xml`, `.buttonMap` (BindsFileFormat.md:532).
- `BindingLoadingErrors.log`: BindForge treats it as one of the game's own files; "moved, never deleted" exemption (D/storage.md:833, 887) and a check that "says nothing" counts it (storage.md:218). It does not parse it to find errors that I saw.
- The game saves `StartPreset.4.start` by emptying it and rewriting it, so a watcher reading at that moment finds no preset; BindForge retries up to a limit (B/io/BindsReloadRetry.java:14-18).
- Do not edit in BindForge and the game at once (storage.md:571).
- Version suffix `.4.2` is assigned by the game, "No external tool mints or should mint this number" (BindsFileFormat.md section 7, ~531); BindForge's CREATE reads it from the factory file but falls back to 4.2.

### 2. ED-AFK (`Quadstronaut/ED-AFK`, projects/ed-core/src/ed_core/binds_tool.py)
- Installs a bundled `ED-AFK.4.2.binds` by plain `write_text` (binds_tool.py:26-33), no merge into the user's own file.
- Swaps only line 2 (Ship) of `StartPreset.4.start` with `lines[1] = preset`, joined by `\n`, keeping a trailing newline if there was one (binds_tool.py:65-72). Note: this writes `\n`, whereas BindForge writes CRLF.
- Backup: `StartPreset.4.start.ed-afk-backup`, "Only create the backup once" so the original player setting is kept (binds_tool.py:15, 60-64); `restore_start_preset` copies it back (binds_tool.py:75-85).
- No game-running check seen; the swap happens "on launch" and restore "on exit", i.e. tied to the tool's own session.

### 3. EliteBindings (`drraccoony/EliteBindings`, eb/core/)
- Full re-serialise via ElementTree: "mutates the parsed ElementTree in place and re-serializes it" (eb/core/binds_xml.py:3-8); output re-indented with tabs and CRLF, declaration `<?xml version="1.0" encoding="UTF-8" ?>\r\n` (binds_xml.py:26-27, 202-205). Unknown elements survive. Comments would be lost by ElementTree (not tested). Slot write sets `Device`, `Key` and replaces `<Modifier>` children (binds_xml.py:55-63); axis `Inverted`/`Deadzone` as `%.8f` (binds_xml.py:120-135).
- Backups: `<backups>/<file name>/<yyyymmdd-HHMMSS><suffix>`, `shutil.copy2` before rename and restore; restore backs up the current file first (eb/core/backups.py:12-31). No retention. Delete = move to trash (backups.py:34-39).
- New preset: import requires `MajorVersion`/`MinorVersion`, name `<stem>.<major>.<minor>.binds`, refuses overwriting, sets `PresetName` to the stem; "the filename/PresetName pairing the rename trick relies on" (eb/core/profiles.py:30-58). It does not edit `StartPreset.4.start` (grep: no hit).
- Device ids: `Keyboard`, `Mouse`, else `f"{vid:04X}{pid:04X}"` from evdev on Linux (eb/core/devices.py:78-98).

### 4. elite-dangerous-binds-editor (`mholtmanns`, src/bindseditor/parser.py)
- Full ElementTree rewrite (`tree.write(... short_empty_elements=True)`, parser.py:75-76). Edit fields: device_id, key, modifiers, secondary_key, inverted (parser.py:184-240).
- Backup: `<stem>.<yyyymmdd-HHMMSS>.bak` beside the original, every save, default on (parser.py:246-252). Not in a separate folder, no limit, and these `.bak` files land in the game's Bindings folder.
- A secondary slot set from `{NoDevice}` becomes `Device="Keyboard"` (parser.py:40-41).

### 5. JoystickGobloon export plugin (`h0useRus/JoystickGobloon`, plugins/export/elite-dangerous/plugin.luau)
- Targets "the Ship line's preset is the file read and written. Built-in presets live in the install and are never written" (plugin.luau:4-5). If the Ship line is a built-in preset it raises an error telling the player to change one control in-game and save so the game writes their own preset (plugin.luau:~406).
- Parse -> change slots it owns -> `xml.write(doc)` (plugin.luau ~83, 535). It only replaces a slot that holds one of its own joystick inputs or the keys of actions the profile holds ("mine"); other inputs stay (plugin.luau ~72-81). Returns a change list added/changed/removed (plugin.luau ~148-152).
- Documents the `DeviceIndex` attribute on `Primary`/`Secondary` for two devices with the same ids: `<Primary Device="1234BEAD" DeviceIndex="1" Key="Joy_5" />` (plugin.luau:15, 22-23). vJoy "1234BEAD" (VID 1234, PID BEAD); second vJoy is `DeviceIndex` 1 (plugin.luau:22, ~441). It errors if the vJoy has no game id yet and asks the user to type it.
- Axis names: `Joy_XAxis, YAxis, ZAxis, RXAxis, RYAxis, RZAxis, UAxis, VAxis` mapped from DirectInput slots 1-8 (plugin.luau:28-37). `Pos_`/`Neg_` halves "kept as they are, never written" (plugin.luau:24).
- Empties a slot with `Device={NoDevice}`, `Key=""`, removes `DeviceIndex` and `Hold` (plugin.luau:~383-390).

### 6. Read-only tools (for the preset-resolution rule only)
- `DopeEx/EDFlightControl` src/game/binds_files.py:23-43: lines of `StartPreset.4.start` are General, Ship, SRV, On Foot; file = highest `<name>.<major>.<minor>.binds`; "A category is left out if its preset has no file, which is the case for the unmodified presets built into the game".
- `uruskan/EliteNexus` crates/nexus-binds/src/presets.rs:5-8, 249-263, 506-525: `Custom.3.0.binds` stays after upgrades; prefers the same major version as `StartPreset.N.start`; parses a BOM and CRLF; whole-file `StartPreset.start` (pre-Odyssey) has one line.
- `indevlin/EDLD` core/binds.py:133-153 reads `StartPreset.4.start` then `StartPreset.start`.

## Ideas worth taking

1. Patch the bytes, not the tree. Replace only the one slot's text, keep BOM, CRLF, tabs, attribute order, unknown elements. The Python rewrite tools (ElementTree) cannot promise comment/format preservation; BindForge's approach gives clean diffs and tiny risk.
2. Refuse unknown slot structure instead of guessing (`UNSUPPORTED_XML`): only attributes `Device`/`Key`/`Hold`, children `Modifier`/`Hold`.
3. Back up before writing, as a unit: copy `.binds` and `StartPreset.4.start` together; timestamped names `yyyy-MM-dd_HH-mm-ss`; keep count (100) plus daily by age (30 d); store outside the game folder; the restore itself takes a backup first.
4. Write atomically (temp file in the same folder, then rename) and handle a read-only flag.
5. New preset = copy file under `<Name>.<major>.<minor>.binds` (version taken from the source's root, fallback 4.2), set only the root `PresetName`, then change StartPreset lines. Rename = file name + `PresetName` + StartPreset lines in one step.
6. StartPreset form: four lines, CRLF between, no trailing newline (BindForge) - ED-AFK writes `\n`; the specimen is CRLF. Compare by value, so unchanged lines are not rewritten.
7. Edit only the needed StartPreset line (ED-AFK edits just line 2) and keep the original line in a one-time backup so the user's choice can be restored.
8. Do not overwrite built-in presets; if a section's preset is a factory one, copy it to a user preset first (JoystickGobloon errors instead; BindForge CREATE copies).
9. Write only slots the tool owns; leave the other slot (and Hold, ToggleOn) alone (JoystickGobloon "mine" rule; BindForge never touches ToggleOn).
10. Device spellings: write `Keyboard`/`Mouse`/`{NoDevice}` exactly; hex ids VID then PID upper-case; copy a Device string from an existing slot of the same controller where possible, and carry `DeviceIndex` for twin devices (JoystickGobloon).
11. Tell the user plainly: close the in-game Controls screen before applying; Elite re-reads on opening Controls (and a full restart is the safe fallback); the game rewrites the file when it saves, so extra data in it will not survive.
12. A game-running guard is cheap and no tool in this sample seems to have one (see below): checking for `EliteDangerous64.exe` and refusing or warning would go beyond the sample.
13. A change list per write (added/changed/removed per action) as the result shown to the user (JoystickGobloon).

## Not confirmed

- Game-running check: none found in BindForge or the other tools I read. I did not read every BindForge file (for example the UI side), so a check may exist outside storage/io. I searched EliteIntel and others for `EliteDangerous64`; the only hits were unrelated (ed-unofficial-patch, VR tools). Process name `EliteDangerous64.exe` is the known name, but I have no source in this sample using it for a write guard.
- Whether Elite overwrites a `.binds` on exit: not stated anywhere. What is documented is that the game rewrites from memory when a binding is changed in-game (BindsFileFormat.md ~588-600) and that it only re-reads on the Controls screen (line 533).
- `BindingLoadingErrors.log`: only mentioned as a file not to move; no tool read it for validation.
- Whether a plain CRLF vs LF mix matters to the game: not tested by any of them; BindForge keeps whichever the file has.
- Exact format of the vJoy `Device` in the user's file (`vJoy` vs `1234BEAD` vs `1234BEAD` with `DeviceIndex`): shown as possibilities by BindForge docs and JoystickGobloon; the real value depends on the user's `DeviceMappings.xml`; must be read from the user's own file or from a binding the game wrote.
- Keys beyond `Joy_1..N` for vJoy with more than 32 buttons: not looked up.
- EDRefCard, EDMC plugins, VoiceAttack profile generators, and "ED HOTAS generators": not read in this pass (time); EDRefCard is believed read-only but unverified here. A first search for "bindings generator" found only the repos listed.
- Line numbers marked "~" were not individually verified against the raw files.
