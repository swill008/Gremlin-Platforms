# Study S-DETECT: finding the game folder (gripe 3), read-only, 2026-12-19

Crate: `native/crates/plugin_elite` (lib name `elite_dangerous`). Sources read: gripes README (3, 4, 5, 6), research README, stores.md, bindtools.md, launchers.md, every file under src/, tests/common, tests/plugin_methods.rs, `plugins/elite-dangerous/ui/Main.qml` (grep), CONTRACT.md line 118.

## 1. Where presets and ControlSchemes are looked for today

| What | Function | File:line |
|---|---|---|
| Bindings folder in use | `Plugin::elite_folder()`: stored `eliteFolder` if `allowed()`, else (outside test mode) `settings::standard_folder()`; in test mode with nothing stored: `None` | dispatch.rs:153-160 |
| Standard Bindings folder | `settings::standard_folder()` = `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings` | settings.rs:23-32 |
| Game's own presets (ControlSchemes) | `Plugin::schemes_folders()`: stored `schemesFolder` if allowed (a single folder), a stored one not allowed -> empty, none stored in test mode -> empty, else `settings::usual_schemes_folders()` | dispatch.rs:163-174 |
| The three fixed places | `settings::usual_schemes_folders()`: `C:\Program Files (x86)\Steam\steamapps\common\Elite Dangerous`, `C:\Program Files (x86)\Frontier\EDLaunch`, `C:\Program Files\Epic Games\EliteDangerous`, each + `Products\elite-dangerous-odyssey-64\ControlSchemes`. Only the Odyssey product folder; no registry; hard-coded C: | settings.rs:35-47 |
| Preset lookup order | `Plugin::area_file()`: Bindings folder first, then `schemes_folders()`; per folder `binds::find_preset_file` (highest `<name>.<major>.<minor>.binds`, or `<name>.binds`, case-insensitive) | dispatch.rs:246-265, binds.rs:196-210 |
| StartPreset | `Plugin::preset_names()` reads `<Bindings>\StartPreset.4.start` via `binds::read_start_preset` | dispatch.rs:229-244 |

How test mode stops real-path lookups:
- `start` sets `test_mode` from args and `test_dir` from env `GREMLIN_TEST_PLUGINS_DIR` (only in test mode) (dispatch.rs:128-138).
- `allowed()` -> `settings::folder_allowed(path, test_mode, test_dir)`: in test mode only a folder under the test dir (canonicalized, so `..` and links fail) and never the real standard folder (settings.rs:90-102). `set_settings` refuses outside folders with code `refused` (dispatch.rs:210-215).
- With nothing stored, test mode gives `elite_folder() == None` and `schemes_folders() == []`, so the three fixed C: places and the standard folder are never touched (dispatch.rs:157, 171). `usual_schemes_folders()` is called only on the non-test path.
- Caveat: a stored `schemesFolder` set in test mode is the only way the tests exercise ControlSchemes today; no existing test sets it (grep of tests for "schemes": no hits).

## 2. Where new detection code should live

New module `src/game_folder.rs` (add `pub mod game_folder;` to lib.rs). It replaces `settings::usual_schemes_folders()` (delete that function and its doc: "code made unused is deleted in that change").

Design: pure functions over a small "environment" trait so the tests inject fake roots and the real OS is read only by the production impl. No registry or disk touched by the pure parts.

```rust
/// What the detector reads from the machine. The real one reads the registry and environment;
/// the tests give a fixed one over a folder inside the test folder.
pub trait Machine {
    /// A registry string value (hive, key path, value name); None when absent.
    fn registry_string(&self, hive: Hive, key: &str, value: &str) -> Option<String>;
    /// An environment variable: "ProgramData", "LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)".
    fn env(&self, name: &str) -> Option<PathBuf>;
    /// Fixed drive roots (C:\, D:\ ...), for the "Frontier" folders on each drive if wanted.
    fn fixed_drives(&self) -> Vec<PathBuf>;
}
pub enum Hive { CurrentUser, LocalMachine }

pub struct GameInstall {
    pub root: PathBuf,           // the install folder (holds Products)
    pub schemes: Vec<PathBuf>,   // every Products\*\ControlSchemes found under it
    pub source: &'static str,    // "Steam" | "Epic" | "Frontier launcher" | "Game folder setting"
}

pub fn find_installs(m: &dyn Machine) -> Vec<GameInstall>;          // all candidates, de-duplicated by canonical path
pub fn steam_libraries(m: &dyn Machine) -> Vec<PathBuf>;            // steam root + every library path
pub fn parse_libraryfolders(text: &str) -> Vec<PathBuf>;            // both forms
pub fn epic_install_locations(manifests_dir: &Path) -> Vec<PathBuf>;// *.item InstallLocation
pub fn schemes_under(root: &Path) -> Vec<PathBuf>;                  // root accepted as install, Products or product folder
pub fn from_game_folder_setting(folder: &Path) -> Option<GameInstall>;
pub struct RealMachine;  // impl Machine; the only place with the registry code
```

Candidate rules (from the approved gripe 3 and research):
- Steam: Steam folder from HKCU `Software\Valve\Steam` `SteamPath` (forward slashes; normalize), else HKLM `SOFTWARE\WOW6432Node\Valve\Steam` `InstallPath`; libraries = Steam folder itself + each `path` in `<steam>\steamapps\libraryfolders.vdf` (also try `<steam>\config\libraryfolders.vdf`, as EliteIntel does; cheap); candidate = `<library>\steamapps\common\Elite Dangerous`. Optional refinement from SUL (not required): read `appmanifest_359320.acf` `installdir` instead of the fixed folder name; I recommend keeping the fixed name plus the acf `installdir` when the acf exists in that library (one more tiny parser, "installdir" "..." line), because it is the only Steam record of the actual folder. Say in the plan if the user wants it skipped.
- Epic: every `*.item` in `<ProgramData>\Epic\EpicGamesLauncher\Data\Manifests`, JSON key `InstallLocation`. Do not filter by name (the soundtrack has a similar name but no ControlSchemes; the ControlSchemes test filters it). Skip the `installations.jsonl` new launcher form (gripe 3 does not list it; mention as optional).
- Frontier launcher: HKLM (WOW6432Node view) Uninstall `{696F8871-C91D-4CB1-825D-36BE18065575}_is1` `InstallLocation`; `%ProgramFiles(x86)%\Frontier` (and `\EDLaunch`), `%ProgramFiles%\Frontier`, `%LOCALAPPDATA%\Frontier_Developments` (its `Products` is the Odyssey store data, per EDCD README). Verification note: the Frontier/Epic records are not verified on this PC (neither installed); tests cover them with fakes only.
- A folder counts only if some `Products\*\ControlSchemes` directory exists (`schemes_under`). Every product folder is searched (read_dir of `Products`, not a hard-coded name). `schemes_under(root)` should accept the folder given as the install, as `Products`, or as one product folder (VoidCompass does this; useful for the Game folder setting): try `root\Products\*\ControlSchemes`, `root\*\ControlSchemes`, `root\ControlSchemes`.
- De-duplicate by canonical path; order: Steam, Frontier, Epic (order only affects which same-named preset wins, and preset files are identical across products, stores.md).

Registry dependency: the crate has none now (deps: `serde_json`, `roxmltree`). No `winreg` anywhere. The workspace already has `windows = "0.62.2"` with `Win32_System_Registry` enabled (native/Cargo.toml:64-69; used by `drivers` under `[target.'cfg(windows)'.dependencies] windows.workspace = true`, registry calls in `crates/drivers/src/hidhide.rs` ~1044-1530: `RegOpenKeyExW`, `RegQueryValueExW`, `RegCloseKey`, with a `Key(HKEY)` drop guard). So no new dependency in Cargo.lock: add to plugin_elite/Cargo.toml `[target.'cfg(windows)'.dependencies] windows.workspace = true`. Catches: the workspace sets `unsafe_code = "deny"`, so the registry module needs `#![allow(unsafe_code)]` on that module only (ffi.rs does the same at file level, ffi.rs:5), with SAFETY comments like hidhide.rs; keep it in a small `src/registry.rs` (or a `mod real` inside game_folder.rs) so the pure code stays unsafe-free. Open with `KEY_READ | KEY_WOW64_64KEY` for HKLM `SOFTWARE\Valve\Steam`-style values, `KEY_WOW64_32KEY` where WOW6432Node is read directly (or pass the WOW6432Node path with 64KEY like hidhide does). The cdylib must still build with the program's lints; confirm `windows` features needed (`Win32_Foundation` for `ERROR_SUCCESS`, `Win32_System_Registry`) are already in the workspace list (they are: Foundation line 65, Registry line 69). Registry strings are REG_SZ UTF-16; copy hidhide's `wide()` helper idea (not shared; it is private there), do not depend on `drivers`.
Non-Windows build: put `RealMachine` behind `#[cfg(windows)]`, with a stub returning None elsewhere (the plugin DLL is Windows only but tests may compile on any host; CI is Windows).

Parsing libraryfolders.vdf without a dependency: do what ed-unofficial-patch does, "deliberately not a VDF parser". Scan lines; split on `"`; when the first token (key) equals `path` (case-insensitive) take the second quoted value; unescape `\\` -> `\` (and `\"`). This handles both forms:
- new nested: `"0" { "path" "D:\\SteamLibrary" ... }` -> line `"path"		"D:\\SteamLibrary"`.
- old: `"1" "D:\\SteamLibrary"` (digits-only key to a string): take a line whose key is all digits and whose value is a non-empty path-like string (contains `:\` or starts with `\\` or `/`); do not take `"contentid"`, `"apps"` rows (digit keys inside `apps` have numeric values, so require the value to contain a path separator). Test both forms plus the escaped backslashes and a trailing-slash path. Limit file size via `read_text_limited` (e.g. 1 MiB).
Include the Steam folder itself (the `0` entry usually repeats it, de-duplicate).

.item JSON: `serde_json` is already a dependency: `serde_json::from_str::<Value>`, `v["InstallLocation"].as_str()`. Use `read_text_limited(…, 256 KiB)`, cap the number of `.item` files (say 500). Path hygiene: it is a path to read, never executed; only `is_dir()` checks and `read_dir` on `Products`.

Injection for tests: tests build a fake machine over a folder inside the test folder (`common::test_root()`): `FakeMachine { registry: HashMap<(Hive,String,String),String>, env: HashMap<String,PathBuf> }` with a fake Steam folder holding `steamapps\libraryfolders.vdf` and libraries, fake `ProgramData\Epic\...\Manifests\x.item`, etc. Unit tests live in `game_folder.rs` (`#[cfg(test)]`) or a new `tests/game_folder.rs` (the module is `pub`, so integration tests can use the trait). The `Plugin` gets the machine through a field `machine: Box<dyn Machine>`, default `RealMachine`, replaced in test mode: in test mode the production plugin must use an empty/no-op machine unless the test sets `GREMLIN_TEST_PLUGINS_DIR`-rooted fakes. Concretely: `start` in test mode builds `Box::new(TestMachine::new(test_dir))` which reads fake roots from a folder `<test_dir>\fake-machine\` only (registry values from a `registry.json` there, env roots as subfolders), so even the end-to-end window test (GREMLIN_TEST_PLUGINS=1, a DLL loaded by the program) never reads the real registry or disk. If the user prefers fewer moving parts: in test mode `detect` simply returns nothing (as today) and only the unit tests of `game_folder` use fakes; the dispatcher then needs the explicit `gameFolder` setting (under the test folder, `allowed()`) to find presets, which is already enough for method tests. Recommended: the simple form (test mode detects nothing; `Plugin` stays as is), plus an optional `Plugin::with_machine(Box<dyn Machine>)` constructor used only by the Rust tests to cover the dispatch messages for the detected-but-preset-missing cases. `Plugin` derives `Debug, Default`: the field needs `Debug` on the trait or a manual impl.

## 3. The settings: `gameFolder`

- `Settings` (settings.rs:11-17): add `pub game_folder: Option<PathBuf>`; `load` reads `"gameFolder"` via the same `path_of`; `save` writes it (pretty JSON, atomic). Key `gameFolder` in `settings.json`.
- `schemesFolder` exists today (an explicit ControlSchemes folder, but no UI: Main.qml has no reference to it). Decision needed from the user: replace it by `gameFolder` (the approved gripe says "a separate Game folder setting"; unreleased program, no legacy: delete `schemesFolder` and `schemes_folder` in the same change, and the stale key in an old settings.json is just ignored). `Game folder` accepted forms: install folder, `Products`, or a product folder (via `schemes_under`), as VoidCompass does. Recommended: delete `schemesFolder`.
- Detection order in `schemes_folders()`: Bindings folder first (existing), then the `gameFolder` setting if set and valid, then auto-detected installs. Gripe says "a separate Game folder setting as fallback" and the tools put the user's folder first or last. Fallback = detection first, setting last; but a user-set folder that is valid should surely win, otherwise a stale detected install of another edition could shadow it. Recommend: setting first when set (mention to the user; small decision). If the setting is set but has no `Products\*\ControlSchemes`, do not silently fall through: say so (see 4).
- `set_settings` (dispatch.rs:192-225): the loop over `("eliteFolder", ...)` gets `("gameFolder", &mut stored.game_folder)` instead of `schemesFolder`. Same checks: empty text clears; must be a directory (`not_found`); `allowed()` in test mode (`refused`). Add a check: a non-empty `gameFolder` with no `Products\*\ControlSchemes` is refused with code `not_a_game_folder`, text "That folder has no Products\<product>\ControlSchemes folder inside it. Choose the folder that holds Elite's Products folder (the game's install folder)." (keeps the setting from holding a wrong folder, like EliteIntel's `confirmsAnInstall`). The Bindings setting stays as is.
- `settings` reply (dispatch.rs:176-190), additions:
  - `gameFolder`: the stored text (or "").
  - `detectedGame`: the folder found by detection, "" if none (no secret; shows "Found by Steam: D:\SteamLibrary\steamapps\common\Elite Dangerous").
  - `detectedFrom`: "Steam" | "Epic" | "Frontier launcher" | "Game folder setting" | "".
  - `gameFound`: bool = some ControlSchemes folder is known.
  - rename nothing else; keep `eliteFolder`, `standardFolder`, `found`, `schemesFolder` goes away.
  - `found` must follow the result (gripe 5): true only when the Bindings folder is a directory AND `StartPreset.4.start` is in it (today it is only `is_dir`, dispatch.rs:179, so the chip stays green after "StartPreset.4.start was not found"). Suggested: `found` = is_dir && StartPreset file exists; add `bindingsProblem` (the reason text) so the header's amber chip and the error box can show it from the `settings` call alone (gripe 5/6 want the header to follow the result; today Main.qml:511-512 reads only `found`).
- What the window needs (Main.qml, line numbers from grep): a **Game folder** field beside the folder field (the Elite folder field is around lines 997-1006, `eliteFolderField`; add `gameFolderField` the same way: placeholder = `detectedGame` or "Found automatically"; Apply sends `set_settings {gameFolder: text}`), the label rename to **Elite's Bindings folder** (gripe 4), a read-only line "Game found: <detectedGame> (Steam)" or "Game not found", and the `_settings` default object (line 56) gets `gameFolder`, `detectedGame`, `detectedFrom`, `gameFound`. Line 729 text "Check the Elite folder below." must become "Check Elite's Bindings folder and the Game folder below." The QML change is the UI agent's; the Rust owner just has to deliver these keys.

## 4. Failure replies today and proposed distinct messages

Today (all are `PluginError{code, text}` -> `{"id", "ok": false, "error": {"code", "text"}}`; the exact reply shape is in `reply_error`, further down dispatch.rs, not changed):
- `no_folder` (dispatch.rs:230-235): "Elite's Bindings folder is not set. Choose it in the plugin's settings." (test mode with nothing stored; outside test mode the standard folder always exists as a value).
- `no_start_preset` (238-241): "StartPreset.4.start was not found in <folder>." (also when the folder itself does not exist; the user's screenshot case: they set the game folder as the Bindings folder).
- `no_preset` (249-252): "StartPreset.4.start names no keybinds for <area>."
- `no_binds_file` (259-263): "The keybinds "<preset>" for <area> were not found in Elite's folders." (covers game-not-found and preset-missing alike; this is the On Foot / KeyboardMouseOnly D:\SteamLibrary case).
- `bad_file` for unreadable/invalid files.
- In `areas` (305-321) each area failure is not an error but a `problem` text per area with count 0; `list_commands`, `make_binding`, `find` (swallows area errors, 384) use `area_commands`.

Proposed codes and texts (EliteIntel's three reasons plus the folder case; the window shows `error.text`):

| Code | When | Text |
|---|---|---|
| `bindings_folder_missing` (was part of `no_start_preset`) | the Bindings folder does not exist or is not a folder | "Elite's Bindings folder was not found: <folder>. Choose the folder named Bindings inside Elite's Options folder, normally %LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings." |
| `no_start_preset` | folder exists, no `StartPreset.4.start` | "StartPreset.4.start is not in <folder>. Start Elite Dangerous once so it writes its keybinds, or choose the correct Bindings folder." (the game writes the file; this is EliteIntel's NO_PRESET_FILE: "wrong folder or the game has not run yet") |
| `no_preset` | unchanged | unchanged |
| `game_not_found` | the preset is not in the Bindings folder and no game install with ControlSchemes is known (detection empty, no valid Game folder setting) | "The keybinds "<preset>" are Elite's own and are not in your Bindings folder, and the game was not found. Gremlin looked in Steam (every library), Epic and the Frontier launcher. Set the Game folder in the plugin's settings." |
| `game_folder_invalid` | the `gameFolder` setting is set but its `Products\*\ControlSchemes` is gone (moved/uninstalled) | "The Game folder <folder> has no Products\<product>\ControlSchemes folder. Choose the folder that holds Elite's Products folder." |
| `preset_missing_in_game` | install(s) found and searched, preset in none | "The keybinds "<preset>" were not found in your Bindings folder or in the game at <install roots>. The game may need verifying (Steam: Verify integrity of game files), or the preset is a custom one that was deleted." |
| `bad_file` | unchanged | unchanged |

Implementation points: split `area_file()` (dispatch.rs:246) so it returns which failure; it needs `bindings_has_it` (find in Bindings), `game = self.game_installs()` (setting first, then detection). Emit `game_not_found` only when the preset name is not in Bindings AND the game list is empty; `preset_missing_in_game` when the list is non-empty. A preset that is the user's own (found in Bindings) never needs the game, so the common case never mentions the game. Per-area `problem` in `areas` carries the same text. A cheap way to report the failure once instead of 4 times: `settings` reply `gameFound`/`detectedGame` and the area `problem` strings.
Gripe 6 (clear the list and counts, show "Bindings Not Found") works from `areas` returning an error for `bindings_folder_missing` / `no_start_preset` (already `areas()` returns the `preset_names()` error as a reply error, so the QML must clear on error: Main.qml's `areas` handler; UI agent).

## 5. Existing tests that change

In `tests/plugin_methods.rs` (names only; nothing asserts `usual_schemes_folders` or `schemesFolder`):
- `the_elite_folder_is_limited_in_test_mode` (268-286): asserts `found == true` for a folder with STANDARD fixtures (still true: StartPreset is there). Add `gameFolder` refusal assertions here or in a new test. No change needed for existing lines unless the settings reply is compared whole (it is not).
- `test_mode_without_a_folder_reads_nothing` (290-304): `areas` error code `no_folder` stays; `found` false stays. Unchanged.
- Any test asserting error code `no_binds_file` or `no_start_preset` or the text: grep found none other than the listed names; `unknown_methods_and_bad_requests...` (409) and `a_file_over_the_size_limit...` (256) use `bad_file`/`not_found` and stay. Run the full test list after the change to confirm.
- `tests/common/mod.rs` `started()` calls `set_settings {eliteFolder}` only; add an optional helper `started_with_game(test_name, files, game_files)` that also builds a fake `<dir>\Game\Products\p\ControlSchemes\<files>` and sets `gameFolder` (a folder under the test dir passes `allowed`).

New tests (each must fail on the old code):
1. `libraryfolders` parsing: new nested form with doubled backslashes and Steam folder repeated; old `"1" "D:\\SteamLibrary"` form; garbage text -> empty. (fails on old: no such function.)
2. Steam detection over a fake machine: Steam folder from HKCU `SteamPath` (forward slashes), else HKLM `InstallPath`; game in the second library only -> found with its `Products\*\ControlSchemes` (this is the D:\SteamLibrary case; old code only looked at C:).
3. Epic `.item` InstallLocation found; an item without ControlSchemes is skipped; a damaged `.item` is skipped.
4. Frontier: uninstall-key `InstallLocation` and `%LOCALAPPDATA%\Frontier_Developments` found.
5. A folder with `Products` but no `ControlSchemes` does not count; every product folder is searched (two products, only the second has ControlSchemes).
6. `set_settings {gameFolder}`: outside test folder `refused`; missing `not_found`; no ControlSchemes inside `not_a_game_folder`; valid kept; `settings` reply shows `gameFolder`, `gameFound`.
7. Dispatch messages: On Foot with `KeyboardMouseOnly` named in StartPreset but file only in the fake game -> found through `gameFolder`; absent everywhere with a game known -> `preset_missing_in_game`; absent with no game -> `game_not_found`; Bindings folder missing -> `bindings_folder_missing`; no StartPreset -> `no_start_preset`; `found` false when StartPreset missing (gripe 5).
8. Test mode never reads real places: a test that sets no setting, calls `areas` and `settings` in test mode and asserts `detectedGame == ""` even if the real machine has the game (guards the real-path leak).

Docs to update with the code (change control): CONTRACT.md line 118 (the `settings`/`set_settings` shapes: add `gameFolder`, `detectedGame`, `detectedFrom`, `gameFound`, `bindingsProblem`, drop `schemesFolder`), the spec page for program plugins and the program map (new file `game_folder.rs` and `registry` code on the map; the guard test `test_program_map_covers_files.py` covers program files; plugin crates are under `native/` so check whether it counts them), the UI texts in the glossary (Game folder, Elite's Bindings folder), plus a `Spec:` line in the commit.

## Open decisions to raise with the user (small)
1. Replace `schemesFolder` by `gameFolder` (recommended: yes, no legacy) or keep both.
2. Game folder setting wins over detection when set (recommended) versus last resort.
3. Read `appmanifest_359320.acf` installdir (recommended, tiny) or only the fixed "Elite Dangerous" folder name.
4. Epic's newer `installations.jsonl` and a running-game lookup (VoidCompass): not in the approved list; skip unless asked.
5. Test-mode machine: the simple form (detect nothing in test mode) recommended; the fake-folder machine only if the end-to-end window test needs auto-detection.

Not verified: Frontier launcher and Epic records (neither installed on this PC); that `windows` registry features compile in a cdylib crate with `unsafe_code` allowed per module (same pattern as `drivers`, but not built, per the no-cargo rule); the `reply_error` shape was not re-read (dispatch.rs after line 420 not read in full).
