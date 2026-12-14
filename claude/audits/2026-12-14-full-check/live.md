# FC-LIVE: the user's real installed program (2.0.1)

Agent FC-LIVE, 12:36 to 12:40 on 2026-12-14. Setup: installed gremlin-ctl.exe, normal environment, real running program (profile `test profile Gremlin Platforms.xml`). The gremlin MCP tools failed (`cannot import name 'pipe_wire'`), so gremlin-ctl was used from the shell. Screenshots and reads: `scratchpad\fc\FC-LIVE\shots\` and `read_*.txt`.

Result: PASS 14, FAIL 2 (both minor/cosmetic or spec wording), NOT TESTABLE / skipped 10 ids (below). No ERROR lines in the system log since 12:32. No call over 5 s (slowest 2 s).

| Spec ref | What I did | Result | Evidence |
|---|---|---|---|
| Windows open/read/screenshot/close | Opened vJoy Viewer, Calibration, Input/Output Module Setup, Device Information, Device Library, Device Mapping Editor, Auto Mapping Tool, Manage Modes, Search, Health, History, Options, Live Log Reader, Help, What's New, About; read, screenshot, closed each | PASS | `windows` ends with only the main window |
| Main views | run-command view.deviceBindings, view.xboxOutput, view.palette, tools.oscMonitor, tools.logical, tools.inputTester; read main window; Esc closed palette; view.home | PASS (main window hidden, so no screenshot: "isn't shown") | read_main_*.txt |
| S151 names, Health/Search/Library/Info | No raw id and no "Unknown device" in any window text; unplugged EVO OT L and EVO R named | PASS | grep over all reads |
| S151 Device Information | vJoy rows read "vJoy Device 1..3" | PASS | read_DeviceInformation.txt |
| S151 / D-NAMES-MONITOR-RULE "vJoy Device N everywhere (no vJoy N short form)" | vJoy Viewer header shows "→ vJoy 1", "vJoy 1 X"; Health/Search action text "Map to vJoy: vJoy 1 · X Axis" | FAIL (wording, see F1) | vJoyViewer.png, read_Health.txt |
| S151 `devices` | `devices` lists the three vJoy sticks all as "vJoy Device" (no number) with the number in a second field "vJoy 1" | FAIL (see F2) | `gremlin-ctl devices` |
| Run start/stop | run start, state, run stop | PASS: 0.3 s and 0.04 s, ends stopped | state |
| state/options/log | state readable; `options` 59 lines, no ids; log readable | PASS | |
| Restore | unsaved: no, same profile, Health "This profile only" still set | PASS | state |

## Failures

F1 (cosmetic/spec wording). vJoy output targets read "vJoy 1" in the vJoy Viewer header and axis labels and in Health/Search action text ("Map to vJoy: vJoy 1 · X Axis"). D-NAMES-MONITOR-RULE says vJoy devices read "vJoy Device N" everywhere, no "vJoy N" short form. Device Information does read "vJoy Device 1". Likely owner (unverified): the action-text builder used by `search_health.rs` / vJoy Viewer labels.

F2 (cosmetic). `gremlin-ctl devices` names all three vJoy sticks "vJoy Device" with the number only on the id line; S151 step 3 says a vJoy device is named with its number. Owner unverified: control API `devices` reply.

## Observations (not counted as failures)

- state `health: 0` while the Health window says "79 problems in 1 profile" (all "Not plugged in"). Spec check needed on what the state count includes.
- Search box showed "Gladiator" when reopened, not "03357ca0" (an earlier agent typed 03357ca0 then closed Search at 12:33; the box seems to keep the last committed text). I did not change it.
- Device Library status bar clips "Library: 1.8 KB" to "Libr..." at the window width (Device Library.png).
- Xbox Output View shows "Driven by: [VKBsim Gladiator EVO OT L]" with square brackets; looks like a list printed raw.
- Device Information "Joystick ID" is -1 for all four plugged devices.
- Device Library lists no vJoy devices (7 devices); not checked against spec.
- Input Module Setup read fine (VKBSim NXT SEM THQ FSM.GA).
- System log since 12:32: 0 ERROR; WARNING lines are all the "API:" / "by API" audit lines (by design); no other warnings.
- The gremlin MCP tool server fails on import (`pipe_wire`), unrelated to the installed program.

## Skipped (not opened)

file.new, file.load, file.save, file.saveAs, file.exit (create/save/exit); file.programFolder, file.dataFolder (open Explorer); tools.hidhide, tools.drivers, tools.xboxSetup (driver/HidHide changes); tools.devicePack (export/import); tools.screenSaverMode (user's settings); debug.tracing, debug.saveWindowState, help.updates, help.diagnostics (change state / network / write files); view.layout.single/side/stacked (current layout not readable with the main window hidden, so it could not be restored exactly).
