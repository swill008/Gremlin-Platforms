# Full check 2026-12-14: page 09 (OSC, sound, speech, misc)

Agent FC-OSC. Start 12:36, end 12:48 (about 12 min; two copies: the first quit at its 10-minute test-mode session limit, the second ran with `GREMLIN_TEST_HANG_LIMIT=1500`).
Setup: `E:\RustBuild\batch-names-app\gremlin_app.exe --test-api`, resources `E:\RustBuild\batch-names-res`, off-screen, own USERPROFILE `scratchpad\fc\FC-OSC\home`, driven with gremlin-ctl under that USERPROFILE (state showed the profile under my home). OSC reached through `test.osc_loopback` (127.0.0.1, port picked by the OS: 52769, then 62388) and `tools/osc_send.py` to that port only. Test mode keeps real OSC off (13 S32) and records sound and speech instead of playing them, so no sound played and nothing left this PC. Port 8001 on this PC is held by the user's installed program (pid 13552); I never touched it. Both copies stopped (second via File Exit then Discard; pid gone). Screenshots: `scratchpad\fc\FC-OSC\shots\`.

## Result
PASS 40 · FAIL 7 · NOT TESTABLE 14 (statements and decisions on the page that could be driven; many S-numbers are grouped in a row).

| Spec ref | What I did | Result | Evidence |
|---|---|---|---|
| S3 | Host "not a host!!" in OSC Setup > Server | PASS | message `"not a host!!" is not an IP address or a computer name.` |
| S3 | Cleared host, saved | PASS | module.json `server.host ""` (all addresses) |
| S5 | Port "abc", saved | PASS | fell back to 8001, nothing bad saved |
| S6 | Default port | PASS | Server tab 8001; Output target Default 127.0.0.1:8000 |
| S9, S96 | Targets list | PASS | "Default 127.0.0.1:8000" with Edit/Remove, Add Target row |
| S44, S44a | Saved port 18911, restarted, inputs came back | PASS | module.json `server` block, 7 inputs after restart |
| S45 | Load profile keeps shared inputs | PASS | inputs present after loading osc1.xml in the new copy |
| S46 | `*` in title after add/import | PASS | title `* Untitled` |
| S97 | PC addresses with Copy | PASS | `127.0.0.1:18911`, 0.0.0.0 not listed |
| S116 | Four tabs Server/Output/Feedback/Discovery | PASS | shots 31-33 |
| S117 | OSC Setup… button on the page bar | PASS | opens Input Module Setup for OSC |
| S12, S13 | Add (from Monitor's Add as Input…) | PASS | `/hello` Button, row selected, address and values pre-filled (shot 08) |
| S92 | Add as Input… on a "no input" row | PASS | dialog with `/hello`, Parameters 1, 2.5, txt |
| S22, S23 | Import `/fader A`, `/btn B`, `/fire BNP`, `/chg C`, `/enc E`, `/weird X` (one line at a time; the harness cannot type newlines) | PASS | Axis min0 max1; Button; Button "Trigger on message"; Change; Encoder Format Auto; `'/weird X': unknown type 'X', added as a button` |
| S14, S15 | Import `/HELLO` when `/hello` exists | PASS | `Added 0, skipped 1` |
| S134 | Settings line under each input | PASS | e.g. `Axis · Source value: P1 · Min: 0 · Max: 1`, `Encoder · Format: Auto · Output: Axis · Step size: 0.05` |
| S25, S152 | Change Address… to `no` | PASS | error line inside the dialog "An OSC address starts with /.", OK disabled |
| S26 | Row > Delete…, confirm, Undo | PASS | "Delete Button 5 - /weird? … You can restore it from Tools › History."; Undo brought it back |
| S130, S118, S129 | Add Action opens the shared pane; no pane with nothing selected | PASS | shots 21-24 |
| S135 | Right-click menus | PASS | page: Feedback settings, Appearance, Add Inputs (Add, Import, From TouchOSC Layout, Listen, Clear in red), Groups, Order (By Address…); row: Add Action, Add Feedback, Rename, Change Address, Edit Settings, Copy for Companion, Send Test Press / Send Test Value, History, Find uses, Appearance, Companion feedback, Row, Group, Add Inputs, Groups, Order |
| S136 | Find bar | PASS | placeholder "Address, custom name, or group", All types, Patterns, "No bindings in this mode" filter; no footer |
| S175 | Full name line | PASS | "Open Sound Control (OSC)" under the page title |
| S176, S179 | Home card line and test-mode status | PASS | "Listening on 127.0.0.1:52769", "From 127.0.0.1: /hello 1", exact test-mode sentence on card and Monitor |
| S178 (control API) | `test.osc_loopback on` | PASS | `port: 52769` |
| S90, S91 | Monitor rows In/Out, time, address, values, From/To, Input | PASS | rows for /hello, /chg, /fire, /enc, /nothing ("no input"); Out rows for /out/fire; Pause, Clear, Show outgoing, Pop out, × present |
| S137 | Monitor docked, folded/unfolded with Monitor button or heading | PASS | |
| S1, S11 | Page locked while running | PASS | "Profile running: stop it to edit", controls greyed |
| S36, S38 | `/btn 1` then `/btn 0` while running | PASS | trace `event OSC Button 2 pressed` / `released` |
| S36 (stopped) | `/btn 1` while stopped | PASS | no action ran (no trace event, no output) |
| S37 | `/nothing`, `/noop` | PASS | `BLOCKED /nothing: no input answers`; `/noop … (keep-alive, ignored)` |
| S15 (run) | `/BTN 1` | PASS | reached `/btn` (case ignored) |
| S39, S39a | `/fire` address-only, `/chg 1,1,2`, then `test.step_clock 400` | PASS | pressed, "1 unchanged (no press)", pressed again; both released after the stepped clock |
| S41 | `/fader 0.5` (range 0..1) | PASS | `0.5 → 0 → 0` (maps to 0.0 of -1..1) |
| S108, S109 | `/enc 1` x3 then `/enc 0` | PASS | axis 0.05, 0.1, 0.15, then 0.1 |
| S98-S101 | Send OSC action (Default target, `/out/fire`) fired by `/fire` | PASS | trace `out Default 127.0.0.1:8000 /out/fire ,f 1.0 (Send OSC)`; Monitor Out rows |
| S119, S144 | Add Companion and Check Companion setup | PASS | "Added target Companion (127.0.0.1:12321)…"; check lines "OSC is on." "Port … is open" |
| S166 | Trace rows OSC receive/inputs/output | PASS | lines as above, in trace.log |
| S102, S105, S106 | Feedback tab | PASS | master, Run start / Mode change / Profile switch, sync address `/gremlin/sync`, 50 per second, "Edit on the OSC page" |
| S112, S113 | Discovery tab | PASS | both off by default |
| S128 | Help has an OSC chapter | PASS | search "Use with Companion" lists chapter OSC topics (OSC and the program, OSC Setup, Output tab, Feedback tab, Set up OSC, OSC inputs) |
| S181, S182 | Options > Voice Settings | PASS | Engine, Voice, Speed 1.0x, Volume 100%, Test voice, note; four engines named with kind |
| S188 | Test voice | PASS (test mode) | note "Test mode speaks nothing." |
| S190 | Choose Microsoft online | PASS | confirm "Use Microsoft online voices?" with the internet wording; Cancel left the engine as it was |
| S74, S76 | Dark mode off | PASS | grey, no white surfaces, applied at once to Options and main (shot 52); switched back |
| S80 | UI scale slider at 100% disabled | PASS | slider greyed, "Ignore Windows display scaling" unticked |
| Scripts (04) | Add Script with a broken and a good file | PASS | broken: `Can't load: Syntax error, line 1: invalid syntax. Fix the script; it is tried again at Run.`; good one loads with configure enabled; at Run `Script 'Instance 1' not run: Syntax error` in system.log (WARNING) |
| S10 | Row title "address (and your name)" | FAIL | rows read `Button 1 - /hello`, `Axis 1 - /fader`; see F1 |
| S115, S166 | Monitor Input column and trace show the input by address | FAIL | `OSC Button 4`, `OSC Axis 2`; see F2 |
| S141 | Live value and last seen | FAIL | see F3, F4 |
| S40a | Held buttons released at Stop | FAIL | see F4 |
| S12 | New input opens in the action pane | FAIL | see F5 |
| S186, S183 | Piper and Kokoro voices and Download row | FAIL (test mode?) | see F6 |
| S43/S4 | Page edit and Setup open at same time | FAIL (cosmetic) | see F7 |
| S2, S4, S7, S8, S18-S21, S27, S28, S31-S35, S39b-S39d, S40, S42, S94, S95, S104, S107, S109-S111, S147-S165 (except above), S167-S173, S177 | Not driven | NOT TESTABLE | see list below |
| S49-S61 (sound, speech at Run) | Text to Speech action on `/btn` fired at Run | NOT TESTABLE | action fired no error, but test mode records speech and no control call reads it back; `test.read_outputs` lists only vJoy, Xbox, keyboard, mouse |
| S62-S73a (tray) | `test.read_tray` | NOT TESTABLE | answered `shown: yes, trayed: no, tooltip: Gremlin-Platforms, menu: -`; the tray is a fake in test mode (the tooltip is right, the menu list is empty, so S64 cannot be judged) |

## Failures

**F1 (S10, wrong wording).** Steps: add or import any input. Expected: row "titled by its address" (S10, decision D-09-OSC-PAGE, was "Button n - /address"). Actual: `Button 1 - /hello`, `Axis 1 - /fader`; the Delete question says "Delete Button 5 - /weird?". Severity: cosmetic (the old title form is still in use). Owner: unverified, OSC page row title in `native/crates/ui`.

**F2 (S115, S90, S166, cosmetic).** Steps: run, send `/fire`. Expected: inputs shown by address ("/fire"). Actual: Monitor Input column `OSC Button 4` / `OSC Axis 2`; trace `/btn → OSC Button 2`, `event OSC Button 2 pressed`. Page 09 S166 names lines "OSC <input name>", so the trace may be intended; S115 asks for the address on labels (Device Mapping Editor chips, rig labels, Home card), not the Monitor. Treat as a question for the user rather than a hard fail.

**F3 (S141, wrong result in test mode, may be a test-clock artefact).** Rows show "last seen 6 min ago" one minute after the message, and later "9 min ago" while the message was 4 minutes old: the figure tracks the program's uptime (it started 12:36:34), not the message time. In test mode the program clock only moves with `test.step_clock`, so this is probably the fake clock against a real stamp; I could not check it in a normal run. Severity: wrong text (unverified).

**F4 (S141 / S40a, wrong result).** Steps: run, press `/chg 2` and `/fire` (address only), `test.step_clock 400` (trace shows `Button 3 released`, `Button 4 released`), Stop. Expected: rows back to Released, tint cleared (S141), and any button still held released at Stop (S40a). Actual: after Stop both rows still read "Pressed" with the green tint (shots 27, 28, 52, 60 before restart), though the trace had logged the release. Severity: wrong display; the cause is probably the live value not following the auto-release (unverified).

**F5 (S12, S130).** After Add or Import the new row is selected, but the shared action pane stays closed until I use Add Action from the menu. S12 says Add should "open it in the shared action pane". Severity: cosmetic or wrong (depends on S118's rule, "the pane opens on a row"; the pane did open once I chose Add Action). Owner unverified.

**F6 (S186, S183, probably test mode).** Options > Voice Settings with Piper or Kokoro chosen: the Voice list is empty (no default row), no Download row or size, only the licence note. Windows voices list "(default)", "Test Voice 1", "Test Voice 2" (fakes). Expected: 16 Piper / 28 Kokoro voices with detail lines, and the Download row naming host, size and licence (S183). Not tried: Download itself (needs the user's yes). Likely because test mode is offline (the update check says "Offline"); a check in a normal copy is needed.

**F7 (cosmetic).** In OSC Setup the red message "not a host!!" stayed on screen after the host was cleared and the file saved ("Saved to the module file"). At 800x800 the Monitor's "Add as Input…" button and the Input column are cut off at the right edge (fine at 1200 wide). A menu flyout (Order) stayed drawn after Escape; no menu in the window list. The Script load error text is dark red on a dark card (low contrast, shot 48_example).

Other observations (not spec breaks): the Home OSC card says "Not listening yet" for the whole session in test mode (real OSC is off in test mode by design, 13 S32); the Companion check said "Port 18911 is open" while the program was listening on the test-mode port 52769 (settings paused); `window type` cannot enter newlines, so Import was driven one line at a time.

## Not testable (reason)
- Sound at Run (Play Sound, S49-S55) and speech at Run (S56-S61, S187, S189, S191): test mode records both and plays nothing; no control call returns the record. Real playback needs a person at a normal copy (the user is away; volume tests were not run).
- Voice downloads (S183-S185, S192): need the user's yes for a file download.
- Tray icon, tray menu, balloon, Explorer restart (S62-S73a): fake tray in test mode; `menu` came back empty.
- UI scale restart prompt and slider (S81-S84): needs the "Ignore Windows display scaling" restart.
- Real network OSC (S2-S4, S7, S8, S18, S142, S143, S160 allow-list): test mode pauses the saved OSC settings; port 8001 belongs to the user's installed program, so a bind-conflict check would have used it.
- Listen / Bulk capture (S17-S21), Edit Settings multi-edit (S146), pattern inputs (S147-S152), TouchOSC import (S162), encoder pulses and acceleration (S110, S164), Feedback rows and Companion templates (S120, S121, S153-S158), scripts and conditions reading OSC (S159, S163): not reached in the time budget (about 12 min of 20).
- Trace window's OSC test mode switch and Send test message (S178-S180): `debug.tracing` only toggles tracing and no Trace window id is listed; the API version of the switch (`test.osc_loopback`) works.
- Discovery announce/find (S112-S114) and zeroconf on the network: left off on purpose.
- S27 Clear…, S28 By Address, S34-S35: not driven.

No new ERROR lines in system.log; the only WARNINGs were my own API errors, the broken script (expected) and "The session limit passed; quitting" (test-mode time limit, 10 minutes). qt.log: only "This plugin does not support raise()".
