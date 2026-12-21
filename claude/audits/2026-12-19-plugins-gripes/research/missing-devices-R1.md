# R1: how three Elite tools handle missing devices and BindingLoadingErrors.log
Read-only research, 2026-12-20, from GitHub source via gh. Clock 18:48 to 18:50.
Paths: EI = SudoKrondor/EliteIntel app/src/main/java/elite/intel/ ; EC = poveden/EliteChroma ; VC = insert3coins/VoidCompass src/voidcompass/.

## Facts table
| | EliteIntel BindForge | EliteChroma | VoidCompass (Helm) |
|---|---|---|---|
| (1) Checks current .binds devices vs plugged in now | YES, for named controllers only. Binds reference counts (BindsDeviceReferences) vs live SDL3 joystick list | NO. Reads only Device="Keyboard" bindings; ignores every other device | YES for the Helm "Devices" list: DeviceMappings.xml names vs live controllers (XInput + winmm). Not tied to a warning about the .binds file |
| Live enumeration method | SDL3 (lwjgl) polled ~60 Hz: SDL_GetJoysticks; mouse via SDL_GetGlobalMouseState | none | XInput (up to 4 pads) + winmm joyGetDevCaps for everything else |
| Keyboard / Mouse | excluded from references (never "missing") | Keyboard only is used | Keyboard/Mouse shown as fixed labels |
| GamePad | Frontier-stock name, so left out of the missing warning (by design, filter by Frontier names) | not handled (only "XB360 Pad" constant, unused for checks) | "GamePad" row is shown as connected pad (XInput); no missing-pad row |
| 8-hex VID+PID | counted separately (hardwareIdCounts); NOT in the missing warning | not handled | shown as "(N by its id)" on a connected row; hex ids matched to DeviceMappings for clash checks |
| (2) Reads BindingLoadingErrors.log | NO. Only protects the file from being moved (leftover tidy) and mentions it in docs | NO (not found anywhere in repo) | NO (not found anywhere in repo) |
| Log age vs .binds | not found | not found | not found |
| (3) Missing device presentation | Spoken line + app-log line per controller with a binding count; no move-to-other-device | none | Row "NOT CONNECTED" with ref count; EDIT button; no move-to-other-device found in the files read |

## Details with file:line

### EliteIntel
- Missing list rule: EI bindforge/devices/MissingControllers.java:24-30 (only what .binds names; the user's names only; Frontier names left out). Logic at :44-70: attached names collected :55-58; a row is missing if not attached, not a Frontier name, not shadowed by an attached row of the same name, and bindings count > 0 (:64-67).
- Counts come from BindsDeviceReferences.referenceCounts (EI bindforge/devicefiles/BindsDeviceReferences.java:67). It ignores Keyboard, Mouse, {NoDevice}, "" (NOT_AN_ENTRY, :48). A separate count by 8-hex hardware id exists (:72, :244); the warning does not use it (MissingControllerWarning.java:54, :99 call only referenceCounts).
- Warning: bindforge/devices/MissingControllerWarning.java. Once per run, first time Alias Designer is opened (:28-30); not used up until Device Service finished first enumeration (:87-94); one-time flag :95. Says nothing was changed, nothing repaired (:24-26).
- Exact wording: log line, MissingControllerWarning.java:118-119: "Controller <name> is not connected - N binding names it" / "N bindings name it". Spoken: StringUtls.localizedSpeech keys "speech.missingController" / "speech.missingControllers" (:113-116); the spoken text itself is in a bundle, not read (not verified).
- Live device source: EI devices/DeviceService.java:29 ("Polls SDL3 ... joystick/HOTAS/gamepad/pedal"); enumeration loop :179-200 (SDL_GetJoysticks diffs); `enumerated` flag :84, :123, set :200. PACKAGE.md architecture diagram says SDL_Init(JOYSTICK|GAMEPAD). Not DirectInput, not HID polling (HID is used only to describe devices, devices/hid/).
- My Devices list: bindforge/devices/MyDeviceList.java:12-19 (union of live hardware and DeviceMappings.xml entries, correlated by VID/PID); unplugged named devices stay listed (:62-69) with attached=false.
- Gamepad classification by name: bindforge/devices/GamepadSupport.java:18-28 (xbox/xinput/gamepad in name).
- Frontier name "GamePad": bindforge/devicefiles/FrontierStockDevices.java:40 (GAME_PAD = "GamePad"); line 156-157 say GamePad is bound by the game's own GamePad_ tokens. So a "GamePad" reference is never reported missing by MissingControllers (frontier names are skipped, MissingControllers.java:66). Not verified: that names() includes GamePad (inferred from :40 and :156).
- BindingLoadingErrors.log: only housekeeping. EI io/FileNames.java (staysInBindingsFolder; pattern list includes "BindingLoadingErrors\\.log"); docs/02-features/bindforge/storage.md:218 ("The game's own BindingLoadingErrors.log at each start counts too, and costs a check that says nothing"), :833, :887 (never moved, matched ignoring case). No code reads its content or timestamp (gh code search over the repo found it only in FileNames, Leftovers, tests and docs).
- Docs facts about the game's behaviour (their own test): docs/00-overview/testing-required.md:253-259 "Failed to find GUID for device: <name>" per reference, rejects the entire binds file, falls back to KEYBOARD & MOUSE, game validates every .binds in the folder; domain-knowledge/EliteDangerous-DeviceMappings-ButtonMap.md:60-61 (141 lines for 141 references), :102 (no log when it loads normally), :138 (inactive binds file still logged 6x T-Rudder). This implies the game does NOT log for a merely unplugged device whose name resolves in DeviceMappings.xml; the log is for names it cannot resolve. Not tested for "Missing devices: GamePad" in these docs (not found).

### EliteChroma
- No match for BindingLoadingErrors in the repo (gh search code returned nothing; file tree src/EliteFiles/Bindings has no such reader).
- Device names are only constants: src/EliteFiles/Bindings/Devices/Device.cs:18 (NoDevice), :24 Keyboard, :30 Mouse, :36 "XB360 Pad". DeviceKey.FromXml reads the Device attribute without validation (Bindings/DeviceKey.cs:22-27).
- Only Keyboard is acted on: src/EliteChroma.Core/LayerBase.cs:133 `if (bps.Device != Device.Keyboard || bps.Key == null) continue;` and Elite/Internal/ModifierKeysWatcher.cs (Device.Keyboard filter). No DeviceMappings.xml reader found by search ("DeviceMappings" and "XInput" searches returned nothing).
- BindingsWatcher.cs:6-45 only watches the bindings folder and raises Changed with a BindingPreset; no device check.
- So it never says anything about missing devices.

### VoidCompass
- Header: VC core/elite_binds.py:12-14 (Elite names devices by USB id like "068E00F4" or by name like "SaitekX52"/"GamePad"; DeviceMappings.xml maps names to hardware). device_mappings(): :163-179 (name -> {"VVVV:PPPP"}). PAD_DEVICES = {"gamepad","xb360 pad"} :39. _device_ids :415-420 (8 hex -> VID:PID, else DeviceMappings lookup). _pad_name :422-425, _joy_name :427-430.
- Purpose of elite_binds.py: clash checking ("what a control already does in Elite", :433-445), not validation of devices; it does not look at plugged-in hardware at all. Reads binds by mtime stamp (:382) to re-read when files change. Does not read BindingLoadingErrors.log (no match in the repo; vc_*.py grep and repo code search).
- Live device view: VC dashboard mixin (helm/ in dashboard_helm_mixin, file vc_dashboard_helm_mixin.py) `_helm_devices_view` :147-196: connected joysticks from controller hub (kind "joystick") with name resolved from DeviceMappings (:164-176), pads listed as name "GamePad" builtin (:178-186), then user-named entries from DeviceMappings not present as connected rows with "connected": False (:187-193). Each row carries "refs" = binding count by name plus "by_id" count by 8-hex id (:174, :190).
- UI wording: web/dashboard/helm.js: text "NOT CONNECTED" / "CONNECTED", subtitle "not connected", "N binding(s) (M by its id)"; empty state "No controller is connected, and none has a name of yours. Plug one in or switch it on: it shows here within a few seconds." (line numbers not captured; search hit on that file).
- Enumeration: core/controller_input.py:1-14 (XInput for Xbox-style pads, up to four, :152-155; winmm for everything else with joyConfigChanged each refresh, :219-262); a pad XInput reads is left out of the winmm list.
- Move-to-another-device / retarget: helm/devices.py defines retarget_entry (:215) and rewrite_references (:256) and count_references (:281): a feature to point a named entry at other hardware and rewrite Device= references (derived from function names only; behaviour not read, not verified).

## Not found / not verified
- None of the three reads BindingLoadingErrors.log content or its age (not found). Only EliteIntel references the file name, to leave it in the bindings folder.
- None of the three compares the log with the .binds file or any timestamp (not found).
- No tool uses DirectInput or a HID scan to check bindings against devices (EliteIntel SDL3, VoidCompass XInput+winmm).
- The exact spoken wording of EliteIntel's missing-controller line (resource bundle) not read.
- Whether FrontierStockDevices.names() includes "GamePad" (inferred, not run).
- Whether the game writes "Missing devices: GamePad" for an unplugged pad: not in any of these sources; the sources only document "Failed to find GUID for device: <name>" for unresolvable names (EI docs, tested by their author).
- VoidCompass retarget/move behaviour (devices.py:215-285) only from function names.
- Line numbers for VC web/dashboard/helm.js strings not captured.
- Inference for Gremlin-Platforms: a check can be done by logic (parse the current .binds Device= values, resolve names via DeviceMappings.xml, compare to live devices), as EliteIntel and VoidCompass do; none relies on the log. Not verified against the game for the GamePad case.
