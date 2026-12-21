# R2: how other Elite tools treat missing devices and BindingLoadingErrors.log
Read-only research, 2026-12-20/21. Sources: GitHub (gh, raw files), WebFetch, WebSearch. No repo files edited.

## Facts table
| # | Fact | Status | Source |
|---|---|---|---|
| 1 | EDRefCard does NOT read BindingLoadingErrors.log and has no "device is unplugged" check; it works only from the one uploaded .binds | sourced | raw bindings.py (richardbuckle/EDRefCard, www/scripts/bindings.py, 1259 lines): grep "BindingLoading" = no hit |
| 2 | EDRefCard flags a device in the .binds that has no template as "Unknown controller detected" (unsupported hardware, not missing hardware); ignores Mouse, ArduinoLeonardo, vJoy 0/1, 16D00AEA | sourced | bindings.py:1232-1237 |
| 3 | EDRefCard's device list = supportedDevices dict (key 'HandledDevices' = the Device= names in .binds, 'Template' = image); listed by mode listDevices | sourced | bindings.py:716-724, 748-757, 1202-1218 |
| 4 | bindED (VoiceAttack plugin, repo Guntereno/bindED) reads binds into VoiceAttack variables; only "missing binds" (keyboard keys not bound) is checked. No device check, no log read | sourced for that repo | bindED.cs:248-267; grep "BindingLoading", "missing device" no hit. alterNERDtive/bindED = 404 (see not found) |
| 5 | Veanturverse keybindings tool: no mention of BindingLoadingErrors.log; has a "Connected Devices" panel with Add and "Detect Hardware"; says "bugs or missing devices can still happen" (its own template gaps) | sourced (WebFetch summary) | https://veanturverse.com/tools/keybindings.html |
| 6 | Elite writes the log when a load has problems: lines "Failed to find GUID for device: <name>" (one per Device= reference) and, in the older format, "Missing devices: ..." | sourced | EliteIntel docs/02-features/bindforge/domain-knowledge/EliteDangerous-DeviceMappings-ButtonMap.md:60-62 ("141 across the user's two binds files"); docs/00-overview/testing-required.md:254-257 |
| 7 | An unresolved device makes the game reject the WHOLE binds file; all four sections fall back to KEYBOARD & MOUSE | sourced (author's direct test 2026-09-22) | EliteIntel testing-required.md:254-258 |
| 8 | The game validates EVERY .binds in the folder, not only the active one, so the log can name devices from an inactive file (6x "Failed to find GUID for device: T-Rudder" for the inactive file) | sourced | EliteIntel testing-required.md:258-259; ButtonMap.md:138 |
| 9 | The log is written at load (game start), "at each start" | partly sourced | EliteIntel storage.md:218 ("BindingLoadingErrors.log at each start counts too") - wording from a tool author, not Frontier |
| 10 | After a clean load the log is "absent" (JoystickProfiler2 observed: "absent = last load was clean") | sourced but ONE observation, marked [OBS] by that author; not Frontier | Holdi601/JoystickProfiler2 docs/games/elite-dangerous.md:16 |
| 11 | Whether Elite DELETES/EMPTIES/LEAVES an old log on a later clean load | NOT VERIFIED (conflict: #10 says absent after clean; a tool, JACoB, expects stale logs to exist, fact 12) | see below |
| 12 | JACoB (pseudo6626/JACoB) DOES read the log and decides itself whether it is current: log "relevant" only if (a) the preset file named in it matches the active binds name AND (b) the log's modified time is not older than the active .binds file's modified time minus 2 s. Otherwise shows warning "contains older/non-active errors ... do not block operation" | sourced | internal/bindings/bindings.go (loadLoaderDiagnostics, lines ~563-606); internal/core/server.go:2662-2663 |
| 13 | JACoB also computes the devices a .binds requires itself (parses Device= attributes: out.RequiredDevices) and parses "Missing devices:" and "preset file:" lines from the log | sourced | bindings.go ~540-585 |
| 14 | Third-party guides: one missing device (e.g. an unplugged stick) makes the load fail; the log names it | sourced (secondary) | JoystickProfiler2 elite-dangerous.md:155 ("device that is referenced but not connected makes the game ignore the whole preset"; their note "IgnoreMissingDevices exists but is undocumented"); cr0wst/game-references elite-dangerous/steam-deck/getting-started.md |
| 15 | Placeholder devices GamePad / XB360 Pad exist in binds (GenericJoystick, GamePad, XB360 Pad skipped by JoyPro import) | sourced | JoystickProfiler2 elite-dangerous.md:219 |
| 16 | Virpil devices under Proton appear as "XB360 Pad" and log says "Failed to find GUID for device" | sourced (one repo) | LunaBaloona/Virpil_devices_on_Linux elite-hotas-fix/README.md |
| 17 | Games checks nothing is written back on a failed load: .binds and StartPreset.4.start keep timestamps | sourced (author test) | EliteIntel testing-required.md:256-258 |

## Direct answer to "do other keybind tools use logic to check?"
- The four tools asked (EDRefCard, bindED, Veanturverse) do NOT: none cross-checks "devices used in the .binds" against "devices plugged in" and none reads the log (facts 1, 4, 5). EDRefCard only warns about devices it has no drawing for (fact 2).
- Tools that do use logic: JACoB (facts 12, 13) computes required devices from the .binds itself AND treats the log as stale unless its name matches the active preset and its time is not older than the .binds. EliteIntel/BindForge treats the log as noise it must not trust (storage.md:218 "costs a check that says nothing"; it moves the file to Leftover User Files, never deletes).
- Practical meaning: the log alone cannot say "current" without those two checks (name + mtime); the stale-log problem is already solved by JACoB's rule (fact 12), which is a sourced design to copy or learn from, not a Frontier guarantee.

## Details
- EDRefCard: bindings.py:1232 loops devices from the parsed binds; `device is None` means no template -> unhandledDevicesWarnings (1237). No registry/hardware probing exists (also confirmed earlier in research/bindtools.md).
- bindED: README.md "missing bindings" text at line 77 refers to unbound keys; MissingBinds() 248-267 builds a list of Elite binds with no key.
- Veanturverse "Detect Hardware" detects what the browser can see, to keep exact VID/PID IDs (WebFetch summary, not a quote).
- Elite log format sample lines (sourced to EliteIntel docs): "Failed to find GUID for device: RVWAP"; JACoB regex expects "There where errors when loading preset file: <name>", "Missing devices: <a, b>", and 'multiple entries of binding "<name>"' (bindings.go:578-580).
- JoystickProfiler2 binary observation [OBS-bin]: exe contains strings "Missing devices: " and "Failed to set controls preset." (elite-dangerous.md:155).

## Not found / not verified
- alterNERDtive/bindED: GitHub 404 (also in the earlier study). The bindED checked here is Guntereno/bindED (VoiceAttack plugin, last push 2021-05-04); same name, possibly a fork or a different project; claims apply to it only.
- Official Frontier statement on when the log is written/emptied/deleted: not found. Frontier forum pages returned HTTP 403 to WebFetch; search snippets (not opened) say only that the log names the missing device's USB id, and that one poster said the game did not create the file in their case. NOT VERIFIED.
- Whether the log is overwritten or appended on each load: not found (JACoB's mtime rule and EliteIntel's "at each start" imply it is touched at load, unverified). Needs a live test on this PC: unplug a device or edit a Device= name, start Elite, record the log's mtime and content; then fix and restart and see whether it is deleted, emptied or left.
- "GamePad" missing devices meaning: not looked up beyond fact 15/16.
- GitHub code search hit its rate limit midway; EDRefCard's check relied on downloading bindings.py and grep (not exhaustive for bindingsData.py).
- The Veanturverse answer comes from a summarising fetch, not the raw page.
