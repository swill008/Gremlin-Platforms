# Where do the stores record the Elite Dangerous install? (R-STORES, 2026-12-19, read-only)

## Summary

| Source | Present on this PC | Gives the install path? |
|---|---|---|
| Steam registry (HKCU SteamPath, HKLM InstallPath) | Yes | Only the Steam folder (C:\Program Files (x86)\Steam), not the game |
| Steam libraryfolders.vdf | Yes, app 359320 listed under library "1" | Yes, library root D:\SteamLibrary (game = that + steamapps\common\ + installdir) |
| Steam appmanifest_359320.acf | Yes, in D:\SteamLibrary\steamapps | Yes, "installdir" = "Elite Dangerous" (relative) |
| HKCU\Software\Valve\Steam\Apps\359320 | Yes (Installed=1, Name) | No path |
| Windows Uninstall key "Steam App 359320" | No (HKLM, WOW6432Node, HKCU all missing) | No |
| Frontier / Elite uninstall or vendor keys | No (only HKCU\Software\Frontier Developments\Cryptography = MachineGuid) | No |
| Frontier standalone launcher folders | No (C:\Program Files (x86)\Frontier missing) | No (not installed here) |
| Epic manifests (C:\ProgramData\Epic\...\Manifests) | No (Epic Games Launcher not installed; only "Epic Online Services" uninstall entry, no location) | No |
| Inside install: Products\*\ControlSchemes | Yes | Confirms layout (see below) |

## Details

Steam registry:
- HKCU\Software\Valve\Steam: SteamPath = `c:/program files (x86)/steam` (forward slashes, lower case), SteamExe = `c:/program files (x86)/steam/steam.exe`.
- HKLM\SOFTWARE\WOW6432Node\Valve\Steam: InstallPath = `C:\Program Files (x86)\Steam`. HKLM\SOFTWARE\Valve\Steam also present with the same InstallPath (registry redirection).
- HKCU\Software\Valve\Steam\Apps\359320: Installed=1, Updating=0, Running=0, Name="Elite Dangerous". No path.

libraryfolders.vdf (`C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf`), new nested form, keys 0-based:
```
"libraryfolders"
{
	"0" { "path" "C:\\Program Files (x86)\\Steam"  "label" ""  "contentid" ... "apps" { ... } }
	"1" { "path" "D:\\SteamLibrary"  "label" ""  ...  "apps" { ... "359320"  "59669752149" ... } }
}
```
- Paths use doubled backslashes (VDF escaping). The "apps" list maps appid to size in bytes. 359320 is under "1" (D:\SteamLibrary) only.

appmanifest (`D:\SteamLibrary\steamapps\appmanifest_359320.acf`) lines: appid 359320, name "Elite Dangerous", StateFlags 4 (fully installed), installdir "Elite Dangerous", buildid 27470789.
=> game folder = D:\SteamLibrary\steamapps\common\Elite Dangerous (matches the known location).

Inside the install (`...\Elite Dangerous\Products`): `elite-dangerous-64`, `elite-dangerous-odyssey-64`, `FORC-FDEV-DO-38-IN-40`, `VirtualCache.xml`.
- ControlSchemes exists in `Products\elite-dangerous-odyssey-64\ControlSchemes` and `Products\FORC-FDEV-DO-38-IN-40\ControlSchemes` (identical file lists). `elite-dangerous-64` (the legacy Horizons build) has no ControlSchemes here (it holds Logs, GpuWorkTable.xml, InstallerInfo.txt, watchdog log).
- KeyboardMouseOnly.binds IS there (also KeyboardMouseOnlyYaw.binds, ClassicKeyboardOnly.binds, Empty.binds, GenericJoystick.binds, many device .binds such as SaitekX52/X55/X56, T16000MHOTAS, ThrustMasterHOTASWarthog, TFlightHotasOne, DualShock4Controller, ConsoleX360, ...), plus DeviceMappings.xml, Help.txt, miiddtcca.dat and a DeviceButtonMaps subfolder (odyssey-64 only).
- Note the Products folder names differ by edition; a detector should look for `Products\*\ControlSchemes\KeyboardMouseOnly.binds` rather than one hard-coded name.

Frontier standalone launcher (not present here; from public knowledge, unverified on this PC): installs to `C:\Program Files (x86)\Frontier\EDLaunch` (or the folder the user chose), `Products\` sits beside the launcher. Registry: not verified.

Web check (libraryfolders.vdf stability), only community/third-party sources, no Valve doc found: the old form was `"1" "C:\\path"` (number key to a plain string); since about 2021 each key holds a nested block with path, label, contentid, apps etc. A robust reader handles both. Source: https://deepwiki.com/akorb/SteamShutdown/2.2.2-library-path-detection and Steam forum threads. That page says library indexing is 1-based; on this PC it is 0-based (0 = the Steam folder), so do not rely on key numbers. Forum posts also say Steam rewrites the file at startup (also a copy under Steam\config is mentioned).

## Not found / not verified
- Frontier launcher keys and Epic manifest contents: not on this PC, so only public knowledge, not verified here.
- Whether the old-form libraryfolders.vdf still occurs on current Steam: not verified (no Valve source found).
- Steam installs without a libraryfolders entry (e.g. Steam path other than registry, portable) not tested.
- Command logging: the first PowerShell read calls were not piped through agent_log.py (only the last was).
