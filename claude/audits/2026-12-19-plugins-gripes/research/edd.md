# EDDiscovery: how it finds the Bindings folder, install folder and ControlSchemes (R-EDD, 2026-12-19)

## Summary
1. Bindings folder: fixed path, built from `Environment.SpecialFolder.LocalApplicationData` + `Frontier Developments\Elite Dangerous\Options\Bindings`. No registry, no override seen (old 2022 copy of the code; current code not reachable).
2. Game install folder: NOT verified. Current EDD code is not reachable (moved to Codeberg, 404 to the API). Only evidence: a unit test passes a full path to `EliteDangerous64.exe` into `FrontierDeviceMapping.ReadFrontierDeviceMappingFile(pname)`, so EDD has an "exe path" input for the game folder; how it is obtained is unknown.
3. ControlSchemes: NOT found in any reachable EDD source. The word "ControlSchemes" has zero hits in the GitHub EDDiscovery org.
- Process / registry / Steam libraryfolders.vdf / Frontier launcher / Epic manifests: no hit for any of these in reachable code (libraryfolders search was rate-limited, then not retried; treat as unverified). The only process-related code is a generic helper in BaseUtilities.
- User override: none seen for the Bindings folder; unknown for the game path.

## Why the evidence is thin
`EDDiscovery/EDDiscovery` on GitHub only has the solution, installer and UnitTest. `EliteDangerousCore`, `EDD`, `CAPI`, `ActionLanguage` are git submodules at `https://codeberg.org/EDDiscovery/...` (`.gitmodules`). Codeberg API/raw requests for them returned 404 (org not visible), and GitHub `EDDiscovery/EliteDangerousCore` is 404. The only readable copy of the core is an old fork, `klightspeed/EliteDangerousCore` (last push 2022-02-26), which predates `StartPreset.4.start`.

## Details
- Bindings folder, old fork: `klightspeed/EliteDangerousCore` `EliteDangerous/Bindings/BindingsFile.cs:235`
  `Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), @"Frontier Developments\Elite Dangerous\Options\Bindings")`
- Preset choice, old fork, same file lines 237-244: reads `StartPreset.start`, takes its content as prefix `sel`, enumerates `sel + "*.binds"` in the Bindings folder, newest `LastWriteTime` first, loads the first. It never looks at ControlSchemes (so a preset with no custom `.binds` file is not resolved there).
- Current API (unit tests only, bodies not reachable):
  - `EDDiscovery/UnitTest/UnitTestBindingsFile.cs:21-34` writes `StartPreset.4.Start` with 4 lines (`KeyboardMouseOnly`, `KeyboardMouseOnly`, `Custom`, `KeyboardMouseOnly`) and calls `BindingsFile.FindBindingsFile(folder, true)`, so the folder is passed in as a parameter. The 4 lines match the four device groups of the 4.x file.
  - `EDDiscovery/UnitTest/UnitTestBindingsEditor.cs:23-24` `string pname = @"C:\Games\Elite\Products\elite-dangerous-odyssey-64\EliteDangerous64.exe"; FrontierDeviceMapping.ReadFrontierDeviceMappingFile(pname);` The test hard-codes a non-default install (C:\Games\Elite), which shows the game exe path is a variable input there, not a fixed constant. `UnitTestBindingsEditor.cs:89` hard-codes the Bindings folder and passes it to `FindBindingsFile` and `bindingsEditor.Init(bindingfolder, ...)`.
- Process helper: `EDDiscovery/BaseUtilities` `BaseUtilities/Process/Processes.cs:112-119` `FindForegroundProcessModule(name)` returns `proc.MainModule` (so a path is obtainable from a running process); line 102 `GetProcessesByName(pname)`. Generic helper, not shown to be used for locating the game.
- Action files (`EDDiscoveryData`) only use the process name `elitedangerous64` for sending keys (e.g. `ActionFiles/V1/InputToKey.act`), not for finding folders.

## Not found / not verified
- Current `BindingsFile.cs`, `FrontierDeviceMapping.cs` and the caller that supplies the exe path (all on Codeberg, unreachable).
- Any ControlSchemes handling, Steam `libraryfolders.vdf`, registry, Frontier launcher or Epic manifest code.
- Any user setting for the game path.
- GitHub code search hit its rate limit; the `libraryfolders` and `Steam` searches did not complete, and nothing was retried against Codeberg's own search (throttled).
- Suggested follow-up if wanted: open https://codeberg.org/EDDiscovery in a browser (the user's), or ask the user for a clone of EliteDangerousCore; read `FrontierDeviceMapping.ReadFrontierDeviceMappingFile` and its callers in EDD.
