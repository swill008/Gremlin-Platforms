# Study: what plugin_elite must add for gripes-2 items 1, 5/12, 7, 8, 9, 10 (H-PLUGIN, 2026-12-19)

Read-only study of `native/crates/plugin_elite/src` at plugins/base. Nothing was built or run. Sources: `claude/audits/2026-12-19-plugins-gripes-2/README.md`, `claude/plans/2026-12-19-program-plugins/gripes/CONTRACT.md`, `research/features-players.md`, `features-tools.md`, `features-companions.md`, the fixtures in `native/crates/plugin_elite/tests/fixtures`, and the user's real `BindingLoadingErrors.log` (read only, quoted below). Words: "keybinds" throughout; "area" = General / Ship / SRV / On Foot.

## 0. What exists today (the facts the rest builds on)

- `dispatch.rs:141-174` method table. `Set::Game([Option<String>;4])` = the four preset names of StartPreset.4.start; `Set::Imported(Entry, PathBuf)` (`:88-93`). `area_file` (`:284`) finds each area's file in the Bindings folder, then the game's ControlSchemes folders. `all_commands(set)` (`:354`) = every command once, taken from its own area's file (area filter by the commands table).
- `binds.rs:35-40` `Command {id, primary, secondary, binding}`; `control_of` (`:70-85`) returns None for `{NoDevice}` or an empty Key, so **an unbound slot and a missing slot look the same**, and an unbound axis command (`<Binding Device="{NoDevice}" Key="" />`) parses as "no slots", losing the fact that it is an axis command.
- `dispatch.rs:1283-1308` `command_json`: `bound:[{slot, device, control, modifiers, text}]`, `offer`, `reason`. `text` is one string from `offer::slot_text` (`offer.rs:332`): "vJoy 1 Button 4 + vJoy 1 Button 12".
- `hardware.rs`: `their_devices`, `auto_choice` (same VID+PID, n-th twin to n-th twin, `:278`), `effective` (saved else auto, `:297`), `rows` (`:314`), `their_slot_text`, `mine_slot_text`, `heard_for` (their control as the user's device would report it, `:396`). `hardware` and `set_hardware` refuse the active keybinds (`dispatch.rs:734-746` `imported_file`, error `not_imported`).
- `dispatch.rs:1193-1230` `swapped_text(slot, swaps, devices)`: None when nothing in the slot is a stick/pad; `ControlText::none()` (slot emptied) when a stick has no swap or the control cannot be named. This is exactly right for Make Active (no swap = left empty) and **wrong for a move of one device only** (see item 5/12).
- `make_active_plan` (`:1032-1111`) already does "patch every slot through `patch::set_slot`, then `file_plan(...)`". `rebind_plan` (`:968-1026`) refuses files outside the Bindings folder (`not_in_bindings`). `file_plan` (`:1171`) gives `{path, bytes_b64, expectHash, newHash, create}`.
- `in_use.rs`: `sign_of_slot` (`:108`) reduces a slot to a sign string (key / vjoy / stick); `in_use()` (`:144`) compares one control against every command. Overlap rule `info.area == area || info.area == "general" || area == "general"` (`:162`). Sticks with modifiers give no sign (`:120`).
- `store.rs`: store folder `<data>/keybinds/` (`index.json`, `<id>.binds`, `<id>.hardware.json`); `sha256_hex`, `to_b64`, `read_bytes_limited`, `file_date` (date only, no time).
- `settings.rs`: `<data>/settings.json` with `bindingsFolder`, `gameFolder` only. No plugin background call exists (`dispatch` has no `tick`; host `plugin_host/*` has no timer or watcher; gripes 14-16 are the planned general features).
- Host `devices()` (`app/src/plugin_host/program.rs:211-227`) lists only plugged devices: `{guid, name, vid, pid, plugged:true}`. It carries no `isVjoy`/`vjoyId` and no button, axis or hat counts, but `plugin.device_ids`/`hardware::mine_of` read `isVjoy` and `vjoyId` (`dispatch.rs:923-962`). vJoy sizes come from a separate `vjoy_devices()` (`program.rs:176`: `{id, buttons, axes, hats}`).
- Real log, read from `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings\BindingLoadingErrors.log` on this PC (4 lines, no timestamp, no file path per line):
  ```
  There where errors when loading preset file: Custom.4.2.binds
  There are multiple entries of binding "MouseGUI" Only the first will be used
  There are multiple entries of binding "MouseGUI" Only the first will be used
  Missing devices: GamePad
  ```
  Note the game's own typo "There where". The fixtures `Custom.4.2.binds` use only Keyboard, Mouse, vJoy, ThrustMasterWarthogJoystick, `{NoDevice}`: **no GamePad is in the fixture file even though the log says "Missing devices: GamePad"** (the fixture copy may differ from the user's current file, or GamePad comes from another file; `claude/plans/.../code/find.md:41` already flags this). So device names in the log cannot be assumed to come from the active file; report them as the log says.

## Item 1: Keyboard and Controller columns

### Plugin work

1. `binds.rs`: add the command's shape. In `parse` (`:109-139`), `is_button` / `has_binding` are already computed per node; store `shape: Shape` (`Button` = has Primary or Secondary element, `Axis` = has a Binding element) on `Command`. Needed because an unbound axis command otherwise has `binding: None`. (Elite writes `<Binding Device="{NoDevice}" Key="" />` for an unbound axis; unverified for every axis command, assumed from the fixture rows and the write path, which treats Binding as the axis slot.)
2. `offer.rs`: new `pub fn slot_parts(slot, order, mappings) -> SlotText` returning the split text:
   - `kind`: `"keyboard"` (device Keyboard), `"mouse"` (device Mouse), `"controller"` (vJoy, stick, GamePad). A slot whose modifiers include a controller part counts as controller; a slot whose main control is a key but whose modifier is a controller is odd (offer.rs `plan_keys` refuses it); report it as `controller`, text unchanged.
   - `device`: shown once. vJoy: "vJoy 1" (`order.vjoy_for`, same call as `control_text`, `offer.rs:317`). Stick: `hardware::device_name` through `DeviceMappings` ("Thrust Master Warthog Joystick", "Device 231D 0200"). GamePad: "Gamepad". Keyboard and mouse: "" (the column heading says it).
   - `control`: only the control text without the device: "Button 11", "Hat 1 north", "Axis 4 (upper half)" (`offer::joy_text`, `:390`), "Left Control + L" (`keys::display_name`), "Mouse 1".
   - A combination names its device once: modifiers and main on the same device give `device:"vJoy 1"`, `control:"Button 4 + Button 12"`. Modifiers on different devices (rare): `device:"vJoy 1 + Warthog"`, `control:"Button 4 + Button 12"`, plus `parts:[{device, control}]` so the window can show each if it wants. (The mock-up shows "vJoy 1 · Button 4 + Button 12".)
3. `dispatch.rs` `command_json` (`:1283`): replace the `text` field of each `bound` entry (delete `text` after the QML stops using it: `Main.qml:472-474` search text still reads `bound[i].text`, and `CompareView.qml:114` is unrelated) and add per command:
   ```json
   {
     "id": "...", "name": "...", "offer": "...", "reason": "...",
     "bound": [{"slot":"primary","kind":"keyboard","device":"","control":"W","modifiers":["Key_LeftControl"],"text":"..."}],
     "keyboard":   {"possible": true,  "state": "bound"|"empty", "items": [{"slot","device","control","text"}]},
     "controller": {"possible": true,  "state": "bound"|"empty", "items": [{"slot","device","control","text"}]},
     "shape": "button"|"axis"
   }
   ```
   Cell rules from the user's answer: `state:"bound"` shows the items (two slots of one kind: two items, the window joins them with a line break or comma); `state:"empty"` with `possible:true` shows "—"; `possible:false` means blank (no dash). `keyboard.possible = (shape == "button")` (an axis command takes no key; mouse buttons count in the Keyboard column, see risk 1). `controller.possible = true` for both shapes. For an imported set the same fields describe their file as today (`theirs`/`mine` stay).
4. `list_commands` rows are the carrier (`command_json` is used there). `make_binding`, `changes`, `find` need nothing.

### Tests to add (`tests/plugin_methods.rs`)
- Fixture `Custom.4.2.binds`: a command with Primary keyboard + Secondary vJoy gives `keyboard.items` one entry, `controller.items` one entry with `device:"vJoy 1"`, `control:"Button 11"` (use the real fixture rows).
- A vJoy combination `Joy_4` + modifier `Joy_12` gives `device` once ("vJoy 1") and `control` "Button 4 + Button 12". Fails on old code: no `controller` field.
- An axis command (fixture `Joy_XAxis` Binding): `keyboard.possible == false`, `controller.state == "bound"`. An unbound axis command (add a `<Binding Device="{NoDevice}" Key="" />` row to a new small fixture): `keyboard.possible == false`, `controller.state == "empty"`, `shape == "axis"`. Fails on old code: shape unknown.
- A button command with nothing bound: both `state:"empty"`, both `possible:true`.
- A stick (`ThrustMasterWarthogJoystick`) slot with the fixture's DeviceMappings: device text is the spaced name.

### Risks
1. Where a mouse button goes. The user named two columns, keyboard and controller. Proposed: mouse in Keyboard (it is a keyboard-and-mouse column). Ask or note it.
2. `shape` for commands the commands table (`commands.json`) knows but the file omits entirely: the file element does not exist, so shape is unknown. Fall back to the table: a command with an `axis` flag in `commands.json` if there is one (not checked: table fields are id, area, group, order, name). If the table has no shape, a command missing from the file gets `keyboard.possible:true, controller.possible:true`.
3. `bound[].text` is used by the window's search; keep a combined string in `text` until the window moves, then delete it (no legacy compatibility, so delete in the same batch as the QML).

## Item 5 and 12: one Hardware section for every keybinds, Reset to Default, Apply (own keybinds move)

Item 11 ("Move a stick's binds") is replaced by item 12; one set of methods serves both.

### `hardware` for the game's own keybinds

- `dispatch.rs:787 hardware` and `:794 set_hardware`: stop calling `imported_file`. New helper `device_rows(set, args)`:
  - Imported: as today (their file, `their_devices`).
  - Game: `all_commands(&set)` (the area-filtered, deduplicated list, so counts are commands, not slot lines), then count devices per command. Refactor `import::devices_of(file)` (`import.rs:86`) to `devices_of_commands(iter: impl Iterator<Item=&Command>)` and keep `devices_of(file)` as a one-line wrapper only if still used (otherwise delete it; no leftover).
- `hardware::TheirDevice` becomes the generic "device of these keybinds" (rename optional; keep names to limit the diff). Reply row gains:
  ```json
  {"key","name","vid","pid","commands","kind","swap","auto",
   "target": {"guid","name","vid","pid"} | {"empty":true} | {"same":true},
   "default": same shape as target, "isDefault": true|false,
   "areas": {"general":n,"ship":n,"srv":n,"on-foot":n}}
  ```
  `swap` stays for compatibility with the built QML only until the Hardware section is rewritten; then delete `swap`/`auto` and keep `target`/`default`/`isDefault` (design-for-change rule, unreleased).
- Counts per area ("with counts per area" for item 8 and the Hardware row tooltip): add `areas` from `info.area` of each command.
- Targets and defaults (user: "the defaults are mine"):
  - Own keybinds: default target = the user's same device. Use `auto_choice` (same VID+PID, n-th twin) over the `devices` argument; if no plugged device has that VID/PID (unplugged, or the device name has no DeviceMappings entry so VID/PID is unknown), default = `{"same":true}`, meaning "leave this device's lines as they are". So by default `move_plan` changes nothing.
  - Imported: default = `auto_choice` else `{"empty":true}` (today: no entry in `swaps`, shown as `{}`; make the default explicit so the drop-down shows "Nothing: leave these empty" as the selected row).
  - `isDefault` = the target equals the default (drives the Reset to Default button enabling).
- Saved choices: imported keybinds keep `<id>.hardware.json` as today (needed for Make Active). **Own keybinds: do not save**; the drop-downs live in the window until Apply or Reset (an own choice is a one-shot edit of Elite's file, not a standing setting). This avoids a `game.hardware.json` and the id clash risk (an import named "Game" would slug to `game`; `store.rs:84` slug has no reserved ids). If saving own choices is wanted later, reserve `game` and `active` in `Store::add`.
- `set_hardware` for own keybinds returns `not_saved` (or just rows with the given choice echoed). Simplest: `set_hardware` stays imported-only; the window sends the own choices only in `move_plan`. Say so in the contract.
- `kind`: vJoy rows stay informational without a drop-down (imports keep their vJoy as today, `Kind::swappable()` `hardware.rs:45`). The user's own binds are mostly vJoy; Move for vJoy-to-other is a larger question (see risk 2).

### `move_plan {keybinds, moves, devices}`

```json
request: {"keybinds":"game","moves":[{"from":"ThrustMasterWarthogJoystick:0","to":{"guid":"...","name":"...","vid":"044F","pid":"0402"}},
                                     {"from":"231D0200:0","to":{"empty":true}}],
          "devices":[...host devices...]}
reply:   {"files":[file_plan...], "label":"Move Warthog binds to Stick in Elite",
          "check":{"commands":N,"slots":N,
                   "perDevice":[{"from","fromName","to","toName","commands","slots"}],
                   "missingButtons":[{"command","name","area","control":"Button 40","onTarget":"Stick (32 buttons)"}],
                   "cleared":["Cargo Scoop", ...],
                   "untouched":N},
          "text":["N commands move from X to Y.", "M of them use buttons Y does not have: ...", "K stay empty: ..."]}
```
Method names used by the window: `hardware {keybinds, devices}` -> rows; `move_plan` -> plan + check; apply through the host's `applyFiles(plan.files, plan.label)` as Rebind does (backup, Undo, History kind `plugin-file` already exist, `files.rs`).

Implementation, in a new `moves.rs` (keeps `dispatch.rs` from growing; it is 1383 lines):
1. Only the active keybinds (like `rebind_plan`, `dispatch.rs:969`): `refused` otherwise. For imported keybinds the swap happens in Make Active, not here.
2. Files: the distinct files of the four areas (`area_file` for idx 0..4, dedupe by path; the game often names one file for all four). Each must be directly in the Bindings folder (`path.parent() == folder`, same check and same `not_in_bindings` text as `rebind_plan:994-999`); otherwise the whole call refuses (a game preset in the game folder cannot be patched; the existing text applies).
3. Per file: raw bytes (`store::read_bytes_limited`), parse (`binds::parse`), then for **every command in the file** (not only the area's; "all slots of that device rewritten"), each bound slot: new helper `moved_text(slot, &moves, &devices) -> Option<ControlText>`:
   - None unless some part (main control or a modifier) belongs to a moved `from` key (`import::key_of(c)`).
   - For parts not moved, write them as they are. `kept_part` (`dispatch.rs:1182`) copies `device_index` only for vJoy; for an own stick or gamepad part that must stay, copy `device_index` when the source element had a `DeviceIndex` attribute. `binds::Control` stores 0 when the attribute is absent, so add `has_index: bool` to `binds::Control` (`control_of`, `:76-79`) or write the index when non-zero for non-vJoy (cannot tell "0" from "none"; adding `has_index` is exact). Do not reuse `swapped_text`: its `_ => None` case empties the slot for any stick that has no swap (right for Make Active, wrong here).
   - Moved part: target `Swap::Device(m)` -> `hardware::heard_for(c, m)` then `control_text::from_heard(&heard, devices)` (same as `swapped_text:1201-1213`); `Swap::Empty` or a control that cannot be named (`from_heard` error: e.g. axis number 9, hat 5) -> whole slot `ControlText::none()` and the command is listed in `cleared`.
   - `{same:true}` or a missing `moves` entry: untouched.
4. `patch::set_slot` for each changed slot (`patch.rs:299`), chained on the bytes (as `make_active_plan:1072`), then verify: re-parse the result (`binds::parse`), compare every changed (command, slot) with the expected control and the count of commands with the original; any mismatch -> error `patch_failed`, nothing planned. Add `patch::verify_many(raw, new, &[Expect])` rather than reusing the single-slot `verify_change`.
5. `file_plan(&path, &raw, &new, false)` per changed file (expectHash of the bytes read). If a moved file ends byte-identical (device not in that file) it is left out of `files`.
6. The check data:
   - `perDevice` and `commands/slots` come from the loop.
   - `missingButtons`: needs the target device's button/hat/axis counts. **The host `devices()` has none** (`program.rs:211`; counts exist only for vJoy through `vjoy_devices`). Cross-owner need (B2, host `devices()` plus bridge): add `"buttons": n, "axes": n, "hats": n` per device (button_count, axes.len(), hat_count are already on the driver's device record, as `vjoy_devices` shows). The plugin reads `d.buttons/axes/hats` from the `devices` argument; when the counts are missing it reports `missingButtons` as null and the text says "Gremlin could not check whether the buttons exist".
   - `cleared`: command names whose slot ended empty (target Empty, or control with no Elite name).
   - Plain-words `text` lines, so the window just shows them above the Apply button.
7. Tests (`tests/keybinds.rs`, new fixture copy of `Alex.binds` into the test Bindings folder):
   - Own Warthog -> another stick: every slot of that device rewritten, other slots and all other bytes identical (BOM, CRLF kept: reuse patch tests' byte-identity helper).
   - Two devices moved at once, one to Empty: that device's slots become `{NoDevice}`, `cleared` lists them.
   - A combination whose modifier is the moved stick and main is vJoy: written with the kept vJoy part and the moved modifier.
   - A button above the target's count appears in `missingButtons` (needs `buttons` in the `devices` argument); with no counts the reply says unchecked.
   - Default (no moves / all `same`) gives `files: []`.
   - Preset in the game folder: `not_in_bindings`.
   - Twin sticks (two of one model, `DeviceIndex` present on the kept part): the untouched twin keeps its `DeviceIndex` (fails if `kept_part` drops it).
   - `hardware` for the game returns rows with counts equal to the number of commands using that device, `default` = same device when plugged, `{same:true}` when not, imported default `{empty:true}` when no same model. Fails on old code: `not_imported`.

### Risks
1. `from_heard` for a stick needs `DeviceId.device_index` for twins; `device_ids` (`:952`) marks it "ASSUMED, check in the game". A move between twins is only as good as that assumption.
2. vJoy rows: the user's own keybinds mostly use vJoy; if moving vJoy to vJoy (or a stick to a vJoy device) is wanted, `Kind::swappable` and `heard_for` need vJoy paths. Not in v1 here; ask.
3. VID/PID order inside the 8-hex device name is unproven (`hardware.rs:11`); the "same device" default for an own stick written as a hex name depends on it. A name from `DeviceMappings.xml` is exact.
4. Writing while Elite runs is allowed (user decision), but Elite only re-reads on the Controls screen (research editing.md:66), so Elite may overwrite the moved file on exit. Existing risk; Apply's text should say "Open the Controls screen in Elite to load it".
5. Big plans: 422 commands x full reparse in a loop is fine (~tens of ms) but cap `moves` at 64 and files at the host's `MAX_FILES` 16 (`files.rs:43`).

## Item 7: Not bound filter

Nothing beyond `list_commands`. With item 1 each row already carries `keyboard.state` and `controller.state`; "not bound" = both `empty` (or `bound` empty). The window filters its own list. One small plugin addition only if the per-area count badge is wanted without loading each area: add `unbound` to the `areas` reply (`dispatch.rs:369-385`): count of commands with `bound_slots().is_empty()`, same loop, cheap, plus a test. Note `commands.json` commands that the file lacks entirely are not in `items` (the list only has commands present in the file), so "every command with nothing bound" under-counts commands the table knows but the file omits. Decide: also list table commands missing from the file as "not bound" (`area_commands` would add `CommandInfo` rows with no `Command`); recommended only after checking how often Elite's saved files omit commands (unverified). Default: not included.

## Item 8: Missing devices check and BindingLoadingErrors.log

### `device_check {keybinds?, devices}`

```json
reply: {"devices":[{"key","name","kind","vid","pid","commands":N,"areas":{"general":n,...},"plugged":true|false|null,"how":"..."}],
        "missing":[... only the not plugged ones ...],
        "text":"Elite will not load these keybinds: Warthog is not plugged in (41 commands: Ship 38, General 3).",
        "log": <the reading of the log, below>}
```
- Device list: the same `device_rows` as `hardware` (item 5), over the active (or named) keybinds, with `areas` counts.
- Plugged test, per kind, from the call's `devices` (host `devices()`, plugged only):
  - Keyboard, Mouse: always present (never reported).
  - Stick: VID/PID from `vid_pid` (8 hex or `DeviceMappings.xml`); plugged when any host device has the same VID+PID; `plugged:null` when VID/PID unknown (name not in DeviceMappings): say "can't tell" rather than "missing".
  - vJoy: `Device="vJoy"`, `DeviceIndex` n -> vJoy number `order.vjoy_for(n)` (same as `control_text`). Plugged when that vJoy number is among the host's vJoy devices: the window passes `isVjoy` and `vjoyId` already expected by `device_ids`; the host `devices()` does not give them yet (B2: add `isVjoy`, `vjoyId`; `vjoy_number` exists, `program.rs:200`).
  - GamePad: unverified how Elite names an Xbox pad. Treat Gamepad as plugged when any device is an Xbox-class/gamepad (name contains "xbox", "gamepad" or "controller", case-insensitive), else unknown. Flag unverified. Note the real log reports exactly "Missing devices: GamePad".
- The check runs for the active keybinds on the Bindings folder read; the window can call it on open and the host can call it again from the notice/events features (gripes 14 and 16) with the devices from the program.

### BindingLoadingErrors.log

- Location: `<Bindings folder>\BindingLoadingErrors.log` (confirmed on this PC, same folder as StartPreset). Read with `read_text_limited(…, 256 KiB)`; absent file = no errors (`present:false`).
- Real format (above): plain text, one message per line, **no timestamps, no per-line file name**. The "There where errors when loading preset file: <file>" line is a header that names the file; lines after it belong to it (assumed from the 4 lines on this PC; only one header seen).
- The plugin returns the reading as `{present, file, modified, mtime_utc, lines:[{raw, kind, params, text, fix}], newerThanKeybinds:bool}`:
  | raw pattern | kind | plain text | fix offered |
  |---|---|---|---|
  | `There where errors when loading preset file: X` | `header` | "Elite had errors loading X." | none |
  | `There are multiple entries of binding "N" Only the first will be used` | `duplicate` | "N appears twice in the file; Elite uses the first (harmless)." | none (known harmless: the plugin's own reader already keeps the first, `binds.rs:120`) |
  | `Missing devices: A, B` (comma separated, device names as in the file) | `missing_devices` | "These devices were not plugged in when Elite loaded: A, B. Elite skipped the keybinds file." | "Plug them in, or Move their binds to another device (Hardware)" |
  | `Failed to find GUID for device ...` (from the forum threads in features-players.md:13-16; exact wording unverified, the real log here does not have it) | `no_guid` | "Elite could not find device ... (its id changed, e.g. a different USB port)." | Move binds in Hardware |
  | anything else | `other` | the raw line, unchanged | none |
  The table is a static match on the pattern in `device_check.rs`; unknown lines are shown raw, never dropped. Failed/unknown patterns marked unverified in the code comment.
- `newerThanKeybinds`: the log's file time vs the active file's time: if the log is older than the active binds file the errors may be stale; show "from before your last change" (cheap, uses `fs::metadata().modified()`; store.rs `file_date` is date-only so use a new `store::file_time`).
- The device names in the `Missing devices` line are matched against the active keybinds' devices (`kind_of(name)`), so the window can say whether the missing device is in the active keybinds. The fixture mismatch (log says GamePad; fixture has none) means a device named only in the log is shown as "named by Elite's log, not found in your active keybinds" (do not hide it).

### Tests
- `tests/device_check.rs` (new): Warthog (stick) not in `devices` -> in `missing` with command counts per area; present -> not listed; keyboard/mouse never listed; unknown VID/PID -> `plugged:null`; a vJoy index with no matching vJoy device -> missing.
- Log reader: the exact 4 lines above in a test copy of the file -> kinds `header`, `duplicate`, `duplicate`, `missing_devices` with `params:["GamePad"]`; missing file -> `present:false`; an unknown line stays `other` with the raw text; a 1 MiB file is refused or truncated without panic.
- Fails on old code: neither method exists.

### Risks
- The log's wording for other failures is unverified (only these three lines seen on this PC); `other` shows raw text so no failure is hidden.
- The log is rewritten by Elite on each start; a stale log must not be shown as current (hence `newerThanKeybinds` and `mtime`).
- Host `devices()` lists only devices the driver lists; "plugged" in the contract (`[{guid,name,vid,pid,plugged}]`) is always true. Needs the vJoy fields noted above.

## Item 9: watch the Bindings folder, dated snapshots, restore

### Hosting facts that decide the design
- The plugin has no timer and no way to hear from the host; gripes 14-16 (notices, folder watching, program events) are general host features not built yet. The plugin therefore gets **a method the host calls**; the host owns the timer (every few seconds while the plugin is enabled, setting on by default) or the watch (gripe 15). Either way the plugin side is the same function.
- All writes to Elite's files by Gremlin go through the host's `apply_files` (`files.rs`: backup of only the changed files, last 30 kept, History `plugin-file`). Snapshots for outside changes are a separate store (below), not those backups.

### Plugin methods

`files_changed {}` (called by the host's watch or `tick {}`; same body; `tick` = "check now", returns what changed) -> `{changed:[{path, name, kind:"binds"|"start"|"log", was:{hash,size,mtime}|null, now:{hash,size,mtime}|null, ours:bool, snapshot:id|null}], watched:[names], setting:{watch:true}}`.

Fingerprint set (the "files that matter"): `StartPreset.4.start` and the file each area names in the Bindings folder (the active `.binds`, 1-4 files; `find_preset_file` for each of the 4 names, deduped), plus `BindingLoadingErrors.log` for item 8. Fingerprint = `{size, mtime_ms, sha256}`; to stay cheap, compare size+mtime first and hash only when they differ (store.rs `sha256_hex`).

State: `<data>/watch.json` = `{files:{ "<name>":{hash,size,mtime} }, planned:["sha256-hex",...]}`.

"Did Gremlin write it?" (the question in the brief). Two ways, recommended one first:
1. **The plugin records the hashes it planned** (recommended; no host change). `file_plan` already carries `newHash` and `expectHash` (`dispatch.rs:1171`). Every time `rebind_plan`, `make_active_plan` or `move_plan` builds a plan, append its `newHash` to `watch.json.planned` (last ~200 kept). On the next `files_changed`, a changed file whose new hash is in `planned` is `ours:true` (no snapshot of the new state needed: the host backup holds the before state and History records it), and so is the restoration case: Undo or History Restore writes back the old bytes, which equal a plan's `expectHash`; record `expectHash` too. A plan that was built but never applied adds a hash that never appears; harmless.
2. The host's `apply_files` tells the plugin (`note_written {files:[{path,hash}]}` method called after a successful write). More exact (only applied writes, includes Undo/Restore if the host calls it) but needs host code in `files.rs` (B1) and the plugin must be running. Use as a later refinement; (1) works without it.
Everything else is `ours:false` = changed outside Gremlin (Elite saving a change in game, an Elite update, a voice-pack tool, the user's editor). Elite itself saves `StartPreset.4.start` by emptying then rewriting it (research editing.md:69): ignore a read where StartPreset is empty (size 0) and keep the previous fingerprint until it reads non-empty (retry up to the next tick).

Snapshots (the dated store). `<data>/snapshots/<yyyy-MM-dd_HH-mm-ss>/` holds the **before** state of the changed files plus `snapshot.json` `{when, reason:"changed outside Gremlin", files:[{path, name, hash, size}]}`. Which state to keep matters: when file F changed outside Gremlin the useful copy is the **new** state too (the user may want to go back to it after a restore), and the old state is lost already (we never saw it, unless we kept it earlier). So:
- On first run and on each `files_changed`, keep a "last seen" copy of each watched file at `<data>/snapshots/_last/<name>` (the bytes of the last fingerprint). When a change is found and `ours:false`, the snapshot of that moment = the **previous** copy from `_last` (what the file was before) written to a new dated folder; then `_last` is refreshed with the new bytes. Result: every outside change leaves a dated folder holding the state before the change. (The very first sight of a file has no previous state; it only seeds `_last`.)
- Keep the newest 30 dated folders; never touch other folders (same rule as `files.rs` prune: only names matching the stamp format inside `snapshots`).
- Restore never edits `_last` inside the plugin: the restore goes out as a plan (below).

`snapshots {}` -> `{items:[{id, when, files:[{name, path, size, changedNow:bool}], note}]}` newest first. `changedNow` = the file on disk still equals the snapshotted new state? (not needed: use `sameAsCurrent` = hash of the snapshot copy equals the file's hash now, so the window can show "already the same").

`restore_plan {id, files?:[name]}` -> `{files:[file_plan(path, current_bytes, snapshot_bytes, false)], label:"Restore the Elite keybinds from 2026-12-19 18:43"}` through the host's `applyFiles` (it backs up the current files first, writes, reads back, History). Writes only files directly in the Bindings folder (same `writes` check as the host enforces); if a snapshot file is no longer in the folder the plan uses `create:true`. Because the host backup of "what is there now" precedes the write, a restore is itself undoable.

Settings: `watch` boolean (default true) in `settings.json` (`Settings` gets `watch: bool`; `settings_reply` returns it; `set_settings {watch}`). The plugin does not run a timer; the setting is read by the host (the manifest/plugin window decides to call) or by `tick` returning `{skipped:true}` when the setting is off, so the host can always call it.

Reload-on-change for the window: `files_changed` reply `changed` non-empty -> the window re-reads (`areas`, `list_commands`, `keybinds`). `tick` should also return `{reload:true}` when a watched file changed (ours or not) so the window needn't compare.

### Tests (`tests/watch.rs`, new)
- First call seeds (no snapshot, `changed:[]`); an outside edit of the active `.binds` gives a `changed` row with `ours:false` and a dated snapshot folder containing the previous bytes; a second call with no change returns nothing.
- Plan then host-style write of exactly `newHash` bytes: `ours:true`, no snapshot.
- Write of the old bytes (an Undo, `expectHash` recorded): `ours:true`.
- StartPreset empty then rewritten: no snapshot taken for the empty state; one for the final if it differs.
- 31 outside changes keep 30 folders.
- `restore_plan` rebuilds the snapshot's bytes and refuses a file outside the Bindings folder; applying it through `file_plan` shape (expectHash of the current).
- Fails on old code: none of these methods exist.

### Risks
- Which state a snapshot holds (above): only changes seen while the plugin ran are covered; a change made while Gremlin was closed shows as the first sight (no "before"). Take a snapshot of the current state on first sight too (`reason:"first seen"`) so there is always something to restore to; cap by the 30 limit.
- Hashing 4 files of ~200 KiB every few seconds is trivial; reading `StartPreset` mid-write can fail: treat a read error as "no change this tick".
- `mtime` is local file time; a copied-in older file (restored by the user with an older mtime) is still caught by hash.
- A tool that writes `.binds` many times quickly makes many snapshots: coalesce changes within 10 s into one folder (dated by the first).
- The plugin must not read files outside Bindings and the game's schemes (same `allowed()` rule in test mode).
- Cross-owner: the host needs the timer or the watcher (gripes 14/15); the notice "Elite's keybinds changed" is a host feature that reads `files_changed`'s reply, so this study asks the host for nothing new beyond "call `tick` every few seconds while the plugin is enabled and `watch` is on, and call `files_changed` when a manifest-listed folder changes".

## Item 10: conflict list

### `conflicts {keybinds?, devices?}`

```json
reply: {"groups":[{"control":{"sign","device","control","text"},
                   "commands":[{"command","name","area","slot"}], "areas":["ship","general"],
                   "expected":false, "why":""}],
        "count":N, "expectedCount":M}
```
Build on `in_use.rs`:
1. Over `all_commands(set)` (all areas): for each command and each bound slot, `sign_of_slot(slot, name, order, mappings)` (`in_use.rs:108`; make it `pub(crate)`). Group by sign into `HashMap<String, Vec<(command, info, slot)>>`; keep groups of 2+ distinct commands. (Same command twice, e.g. same control in Primary and Secondary, is not a conflict; skip.)
2. Overlap filter: "can be active together". Reuse the existing rule (`in_use.rs:162`): same area, or either side is General. Put it in a small `fn overlap(a_area, b_area) -> bool` used by both `in_use` and `conflicts`, so the two stay in step. Pair-wise within a group: a group of {Ship A, SRV B} with no General does not conflict; {Ship A, SRV B, General C} gives pairs (A,C), (B,C) and the group row lists commands that conflict (A, B, C with A-B still shown but as "not at once"? simpler: split a group into connected conflict clusters; the common case is General vs one area). Report clusters.
3. Signs: `sign_of_slot` returns None for a stick with a modifier (`:120`) and for modifier combos of vJoy through `plan_slot` (`plan_vjoy` supports vJoy button modifiers: sign is `vjoy:..+vjoy:..`, a combination compared as a whole, which is right: a combination conflicts only with the identical combination). Keyboard with modifier likewise. Also, **a combination `Ctrl+L` vs plain `L`**: not equal signs, so no conflict reported; in Elite, a plain key alongside a modifier combo can interfere only in some cases; leave unreported. Note it.
4. Mouse: `sign_of_slot` has no sign for a Mouse control (`plan_slot` refuses it; `kind_of("Mouse")` is not Stick) so mouse conflicts are not found today. Add: Mouse `mouse:<key>` sign (cheap, exact). Axis bindings: `Joy_XAxis` on two axis commands is a conflict; a **whole axis and its half** (`Joy_RXAxis` vs `Pos_Joy_RXAxis`) share the physical axis: add a second sign `axis:<dev>:<n>` for halves and whole, and report whole-vs-half as a conflict. Optional, mark in the reply `why:"half and whole of the same axis"`.
5. Hat directions: four directions are different signs (fine). A `Joy_POV1Up` and a button are different.

### "Expected" list (commands Elite lets share)
There is no sourced table in the repo; the research notes only say interface controls are shared across ship/SRV/on-foot (features-players.md:25-28: "Interface (menu) controls shared across ship, SRV and on foot"). So:
- **Verified from the code and notes:** General overlaps every area by design (existing rule); the same command listed twice in its own slots is not a conflict.
- **Reasonable, UNVERIFIED in the game (mark each `expected:true, why:"..."`, `unverified:true`):**
  1. Both commands in the **UI Controls** family (General group "Interface"/`UI_*` ids: `UI_Up`, `UI_Down`, `UI_Left`, `UI_Right`, `UI_Select`, `UI_Back`, `UI_Toggle`, tab left/right and the like): they are the menu controls and Elite itself defaults several of them to the same key in different panels. `guess_area` already treats `UI_`, `GalaxyMap`, `Holo`, `Interface` as General (`commands.rs:100-110`).
  2. The pair is **the same function in different areas** with a shared name suffix: `Humanoid<X>` vs `<X>` or `Buggy<X>` vs `<X>`. e.g. the same key for "Ship Cargo Scoop" and an SRV command is not simultaneous. Already excluded by the area rule unless General is involved.
  3. A command and its own **opposite or modifier-gated twin on a combination** (not conflicts by sign).
  4. Mode-switch pairs documented as shared in Elite's own defaults. Derive the list from the game's own default presets instead of guessing: the plugin already reads the game's `ControlSchemes` folder (`area_file` falls back to `Products\*\ControlSchemes`), and the shipped default presets (e.g. `Keyboard Mouse`, `Logitech ...`) are Frontier's statement of what may share a key. Build the expected list at runtime: a (command A, command B) pair is `expected` when **some shipped default preset binds both to the same control** (cheap: sign every slot of each default preset file in the schemes folders, group the same way; pairs that collide in Frontier's own presets are expected). This is evidence-based (shipped presets, not folklore). Marked "found in Elite's own default presets"; falls back to rules 1-2 if the game folder is not found. Cost: reading ~10 preset files once, cache per call; needs the game folder (item "game not found" gives the empty set).
- The window shows unexpected conflicts first and "Elite lets these share" collapsed, as the user's own answer for item 10 suggests ("two commands that can be active together").

### Tests (`tests/conflicts.rs`, new)
- Two Ship commands on the same vJoy button: one group, both listed. Fails on old code: no method.
- Ship vs SRV on the same button: none. Ship vs General: one. SRV vs SRV: one.
- Same command in Primary and Secondary on one control: none.
- A combination vs its plain button: none; two identical combinations: one.
- Mouse_1 on two ship commands: one (new sign).
- Whole axis vs its half: one with `why`.
- Expected: two commands that share a control in a test default-preset file under a fake `ControlSchemes` -> `expected:true`; the same pair in the user's file but not in any default preset -> `expected:false`.
- `in_use` still gives the same answers after `overlap` is shared (existing tests).

### Risks
- The default-preset method is the only evidence-based way found; whether Frontier's presets include shared pairs beyond the interface family is unverified (not read in this study: the game folder is not readable from here). If the presets are all conflict-free, `expected` would be empty and everything is a conflict; check one preset first.
- Stick controls with modifiers have no sign (`in_use.rs:120`): conflicts on those are missed; say so ("not checked") or add a sign for stick combinations (VID+PID+key joined with `+`; cheap, same as the vJoy path).
- Twin sticks: signs use VID+PID so two of one model collide; add `DeviceIndex` to the stick sign (`stick:<vidpid>:<index>:...`); `in_use` already ignores it (same collision there: an existing small gap).
- Performance: 422 commands x 3 slots hashed once; trivial.

## Cross-owner needs (summary)

| Needed from | What | For item |
|---|---|---|
| Host `devices()` (`app/src/plugin_host/program.rs:211`) | add `isVjoy`, `vjoyId` (the plugin already reads them) and `buttons`, `axes`, `hats` per device | 5/12 (missing buttons), 8 (vJoy plugged) |
| Host timer / folder watch (gripes 14, 15, 16) | call `tick`/`files_changed` while enabled, setting `watch` ON by default; notice from the reply | 9, 8 |
| Window | uses `keyboard`/`controller` cells, `hardware` rows with `target`/`default`/`isDefault`, `move_plan.check.text`, `device_check`, `snapshots`, `restore_plan`, `conflicts` | all |

New plugin methods (all in `dispatch.rs` method table, `:141-174`): `device_check`, `move_plan`, `files_changed`, `tick`, `snapshots`, `restore_plan`, `conflicts`; changed: `list_commands` rows, `hardware` (own keybinds, new fields), `areas` (optional `unbound`), `settings`/`set_settings` (`watch`). Likely new modules: `moves.rs`, `device_check.rs` (log reader included), `watch.rs`, `conflicts.rs`; changed: `binds.rs` (shape, `has_index`), `offer.rs` (`slot_parts`), `import.rs` (`devices_of_commands`), `hardware.rs` (target/default), `in_use.rs` (pub sign, mouse/stick signs, shared overlap), `patch.rs` (`verify_many`), `store.rs` (`file_time`).

## What I could not verify
- Elite's text for GamePad as a `Device=` name and whether an unplugged vJoy shows in the log as "Missing devices: vJoy".
- Other `BindingLoadingErrors.log` wordings (only the 4 real lines were seen).
- Which axis commands carry a `<Binding>` element when unbound (item 1's `shape`).
- Which command pairs Elite lets share (item 10): proposal above derives it from the shipped default presets; not read.
- Whether the commands table (`plugins/elite-dangerous/data/commands.json`) has an axis flag.
