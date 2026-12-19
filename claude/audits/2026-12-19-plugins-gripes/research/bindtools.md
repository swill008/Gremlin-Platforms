# How Elite Dangerous binds tools find the Bindings folder, the install folder and ControlSchemes

Research by R-BIND, 2026-12-19, read-only via `gh api` (no clones, nothing run).
Context: Gremlin-Platforms' Elite plugin checks only three fixed C: paths for ControlSchemes and misses
a Steam library on D:.

## Summary table

| Tool | (1) Bindings folder | (2) Install folder | (3) Built-in presets (ControlSchemes) | Preset missing from Bindings |
|---|---|---|---|---|
| EliteIntel / BindForge (Java) | Fixed: user folder + `AppData\Local\Frontier Developments\Elite Dangerous\Options\Bindings`; user can point at another by hand | Steam registry (client root only) -> `libraryfolders.vdf` (both copies) for app 359320; Epic `.item` + `installations.jsonl`; fixed Frontier/Oculus defaults; manual "add by hand" with validation; folder-picker search up/down. No process lookup | `<root>\Products\elite-dangerous-odyssey-64\ControlSchemes` of every stored installation; first match by file name, case-insensitive | Searches every reachable installation's ControlSchemes; else a typed error (no installation / file missing / no StartPreset) |
| EliteChroma (C#, poveden) | `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options` + `Bindings` | Fixed default list (5 roots x 2 products) + registry Uninstall key of the Frontier launcher + Steam `libraryfolders.vdf` (path list, not app-filtered) | `<install>\ControlSchemes` | Falls back to ControlSchemes; if still missing, returns "no preset files" |
| VoidCompass (Python, insert3coins) | `%LOCALAPPDATA%\...\Bindings` | User-chosen folder, then running game process, then Steam (HKCU SteamPath + Program Files + `libraryfolders.vdf`), Epic `.item`, Program Files\Frontier | Probes `Products\<product>\ControlSchemes` under each root | Newest user file, else built-in from ControlSchemes (`resolve_preset`) |
| bindED (VoiceAttack plugin) | not verified | not verified | not verified | not verified (repo not reachable, see end) |
| EDRefCard (Python web app) | None: no detection at all | None | None | Not applicable: the user uploads one `.binds` file in a web form |
| min-ed-launcher (F#, not a binds tool; shown for install detection) | n/a | cwd, app dir, or a `gameLocation` setting (must hold `EDLaunch.exe`); Steam default path only | n/a | n/a |

Answers to the specific questions across the tools that detect:

- Steam `libraryfolders.vdf`: yes in EliteIntel, EliteChroma, VoidCompass. This is the standard answer to the D:\SteamLibrary case.
- Steam registry: all of them use it only for the Steam client folder (`InstallPath` / `SteamPath`), never for the game. EliteIntel's own docs say per-game Uninstall entries are unreliable. None queries "Steam app 359320" in the registry.
- Frontier launcher: no record exists. EliteIntel probes two fixed defaults. EliteChroma reads the launcher's Inno Setup uninstall key `{696F8871-C91D-4CB1-825D-36BE18065575}_is1`, value `InstallLocation`.
- Epic: EliteIntel reads `ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item` (`InstallLocation`) and `%LOCALAPPDATA%\com.epicgames.eglv2\installations.jsonl` (`dir`). VoidCompass reads `.item` only. EliteChroma does not read Epic manifests.
- Running game process: only VoidCompass (`EliteDangerous64.exe`, full image path, then its parent folder).
- Asks the user: EliteIntel (Add missing / folder picker with search) and VoidCompass (a "chosen" folder tried first).

## Details with file and line

### EliteIntel / BindForge (github.com/SudoKrondor/EliteIntel, `app/src/main/java/elite/intel/bindforge/`)

Bindings folder:
- `install/GameUserFolder.java:20-21` spells `AppData\Local\Frontier Developments\Elite Dangerous\Options\Bindings` under a user folder. It derives the user folder back from a bindings path (`holding`), and says a hand-chosen folder is allowed.
- `WindowsGameInstallationProvider.java` takes one shared `bindingsFolder` for all installations (constructor param, about lines 78-85); the docs say the `.binds` and `StartPreset` files are shared across storefronts.

Install folder, in `install/WindowsGameInstallationProvider.java`:
- Class doc (lines 25-40): Steam and Epic are found wherever the user put them; Frontier and Oculus record nothing, so they are found only at published defaults, otherwise by manual add.
- Steam client root from the registry (256-258): `HKLM\SOFTWARE\WOW6432Node\Valve\Steam`, `HKLM\SOFTWARE\Valve\Steam`, `HKCU\Software\Valve\Steam`, value `InstallPath`.
- Game location from `install/SteamLibraries.java`: APP_ID `359320` (line 26), reads both `config\libraryfolders.vdf` and `steamapps\libraryfolders.vdf` (51-52), regex walk attributing app ids to the preceding `"path"` (30-31, 63-77), game root = `<library>\steamapps\common\Elite Dangerous` (36-38). Tolerates the vdf not existing.
- Epic old launcher: `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests`, `*.item`, JSON key `InstallLocation` (about lines 47-49, 160-170). Epic new launcher: `%LOCALAPPDATA%\com.epicgames.eglv2\installations.jsonl` (line 50, 238-241), replayed as a log with `deleted` entries dropped (`install/EpicInstallLog.java`, class doc and `liveInstallFolders`).
- Frontier and Oculus fixed candidates (227-233): `C:\Program Files (x86)\Frontier`, `%LOCALAPPDATA%\Frontier_Developments`, `C:\Program Files\Oculus\Software\Software\frontier-developments-plc-elite-dangerous`.
- Candidates are accepted only if `ControlSchemes` exists (structure, not name): `install/GameInstallation.java:66-67` (`looksLikeAnInstall`). De-duplicated by real path (`findInstallations`, about lines 95-108).
- Manual add: `install/InstallationRegistry.java:96-107` (`addByHand`) validates with `GameInstallation.confirmsAnInstall` (ControlSchemes plus `EliteDangerous64.exe`, `GameInstallation.java:89-91`). `install/GameRootSearch.java` searches 3 levels up and 3 down from a picked folder, at most 5000 folders (lines 24-30).
- No process or journal lookup of the install. `install/PlayedInstallation.java` only chooses which stored installation's journal and bindings folders are active.

ControlSchemes (built-in presets):
- `GameInstallation.java:37,55-56`: `LIVE_PRODUCT = "elite-dangerous-odyssey-64"`, `controlSchemesUnder(root) = root\Products\elite-dangerous-odyssey-64\ControlSchemes`. Only the Odyssey product is used; Horizons' `elite-dangerous-64` has its own folder and is ignored (comment at line 34).
- `io/BindingsLoader.java:96-129` (`bindsFileToRead`): reads `StartPreset.*.start`; for each preset name looks in the Bindings folder first, then in the ControlSchemes of every reachable installation from `InstallationRegistry.reachableControlSchemes()` (lines 62-64, `InstallationRegistry.java:145-153`). `factoryBindsFileOf` (about lines 193-210) matches by file name, case-insensitive, via `Files.list`.
- Missing preset: `BindsFileNotFoundException` (`io/BindsFileNotFoundException.java`) has three reasons: `NO_PRESET_FILE` (wrong folder or the game has not run yet), `NO_INSTALLATION` (stock preset with no installation known), `PRESET_FILE_MISSING` (installations known, file gone). The tool tells the user the actual cause rather than one message (class comment, 2026-11-16 note). `preseteditor/BindsFileOrigin.java` marks factory files as read-only `FACTORY`.

Design doc (the best single source), `docs/01-host-integration/domain-knowledge/EliteDangerous-InstallPaths.md`:
- Section 1: `.binds` and `StartPreset.4.start` are one shared folder; `DeviceMappings.xml` and `.buttonMap` live per installation, per product, in ControlSchemes.
- Section 1b: five install shapes, including a real non-default `E:\SteamLibrary\steamapps\common\Elite Dangerous` found via `libraryfolders.vdf`.
- Sections 2-4: the registry only gives Steam's own folder; use `libraryfolders.vdf`; Epic manifests; no Frontier record exists.
- Linux/Proton paths (section 5) are out of scope for us.

### EliteChroma (github.com/poveden/EliteChroma, `src/EliteFiles/`)

- `GameOptionsFolder.cs:38-39`: default is `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options`; `Bindings` is a subfolder (line 17).
- `GameInstallFolder.cs:29-52`: fixed list of 5 roots (`ProgramFilesX86\Frontier`, `ProgramFiles\Epic Games\EliteDangerous`, `ProgramFilesX86\Steam\steamapps\common\Elite Dangerous`, the Oculus path, `%LOCALAPPDATA%\Frontier_Developments`) times known product folders (`elite-dangerous-64`, `elite-dangerous-odyssey-64`, lines 25-26), each `\Products\<product>`. Note it uses `Environment.GetFolderPath`, so it is not tied to C:.
- `GameInstallFolder.cs:160-183` (`GetAlternatePaths`): the Frontier launcher's registry Uninstall key `HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{696F8871-C91D-4CB1-825D-36BE18065575}_is1`, value `InstallLocation`; then every library path in Steam's `libraryfolders.vdf` (`SteamLibraryFolders.FromFile`, default `ProgramFiles\Steam\steamapps\libraryfolders.vdf` in `Internal/SteamLibraryFolders.cs:16`) plus `steamapps\common\Elite Dangerous\Products\<product>`.
- `GameInstallFolder.cs:70-77`: validity = ControlSchemes exists and holds a `*.binds` file.
- `Bindings/BindingPreset.cs:171-175`: for each StartPreset line it tries the Bindings folder, then `gameInstallFolder.ControlSchemes`; if neither has it, it returns "no preset files". Line 238: default preset file looked up in ControlSchemes.

### VoidCompass (github.com/insert3coins/VoidCompass, `src/voidcompass/core/elite_binds.py`)

- Line 117: Bindings folder = `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings`.
- Lines 121-130: reads `StartPreset.4.start` (Odyssey, four lines), falling back to `StartPreset.start` (Horizons).
- Lines 145-160 (`resolve_preset`): the user's file (newest version) first, else the built-in one in the game's ControlSchemes; returns whether it is built in.
- Lines 184-205 (`_steam_libraries`): HKCU `Software\Valve\Steam` value `SteamPath`, plus `%ProgramFiles(x86)%\Steam`; then regex `"path"` entries from `steamapps\libraryfolders.vdf`.
- Lines 206-230: Epic `*.item` manifests from `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests`.
- Process lookup, ending about line 300 (`running_game_folder`): Toolhelp snapshot for `elitedangerous64.exe`, then `QueryFullProcessImageNameW`, returning the exe's parent folder.
- Lines 312-337 (`control_scheme_folders`): candidate roots in order: chosen folder, running game, each Steam library `\steamapps\common\Elite Dangerous`, Epic installs, `ProgramFiles\Frontier`. For each root and product it tries `Products\<product>\ControlSchemes`, `<product>\ControlSchemes` and `ControlSchemes` (so a chosen folder may be the install, Products, or the product itself).

### EDRefCard (github.com/richardbuckle/EDRefCard)

- A web CGI app. `www/scripts/bindings.py:1179-1181` reads the uploaded `bindings` form value and errors with "No bindings file supplied; please go back and select your binds file" when empty. The README tells the user to upload their `.binds` file.
- No folder, registry, Steam or process detection exists anywhere (grepped `bindings.py`, `bindingsData.py` for ControlSchemes, libraryfolders, winreg, LOCALAPPDATA, Products, StartPreset: no hits). A preset not in the Bindings folder cannot arise, because the user picks the one file.

### min-ed-launcher (github.com/rfvgyhn/min-ed-launcher), install detection only

- `src/MinEdLauncher/Steam.fs:6-14`: fixed Steam path `ProgramFilesX86\Steam\steamapps\common\Elite Dangerous` (Windows) and two Linux paths. It does not parse `libraryfolders.vdf`.
- `Settings.fs:415-421`: candidate dirs are the `gameLocation` setting, the current directory and the app dir; the first containing `EDLaunch.exe` wins, else the error "Failed to find Elite Dangerous install directory". Settings.fs:203/238 define `gameLocation`.
- `Epic.fs:26` reads `InstallLocation` from Epic manifests.

### Other

- EDDiscovery (github.com/EDDiscovery/EDDiscovery): its tests show the same StartPreset format with built-in names, for example `KeyboardMouseOnly` (`UnitTest/UnitTestBindingsFile.cs:24`), and a hard-coded bindings path in a test (`UnitTest/UnitTestBindingsEditor.cs:89`) and a hard-coded game path (line 23). The detection code itself is in the EliteDangerousCore repo, which I did not read.
- EDCD/EliteCustomButtonNames README (line 29) tells users by hand to open ControlSchemes under `%LocalAppData%\Frontier_Developments\Products\elite-dangerous-odyssey-64\ControlSchemes` or `[Steam library]\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64\ControlSchemes`.

## Takeaways for Gremlin-Platforms (facts, not a spec change)

1. Three independent tools agree that the standard way past D:\SteamLibrary is: Steam client root from the registry (`HKCU\Software\Valve\Steam` `SteamPath`, or HKLM `InstallPath`), then `libraryfolders.vdf` `"path"` entries, then `<library>\steamapps\common\Elite Dangerous\Products\<product>\ControlSchemes`.
2. Reading both `config\libraryfolders.vdf` and `steamapps\libraryfolders.vdf` and filtering to app id 359320 is what EliteIntel does. VoidCompass and EliteChroma take every library path without the app filter and check the folder exists, which is simpler and about as good.
3. A candidate is judged by whether `ControlSchemes` exists, not by its name (Epic ships a soundtrack title with a similar name and no ControlSchemes).
4. Only VoidCompass finds the install from the running game; it is cheap and covers any storefront, including moved Frontier installs, which have no record.
5. Probing both product folders (`elite-dangerous-odyssey-64` and `elite-dangerous-64`) is common; EliteIntel handles Odyssey only.
6. A user-chosen folder (accepted as install, Products, or product folder) is the fallback all of them depend on for undetectable installs.
7. When a preset is in neither place, EliteIntel's three distinct reasons give the clearest user message.

## Not found / not verified

- bindED (alterNERDtive/bindED): `gh api repos/alterNERDtive/bindED` returns 404, and neither `gh repo list alterNERDtive` (12 public repos, none matching) nor `gh search repos` finds it. It may be private, renamed or hosted elsewhere. Nothing is claimed about how it detects folders.
- GitHub code search hit its rate limit once during the work; I did not find a Frontier-launcher or Epic manifest reader outside the tools above. Search coverage is therefore "quick", not exhaustive.
- The EDDiscovery detection code, and EDMarketConnector (Python, which uses journal and Wine paths) were not read.
- Line numbers: files I saved and numbered are exact (EliteIntel `SteamLibraries`, `GameInstallation`, `GameUserFolder`, `WindowsGameInstallationProvider` key lines, EliteChroma, VoidCompass key lines). A few lines marked "about" are approximate from partial excerpts. VoidCompass's `running_game_folder` name and end line (about 300) were inferred from the `game_folder=running_game_folder` default argument.
- The claim that Steam keeps no reliable per-game registry entry comes from EliteIntel's own doc (section 2 and 4 of `EliteDangerous-InstallPaths.md`); I did not test it on a machine.
- EliteIntel/BindForge fetches were from the repo's HEAD on 2026-12-19; later commits may differ.
