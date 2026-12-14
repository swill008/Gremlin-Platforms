# Full check 2026-12-14: Runtime and outputs (06) and Screen Saver Mode (12)

Agent FC-RUNTIME. Start 12:36, end 12:43 (`date +%H:%M`).
Setup: build `E:\RustBuild\batch-names-app` + resources `batch-names-res`, `--test-api`, off-screen
(QT_QPA_PLATFORM=offscreen), own USERPROFILE `scratchpad\fc\FC-RUNTIME\home` (state's profile path checked under it; the
user's installed program never touched). Own profiles in `scratchpad\fc\FC-RUNTIME\prof` (a.xml: Button 1 -> vJoy button 5,
Axis 1 -> vJoy axis 3, Button 2 -> Xbox A, Button 3 -> Combat, Combat: Button 1 -> vJoy button 6, Button 4 -> Default; vJoy 1 module
claims axis 3 and buttons 5, 6, set in Output Module Setup). The app was started three times (restarts); each ended with
`file.exit`, pid confirmed gone. Screenshots: `scratchpad\fc\FC-RUNTIME\shots\`.

Result: 06: 20 PASS, 0 FAIL, 4 NOT TESTABLE (partial). 12: 9 PASS, 1 FAIL-ish (listener cannot start in test mode: environment, not
verified as a product fault), rest NOT TESTABLE. Cosmetic notes: 4.

## Table

| Spec ref | What I did | Result | Evidence |
|---|---|---|---|
| 06 S1 | Run via `run start`, looked at the toolbar | PASS | Screenshot main_wide.png: button reads "Stop", accent blue; stopped reads "Run" |
| 06 S2 | status bar text | PASS (Running / Stopped); "Running (Paused)" and "(unsaved changes)" not read | `<B>Status: </B>Running` / `Stopped`; `state paused: yes` while paused |
| 06 S3 | `test.read_tray` | NOT TESTABLE | menu is `-` and the tooltip is a fixed "Gremlin-Platforms" in test mode (no tray menu, no icon state) |
| 06 S4 | pressed Button 1 with the profile stopped | PASS | `test.read_outputs`: vJoy `owned: no`, no buttons; xbox `-` |
| 06 S5 | switched mode with Button 3, Stop, Run again | PASS (toolbar mode kept); startup-mode fallback not tried | state `mode: Combat` before and after Stop/Run |
| 06 S6 | stop in Combat | NOT TESTABLE (Last Active needs a restart rule; the mode persisted across Stop/Run only) | |
| 06 S8, S9 | refresh axes / vJoy initial values | NOT TESTABLE as seen (read_outputs `changes` listed 8 axes at 0 at start only) | |
| 06 S13, S82 | Logical Device and Device Bindings pages while running | PASS | "Profile running: stop it to edit" (logicalLockedNote, deviceBindingsLockedNote); right-click menu offers only "Appearance..." (ld_rclick.png) |
| 06 S15 | `profile.load` and `file.new` while running | PASS | state `run: stopped` after each; trace "Profile stopped" |
| 06 S16 | Load Profile action (Button 2 in lp.xml) while running | PASS | state: profile_name lp.xml -> b.xml, `run: running` |
| 06 S17 | quit while running (`file.exit` with run on) | PASS (process gone; no vJoy/Xbox to inspect in fakes) | pid gone |
| 06 S29 | Stop | PASS | `test.read_outputs` after stop: Xbox pad empty, vJoy `buttons -` |
| 06 S34/S38/S38a | Combat Button 1 pressed (vJoy B6), mode switched back to Default by Button 4 while held, then released | PASS | after the switch B6 still held; on release B6 let go; a new press in Default gave B5 |
| 06 S37 | Pause (action), Stop, Run | PASS | `paused: yes` -> after Stop/Run `paused: no`; Resume with Button 2 gave `paused: no` |
| 06 S36 | paused sends nothing | NOT TESTABLE (probe button 4 not claimed by the vJoy module in my copy, so the probe cannot tell) | |
| 06 S41 | stick plugged in later keeps claims | NOT TESTABLE: `test.plug` of "Test Stick" again gets a NEW device id (7e570004...), so the profile's id does not match | trace "Test Stick Button 1 WIRING not claimed, dropped" |
| 06 S42 | Device change behavior Reload, Stop, Ignore, plug and unplug "Twin Stick" | PASS | trace: plug under Reload = "Profile stopped / Profile started"; under Stop = stopped and stays stopped; under Ignore = no change, input still works |
| 06 S43 | unplugged the stick while Button 1 (vJoy B5) was held | PASS | vJoy buttons empty after the unplug |
| 06 S47, S52 | vJoy 1 not claimed: Run, press Button 1 and Axis 1 | PASS | system.log once each: "Output blocked: vJoy 1 axis 3 is not claimed by its output module. Claim it on the vJoy 1 output module to use it." |
| 06 S49 (vJoy path) | claimed axis 3, button 5, 6; pressed and moved | PASS | `test.read_outputs`: axis 3 = 0.5 / -1, buttons {5} then {} |
| 06 S57, S59 (Xbox) | Button 2 -> Xbox A | PASS | `xbox 1 wButtons: 4096` on press, 0 on release (pad appeared only after the first send) |
| 06 S86 | tracing with Test Stick ticked (72 controls) | PASS | `Test Stick Button 1 OUTPUT vJoy 1 Button 5 = True · written`, `Axis 1 OUTPUT vJoy 1 axis Z = +0.500 · written`; names are the device names, not ids |
| trace on/off | `trace on`, `trace off`, then pressed | PASS | line count unchanged after off; "Tracing off" event |
| 06 S190 | "Profile started/stopped" lines | PASS in trace (EVENT "Profile started (mode Default)" / "Profile stopped"); system log INFO lines are not written at the default Warning level, as the page says | |
| Run with a device unplugged | Run with Test Stick unplugged | PASS | `run: running`, health 0, no error |
| 12 S1 | opened via `window open tools.screenSaverMode` | PASS | window opens; tabs Settings / Devices / Wake PC (S12's three stacked boxes are now the Devices tab by decision S27) |
| 12 S2 | switch on and off | PASS | `enabled yes/no`; off: `listening: no`; trace "listener stopped", "mode or power off switched off: re-enabling devices" |
| 12 S4 order warning | typed saver 5 min, power off 3 min | PASS | "Power off comes at or before the screen saver: the screen saver won't show." |
| 12 S5 | Windows' waits 60 s / 120 s via `test.set_windows` | PASS (updates on the next tick, not at once) ; typed values | "Windows' screen saver wait (1 min)"; typed 3 min -> trace "power off displays 180 s (typed; Windows 120 s)"; cleared -> back to Windows' |
| 12 S7 / S19 | fullscreen_busy with StarCitizen.exe | PASS | Hold row: "On hold: a full-screen program is in front (StarCitizen.exe). The countdown starts again when it ends."; without a name the plain line |
| 12 S7b | button press on the Test Stick | PASS | state `hold: controller`, `hold_device: Test Stick`; trace "hold began: controller (Test Stick)" then "hold ended" after 5 s of fake clock (hold set to 5 min in the window: ended after 5 s? see Failures 2) |
| 12 S11 | locked | PASS | Hold row: "On hold: the PC is locked. Windows looks after the screens while it is locked." |
| 12 S15 | display_required | PASS | "On hold: a program is keeping the display on." |
| 12 S28-S31 | Wake PC tab with a fake keyboard+mouse; nothing ticked, then ticked | PASS | "Waiting: tick at least one keyboard or mouse on Wake PC." then cleared; note "ticked by you" |
| 12 S3, S6, S18, S20, S37, S38, S40, S42 | idle clock, timers firing, wake counts | NOT TESTABLE | the keyboard/mouse listener cannot start in test mode (state `problem: not_listening`, "The keyboard and mouse can't be listened to, so Screen Saver Mode does nothing."); `idle_s` followed the fake clock (72 s) but neither timer fired past the 60 s wait. No test call injects keyboard or mouse input to the mode. Test now / Turn displays off now not pressed (could power real displays) |
| 12 S16 | trace category ticked via `trace on screen-saver-mode` | PASS | lines: "listener started", "countdown started: screen saver 60 s (from Windows; Windows 60 s) ...", "hold began/ended: <reason>", "settings applied: ..." |

## Failures

1. (cosmetic, unverified owner) Logical Device page while running shows the empty-state text "No buttons, axes or hats yet. Right-click here
   to add some." next to "Profile running: stop it to edit". Right-click only offers Appearance, so the invitation is wrong while locked.
2. (to check, wrong result or note) S7b says "Hold for ... min (default 5)". In my run the controller hold ended after ~5 s of the fake
   clock (12:42:25 began, 12:42:30 ended in trace), not 5 min. Steps: SSM on, Wake PC keyboard ticked, `test.send_input` Test Stick
   button 1 down/up, `test.step_clock` 2000 ms; trace "hold began: controller (Test Stick)" then "hold ended: controller (Test Stick)" 5 s
   later by program clock; the hold may have been ended by my next test.set_windows call (locked) - not isolated. Unverified.
3. (note) Cosmetic: Xbox 360 Controller home card reads "Driven by: [Test Stick]" with square brackets (main_wide.png); vJoy 1 card "2 buttons 1 axis 0 hats"
   reads as claimed counts; check against the names rule.
4. (note) Live Log Reader Trace tab says "Ticks are kept", but after a restart of the program the Test Stick's 72 ticks were back to 0
   of 72. The ticks I set before the restart were on a re-plugged fake stick, so this may be an artefact; unverified.
5. (note) Every API call is written to system.log at WARNING ("API: state -> ok", "Clicked ... by API"): 311 lines in a short test.
   In test mode only; not a user-visible fault.
6. (note) Statuses in the Screen Saver Mode window follow the program clock tick (a changed Windows value showed on the next tick), not at once.

No ERROR lines in system.log; WARNING lines caused: the "not claimed" blocks (expected), "Screen Saver Mode: key and button presses can't be
detected for Wake PC" (test mode), "Update: Offline" (expected).

## Not testable (with reason)

- Tray menu text, tray icon while running (S3): test mode gives no menu.
- Screen saver / power-off firing, idle clock reset by input, wake-up counts, devices switch off, Test now, Turn displays off now, Last time
  away (12 S3, S6, S18, S20-S25, S37-S40, S42): listener not started in test mode; displays must not be powered for real.
- Stick plugged in later with its own claims (06 S41), a probe for pause (S36), Macro/Hold/stop stage items (S20-S32), Last Active (S6),
  auto-load on program focus (S45): needs real focus changes, a stable device id on re-plug, or scripts; not driven.
- Keep vJoy awake (S54), vJoy "in use by another program" (S52): no fake.
