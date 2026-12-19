# How Elite tools find the game install folder (research, read-only)

Date 2026-12-19, agent R-LAUNCH. Sources read via `gh api` (HEAD of default branch on 2026-12-19). Line numbers are from those copies and may drift.

## Summary table (tool x method)

| Tool | Steam registry | libraryfolders.vdf | appmanifest_359320.acf | Frontier launcher | Epic manifests | Process path | User setting |
|---|---|---|---|---|---|---|---|
| EDMarketConnector (EDCD/EDMarketConnector) | no | no | no | no | no | no | journal folder only (Saved Games via SHGetKnownFolderPath) |
| ED Odyssey Materials Helper (jixxed) | not verified (no match in file names) | - | - | - | - | - | journal folder only (not verified in code) |
| ed-unofficial-patch (characterecho-sean) C++ installer `src/installer/detect.cpp` | HKCU `Software\Valve\Steam` `SteamPath`, then HKLM `SOFTWARE\Valve\Steam` `InstallPath` | yes, every `"path"` key, then `steamapps\common\Elite Dangerous` | no (fixed folder name) | HKLM Uninstall (DisplayName has "elite dangerous"/"frontier", value `InstallLocation`) + `%LOCALAPPDATA%\Frontier_Developments` + fixed paths on every fixed drive | yes: `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item` `InstallLocation`, plus `installations.jsonl` under HKCU `Software\Epic Games\EpicGamesLauncher` `AppDataPath` | no | Browse button (named in its error text) |
| ed-unofficial-patch Python `tools/steam_library.py` | HKCU `Software\Valve\Steam` `SteamPath` | yes | no | - | (`tools/epic_library.py`, not read in detail) | no | - |
| EDHM_UI (BlueMystical) | no | no | no | HKLM Uninstall by DisplayName | no (guesses from path text "Epic Games") | game window title, to read the running game | yes: folder dialog, stored in app settings |
| min-ed-launcher (rfvgyhn) | no | no | no | fixed path + user config | `%ProgramData%\Epic\UnrealEngineLauncher\LauncherInstalled.dat` (`InstallationList[].InstallLocation`, by AppName) | no | yes (config "directory") |
| Soups-Unified-Launcher (SUL), Rust, generic game scanner | HKLM `SOFTWARE\Valve\Steam` `SteamPath`, `InstallPath` | yes | yes (reads `installdir`, any app id) | generic Uninstall scan | not seen | no | - |

Best model to copy: ed-unofficial-patch `detect.cpp` (covers all three stores, extra Steam libraries, and an executable check). Steam is the weak spot everywhere except the three tools that read libraryfolders.vdf.

## Details

### EDMarketConnector
- Only the journal folder is located: `config/windows.py:128` takes `FOLDERID_SavedGames` through `SHGetKnownFolderPath` (line 32). `monitor.py:204` uses `config.default_journal_dir`.
- Registry use there (`config/windows.py:38`, `Software\Marginal\EDMarketConnector`) is its own settings store, not the game.
- No Steam/Epic/Frontier strings in `monitor.py` (grep of steam, libraryfolders, manifest, EDLaunch, ControlSchemes, Products found only forum links). It never needs the install folder.

### ed-unofficial-patch (best reference), `src/installer/detect.cpp`
- Steam: `findSteam` at lines 234-270. Reads HKCU `Software\Valve\Steam` value `SteamPath` (235), falls back to HKLM `SOFTWARE\Valve\Steam` `InstallPath` (237). Opens `steamapps\libraryfolders.vdf` (245). Comment at 246: "Deliberately not a VDF parser", it scans for each `"path"` key (251), unescapes `\\` and adds the Steam root itself. For each library it probes `steamapps\common\Elite Dangerous` (268). It never reads appmanifest.
- Folder probing, `addFromRoot` lines 194-228: accepts the root if it holds the game exe; if the leaf is `Products` scans subfolders; otherwise tries `<root>\Products`, `<root>\Elite Dangerous\Products`, `<root>\EDLaunch\Products`, one level deep only (comment 192: a recursive search of a library "would take minutes").
- Which product folder counts: `isOdysseyProduct` lines 112-140: exe version info first, then `VersionInfo.txt`, then folder-name rules (contains "odyssey", or SKU prefix `forc-fdev-do-`).
- Epic: `findEpic` lines 281-296. Old format: every `*.item` JSON in `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests`, field `InstallLocation` (`findEpicInstalls`, 644-659). New format: `installations.jsonl` under `AppDataPath` from HKCU `Software\Epic Games\EpicGamesLauncher` (287), default `%LOCALAPPDATA%\com.epicgames.eglv2`. Matching is by the game exe, not the manifest name (comment 274).
- Frontier: `frontierInstallRoots` lines 301-352: HKLM Uninstall, both 64 and WOW6432Node views, entries whose DisplayName contains "elite dangerous" or "frontier", value `InstallLocation` (327); `%ProgramFiles(x86)%\Frontier`, `%ProgramFiles%\Frontier`; per fixed drive `X:\Frontier`, `Games\Frontier`, `EDLaunch`, `Games\EDLaunch`, `Program Files (x86)\Frontier` (345-349). `findFrontier` 354-358 also tries `%LOCALAPPDATA%\Frontier_Developments` (the Frontier-store game data lives there, see below).
- Overall: `findInstalls` lines 812-826 runs Steam, Epic, Frontier, dedups, ranks, drops Horizons-only installs.
- Its own doc `docs/design-launcher-2026-11-07.md` has a table: Steam `<library>\steamapps\common\Elite Dangerous`; Epic `C:\Program Files\Epic Games\EliteDangerous`; Frontier launcher `C:\Program Files (x86)\Frontier\EDLaunch` with the Odyssey Products at `%LOCALAPPDATA%\Frontier_Developments\Products\elite-dangerous-odyssey-64`.

### ed-unofficial-patch Python, `tools/steam_library.py`
- `_registry_steam_path` lines 31-38: HKCU `Software\Valve\Steam` `SteamPath`. `library_paths` lines 53-68: splits each line on quotes, takes `"path"` values. `steam_dirs` lines 84-113: library -> `steamapps/common/<ELITE_DIR>` -> products; dedup by normalised path. Also has a `WINDOWS_FALLBACK` (`C:\Steam`) and Linux roots (`.local/share/Steam`, `.steam/steam`, Flatpak).
- Easiest to port to our Python-side logic; note `SteamPath` uses forward slashes.

### EDHM_UI (BlueMystical), `source/EDHM_UI_mk2`
- `Forms/GameFolderForm.cs:173-210` `FindGameFolder`: `Util.InstalledProgram_GetPath("Elite Dangerous")` (`Clases/Util.cs:102`) walks HKLM `SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall` (Registry64 view), matches DisplayName containing the text, returns `InstallLocation`. Then tests `Products\elite-dangerous-odyssey-64` and `Products\elite-dangerous-64` under it (193-196). This finds Frontier/Epic-style installers that register an uninstall entry; a Steam game is not found this way (Steam's own uninstall key is named "Steam App 359320"). On failure it shows a message telling the user to set the paths manually.
- User setting: folder dialog at lines 641-660; the path is kept in the app's saved settings.
- Instance name is guessed from the path text (lines 231-233: contains `steamapps`, `Epic Games`, `Frontier`).
- Running game: line 322-330 reads `GameProcessID` (a window title) to find the process, for another purpose.
- Its readme shows real user folders such as `G:\SteamLibrary\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64`.

### min-ed-launcher (rfvgyhn)
- `src/MinEdLauncher/Steam.fs:7-14`: fixed `%ProgramFiles(x86)%\Steam\steamapps\common\Elite Dangerous` (Windows) and two Linux Steam roots; no vdf read, so extra libraries need a setting.
- `src/MinEdLauncher/Epic.fs:14-37`: reads `%ProgramData%\Epic\UnrealEngineLauncher\LauncherInstalled.dat`, finds `InstallationList` entry whose `AppName` equals the Epic app id, returns `InstallLocation`.
- Configured folder: README/CHANGELOG show a `"directory": "elite-dangerous-odyssey-64"` product setting.

### Soups-Unified-Launcher, `crates/sul-launcher/src/registry/`
- Generic scanner, not Elite specific. `mod.rs:9` documents "every library in libraryfolders.vdf, any drive". `steam_library.rs` lines 30-37: HKLM `SOFTWARE\Valve\Steam` values `SteamPath` and `InstallPath`; lines 72-123 parse libraryfolders.vdf; 132-157 take each `appmanifest_<id>.acf`, field `installdir`, which must be a single folder name (line 137 guards against `..`). Another file in the repo lists `apps2.join("appmanifest_359320.acf")`.
- This is the only one found that uses the appmanifest (cleanest Steam answer: library from vdf, then `steamapps\common\<installdir>` from the acf).

### Other hits (not read in depth)
- EDDiscovery `UnitTest/UnitTestBindingsEditor.cs` has a test path only.
- EDCD/EliteCustomButtonNames `ReadMe.md` tells the user the ControlSchemes folder is `%LocalAppData%\Frontier_Developments\Products\elite-dangerous-odyssey-64\ControlSchemes` by default, and for Steam `[your Steam library location]\steamapps\common\Elite Dangerous\Products\...\ControlSchemes`. Relevant for us: Frontier-launcher installs keep ControlSchemes under LocalAppData, not under the launcher folder.
- brammmers/edrefcard2 `docs/default locations.txt` lists the same `%LOCALAPPDATA%\Frontier_Developments\...` default.

## Suggested order for our plugin (from the evidence)
1. User setting (explicit folder), if set.
2. Steam: registry `SteamPath` -> `steamapps\libraryfolders.vdf` `"path"` entries -> `<lib>\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64\ControlSchemes` (optionally `appmanifest_359320.acf` `installdir` instead of the fixed folder name).
3. Frontier: `%LOCALAPPDATA%\Frontier_Developments\Products\...`, plus HKLM Uninstall `InstallLocation` and the fixed Program Files paths.
4. Epic: `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item` `InstallLocation`.
5. Probe each root one level deep only, as `detect.cpp` does.

## Not found / not verified
- EDMarketConnector and ED Odyssey Materials Helper: no install-folder detection found by file-name and keyword search; OEMH source was not read in depth (only its file list checked), so "journal only" is a likely, not proven, claim.
- No tool found that uses a running-process path (`EliteDangerous64.exe` image path) to find the install; EDHM only looks at window titles.
- No tool found that reads the Steam registry key `HKLM\...\Uninstall\Steam App 359320` or Frontier's own `EDLaunch` registry keys specifically; Frontier handling is by Uninstall DisplayName matching and fixed paths. Exact registry key names used by the Frontier installer were not verified.
- `tools/epic_library.py` in ed-unofficial-patch (1039 lines) and EDHM's `Util.cs` were only skimmed.
- GitHub code-search rate limit (10/min) was hit early, so repository coverage came from the contents/tree API and the first search results; other Elite tools may exist.
