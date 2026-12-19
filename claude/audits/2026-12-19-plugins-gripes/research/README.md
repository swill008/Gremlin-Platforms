# Research: how other Elite tools find the game (gripe 3), 2026-12-19

User: "lets research how the other programs do the detection." Four read-only agents (Sonnet), 16:38-16:48.

| File | What it covers |
|---|---|
| stores.md | The stores' own records, checked on this PC (Steam registry, libraryfolders.vdf, appmanifest, uninstall keys, Frontier, Epic, the install's Products folders) |
| bindtools.md | Binding tools: EliteIntel/BindForge, EliteChroma, VoidCompass, EDRefCard (bindED not found) |
| launchers.md | Companions and launchers: EDMarketConnector, ED Odyssey Materials Helper, ed-unofficial-patch, EDHM_UI, min-ed-launcher, Soups-Unified-Launcher |
| edd.md | EDDiscovery (its detection code has moved to Codeberg and could not be read) |

## What the tools agree on
- The Bindings folder is always the fixed `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings`; some let the user choose another.
- Steam: the Steam folder from the registry (HKCU `Software\Valve\Steam` `SteamPath`, else HKLM `InstallPath`), then every `"path"` in `steamapps\libraryfolders.vdf` (extra libraries on other drives), then `<library>\steamapps\common\Elite Dangerous`. EliteIntel, EliteChroma, VoidCompass and ed-unofficial-patch all do this. Works on this PC (D:\SteamLibrary).
- Epic: `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item` (`InstallLocation`).
- Frontier launcher: no reliable record. Tools try fixed folders (`C:\Program Files (x86)\Frontier\...`, `%LOCALAPPDATA%\Frontier_Developments\Products\...`) and some its uninstall key `{696F8871-C91D-4CB1-825D-36BE18065575}_is1` `InstallLocation` (EliteChroma).
- A candidate counts only when `Products\<product>\ControlSchemes` exists (EliteIntel, EliteChroma); look in every product folder (`elite-dangerous-odyssey-64`, `elite-dangerous-64`, and others such as `FORC-FDEV-DO-38-IN-40` seen on this PC).
- A user-chosen game folder as the first or last resort (EliteIntel, VoidCompass, EDHM_UI, min-ed-launcher).
- Only VoidCompass also asks the running game (`EliteDangerous64.exe`) for its path.
- EliteIntel gives a different message for "no preset file", "no game install found" and "preset missing in the install".

## Not verified
Frontier launcher and Epic records (neither is installed here); bindED (repository not found); EDDiscovery's current code (Codeberg not readable).
