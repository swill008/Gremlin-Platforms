# Behaviour walk C: pages 07, 08, 09, 10, 12, 13 (Rust program, batch 8 build, test mode, off-screen)

Agent WALK-C, 2026-12-13, 09:06 to 09:27 (no timing data existed; guess was 30-60 min). Step 2 of `claude/plans/rust-port-full-audit.md`. Code audit C: `claude/audits/2026-12-13-code-audit-C.md`.

## How it was run

- Copy of `b8_app` as `scratchpad/walkc_app` (plus `platforms/qoffscreen.dll`), `GREMLIN_RESOURCE_DIR=.../b8_res`, `--test-api`, `QT_QPA_PLATFORM=offscreen`, `QT_QPA_FONTDIR=C:/Windows/Fonts`, fresh `USERPROFILE=scratchpad/walkc_profile`. Control API on (test mode forces it on). Driven with `gremlin_ctl` (`scratchpad/walkc_ctl.sh`, `walkc_c.py` batch driver). Test data made only in my profile: an OSC module file with 10 inputs and a profile `walkc_osc.xml` with one Map to vJoy binding per input (`walkc_gen.py`).
- 5 program starts (two killed by me after a hang, see FAIL 1 and 2). The last was closed with `file.exit`; its process is confirmed gone (`tasklist` shows no `gremlin_app`). WALK-A's and WALK-B's instances were not touched. Nothing written outside the scratchpad except this file.
- Important limit found at the start: **test mode keeps OSC off** (13 S32, D-13-TEST-MODE-GAPS; `test_mode.rs:525` "the manager opens no port"). No UDP port ever bound (checked with `netstat` while stopped, running and with the Monitor unfolded). So every OSC statement that needs a real port or a real packet is NOT-TESTABLE here (the Rust tests cover them through `osc_message()` fakes). There is no control call that injects an OSC packet.
- Second limit: the control API's coordinate `window click` (left or right) did not reach list rows, Home cards, check boxes or the OSC Setup tab bar (it did reach popup menu items and the empty page background); `window press` on a named button, `window type`, `window key` and menu presses work. Whether that is the tool or the program is not decidable from here, so those statements are UNCLEAR or NOT-TESTABLE, not FAIL.

## Counts

| Result | Count |
|---|---|
| Statements checked by behaviour, PASS | 52 |
| FAIL | 3 (two hangs, one missing error dialog) |
| UNCLEAR | 8 |
| NOT-TESTABLE-HERE | about 330 of the roughly 470 section 8 statements on the six pages (groups below) |
| Not walked (time) | the rest of page 08 (Restore, Copy, Swap, Auto Mapping with modules, History restore) and page 10 sections C to K (need a selected device row, which could not be clicked) |

I did not reach every statement; the table above is what was actually observed. The NOT-TESTABLE list says why per group.

## Code audit C confirmations

| Finding | Verdict | Evidence |
|---|---|---|
| C-01 OSC always-listen not started | not testable by behaviour | Test mode has OSC off by design (13 S32), so a closed port proves nothing. Observed: port 8001 never bound; Home OSC card reads "Not listening yet" after 60 s with Listen on (default), stopped, running, and Monitor unfolded. The code finding (no Part for `Step::OscAlwaysListen`) stands on the code read; it needs a normal-mode run, which this walk may not do. |
| C-02 OSC setting changes do not rebind | not testable | Same: no port in test mode. Saving a new port in OSC Module Setup does write the file (`server.port` 8002 then 9001) and the Setup's own address line follows it ("127.0.0.1:8002"). Whether a held port moves cannot be seen. |
| C-03 no OSC error dialog | not testable | Listen needs the port; Listen could not be pressed (menu reached, but no port in test mode). Other error dialogs do work: "Could not run the profile" appeared as a modal (so the ShowError path itself is wired). |
| C-04 exports drop macro key steps / keyboard conditions | not testable | The only export I could start, Export Device on the OSC device, hangs the program (FAIL 2), so no pack was written to inspect. A Test Stick pack could not be reached (Device Bindings page arrows do not react to clicks). |
| C-05 no refused-save dialog | **CONFIRMED** (Module Setup path) | I corrupted `modules/OSC/module.json`, changed the port in OSC Module Setup and pressed Save Module. Result: file left untouched (good), a generic modal "Save Failed / Not written. It is still only on this screen." and a system-log ERROR line naming the file and "not valid JSON". No error window with Python's text ("Nothing was saved: the module file ... is damaged (reason). Its device's inputs are blocked until it is fixed. Restore the file, fix it, or choose Start Fresh ..."; Python `module_file.report_refused` -> `display_error`). The Device Mapping Editor Save path could not be tried (could not make the map dirty without canvas clicks). |
| C-06 stale OSC bindings after renumber/delete | not testable | Needs an app-side delete or renumber of an OSC input (right-click on a row, or Setup check boxes); clicks do not reach them. An external edit of `module.json` is not a trigger in Python either (only app writes emit `oscDeviceModified`), so that test would prove nothing. |
| C-07 missing OSC trace line | not tested | Trace OSC lines need Run with a real OSC output; not reached. |
| C-08 Library freezes during file work | not tested | Needs saved setups; no row could be selected. |

## FAIL / UNCLEAR table

| # | Page | Id | Statement (short) | What happened | Evidence | Python behaviour | User-visible effect |
|---|---|---|---|---|---|---|---|
| F1 | 07 | S19, S135, S134 (Insert menu) | Insert > Shape etc. are menu commands in Edit mode | In Device Mapping Editor, Test Stick, after File > Edit Mapping, pressing Insert then **Shape** freezes the whole program: one thread at 100% CPU (3 s of CPU per 3 s), every call afterwards times out ("took over 10 s"). Reproduced twice (09:18 and 09:21), killed by me. Without a device the item is disabled and nothing happens. | `system.log` shows the `window.press ... Shape -> ok` line and then only "took over 10 s" errors; `Get-Process` CPU delta 3.06 s over 3 s; no qt.log line. | Submenu of draw tools opens (Python menu bar has the same Insert items). | The program locks up; only killing the process recovers it. Could not tell whether a real mouse click on Insert > Shape does the same (the API press opens the submenu). |
| F2 | 08 | Export Device (S57 / S111; 07 S101 background export) | Export writes a `.gmap` and the window stays responsive | Tools > Export / Import Device, device OSC, Export… with `test.answer_dialog {path}` queued: the whole program deadlocks (all threads waiting, 0% CPU), no file is written, every later call times out. Reproduced twice (09:23, 09:25). With `{cancel: true}` queued, Export… returns and the program stays alive. | `.agent-logs/WALK-C.log`; `system.log` last lines; thread states (21 threads, all Wait, 0 CPU); `walkc_exports/` empty. | Writes the file, keeps responding. | Export Device freezes the program in test mode. Not checked whether a real (non-test) file dialog does the same; the file dialog answer path is the test rig's. |
| F3 | 07 / 03 | S12 (refuse to save into a damaged module file "saying so") = C-05 | A refused save says so | Refusal works, but only a generic "Save Failed" dialog and a log line; no message that the file is damaged or how to fix it. | See C-05 above. | `refused_message(...)` text in an error dialog. | User sees "Not written" with no cause. |
| U1 | 09 | S5 | Bad or blank port falls back to the default | The Server tab's Port field refuses a bad value with the message "A port is a whole number from 1 to 65535." and keeps the old value (so blank or 70000 does not become 8001). The fallback is only on file load (golden-tested). | `window type ... oscServerPort 70000` then `messageText`. | `SettingField` + `write_server` clean: not compared line by line; the Rust code (`osc_server_window.rs set_value`) is a port of the Python backend. | Probably as Python; the spec sentence reads as a fallback while the UI refuses. |
| U2 | 09 | S116 (Output, Feedback, Discovery tabs), S9 (Default target), S96, S119, S120, S144 | Four setup tabs and their content | The tab strip shows Server / Output / Feedback / Discovery, but clicking a tab, Right/Space keys and a drag did not switch tab, so the other three tabs could not be read. | `window click oscTabOutput` and `113,320`, `window key Right oscTabServer`, `window set oscSetupTabs` (not a tab bar for the API). | n/a | Unknown: tool limit or a tab strip that does not take clicks. |
| U3 | 09 / 10 / 03 | S10-S16, S24-S28, S135, S145, S146; Library S10-S15 and Home card menu | Row context menus, row selection, card menus | Left and right clicks on OSC rows, Library rows, Home cards and unnamed check boxes had no effect (no menu, no selection). Right-click on the empty OSC page did open the menu (Feedback settings, Appearance, Add Inputs, Groups, Order; Add Inputs > Add, Import, From TouchOSC Layout, Listen). | `window click ... right`, `read details` shows no `ContextMenu`. | Menus open. | Unknown; the same blocker hides most of pages 09 and 10 section C onward. |
| U4 | 13 | S7 | Changes through the API go into History marked "by API" | History file has `"title": "Changed Minimize to tray (by API)", "by": "api"`; the History window shows the group and its two rows as "Changed Minimize to tray" with no "(by API)". | `history/settings.jsonl` vs `window read History`. | Python stores the mark in the title (`BY_MARKS`); how its window showed it was not compared. | The mark is not visible to the user. |
| U5 | 13 | S33 | A `test.send_input` id the device lacks is `bad_args` | `test.send_input {Test Stick, axis, id 4}` is accepted (handled true). The Test Stick's axes are 1, 2, 3, 6, 7, 8. | `call test.send_input` answer. | Python `_send_input` does the same (no per-device check): spec and both programs disagree. | None for users (test rig). |
| U6 | 12 | S40 | Tray menu has Screen Saver Mode and Turn displays off now | `test.read_tray` answers `shown: true, menu: []` with Screen Saver Mode on. May be that the menu is recorded only when shown. | `call test.read_tray`. | Same call returns the last shown menu. | Unknown. |
| U7 | 09 / 03 | S115, S16 (labels), 05 | OSC address shown in place of "Button 1" | Health (Tools > Health) lists OSC bindings as "Button 1", "X Axis", and every OSC binding shows "Binding output not found" / "Not plugged in" (10 problems) although vJoy 1 exists in the test rig and the vJoy card says "Driven by: [OSC]". The OSC page rows and Home OSC card show the same warning ("10 binding outputs not found"). Likely because test mode has no vJoy output module file (Auto Mapping Tool also lists no output modules), but not verified. | `walkc_shots/home1.png`, Health read. | Chips/labels show addresses (S115); Health not compared. | A fresh test profile starts with a red health badge (10). |
| U8 | 12 | S37 | Test now countdown | Cancel test (N) counts with the program's fake clock (5, 2, then back to Test now after `test.step_clock`), not real time; whether the real sequence ran with fakes cannot be seen. | state and button text. | Same fake clock in Python test mode. | None. |

## Other observations (not statement fails)

- `WindowScreenSaverMode.qml:402` TabBar `implicitWidth` binding loop: 3 lines in `qt.log` again (already in the window audit).
- `QFontEngineFT: Failed to create FreeType font engine` lines in `qt.log` when Module Setup opens (fonts folder env; probably the harness).
- OSC addresses are stored as typed ("/Btn/One"), not lower case, though 09 S15 says "stored in lower case". Python's `osc_rows.py` also keeps the case and only compares by `casefold`, so it is a spec-wording gap, not a Rust difference.

## PASS ids (compressed)

Page 13: S1 S4 S5 S8 S9 S11 S12 (endpoint.json has address, key, version, pid) S13 S17 (the 41 command ids equal Python's `main_commands.js`) S18 S20 S23 S24 S25 (codes bad_args, not_found, refused, unknown_call) S26 S27 S29 S30 S34 S35 S36 S38 S39 (bad key) S40 (outside point) S43 S45 S47 S48 S49.
Page 12: S1 S2 S4 (order warning shown) S7b ranges (movement 1-50, hold 1-60 refused outside) S9 (nine status rows in order) S12/S13/S17 (Devices tab with Refresh Devices; Programs and System with shield Refresh buttons and the described texts) S27 (tab heading and description) S28 (tabs Settings, Devices, Wake PC; heading "Allow this device to wake the PC") S31 (Waiting text) S36 (default 10 s, 1-60 enforced) S37 (button becomes Cancel test (N)).
Page 09: S6 (8001 shown in Setup and its address line) S3 host check message ("... is not an IP address or a computer name.") S30 S34 S46 (`*` in title, Save writes OSC file) S91 S117 S118 (no pane with no selection) S132 S134 (settings lines present) S136 (find bar, type filter, OSC Setup, Monitor, no footer) S137/S138 (Monitor panel, Pop out window, closing it returns the panel) S33-none.
Page 07: S2 (no file written while no device) S3 S4 (Device list OSC, Keyboard, Logical Device, Test Stick; no vJoy/Xbox) S7 S19 S20 ("Saved to the module file." and file created) S27-none S46 (pool from what the device reports) S96 S99 S100-none S135 (menu bar order File Edit View Insert Arrange Leader Format Help) S138 (banner texts) S59 (Mirror on an empty map says "Mirrored left to right. Undo puts it back." and Cancel does not ask).
Page 10: S3 S4 S64 S65 S66 (chips, search box, status bar text, Internal Inputs heading under the divider, rows with thumbnail, name, "No saved setups", Connected badge) S36-none.
Page 08: History window (S-history list, day heading, groups, refresh and Clear) opens and lists module saves and the settings group; Export cancel path returns normally.

## NOT-TESTABLE-HERE (by group)

- **OSC network behaviour** (09 S1-S4, S7, S8, S17-S21, S36-S43, S93, S139, S141, S142, S143, S147-S153, S158-S176 receive/rate/encoder/pattern/feedback/discovery/trace, S112-S114): test mode has OSC off and there is no OSC packet call (13 S32). Covered by Rust unit tests only.
- **Real devices and Windows facts** (12 S3, S5, S6, S8, S11, S15, S18-S25, S29-S35, S38-S43; 13 S3 Windows reads; 02 related): test mode fakes the keyboard and mouse hooks, power plan, screen saver, powercfg, helper and HID reads (Windows' times read "never" although this PC has 180 s and 300 s).
- **Canvas gestures and pictures** (07 S14-S18, S26, S29-S44, S47-S58, S60-S95 drawing parts, S101-S150): need mouse drags and file pickers on the canvas; the map could not be made dirty, so Save/Cancel/recovery-copy paths (S21-S38) were not exercised either.
- **Row, card and tab clicks** (09 S10-S16, S22-S28, S116 tabs, S119-S125, S129-S135, S144-S146, S155-S157; 10 S5-S15 and sections C-K; 07 S1 card menu): the API click did not reach them (U2, U3).
- **Library, Copy, Swap, Change vJoy Output, Device Pack import, Restore** (10 S16-S58, 08 packs and history restore): need a selected device row or saved setups; Export hangs (F2).
- **Native dialogs and file pickers** (09 Import Choose File, Add Image; 07 Import Picture, Print): only answered by `test.answer_dialog`.
- **Sound, speech, tray, look and Help chapters** (09 S541-S594 group: sound, speech, tray, dark/light, UI scale): not walked; recorded by fakes in test mode and the tray call returned an empty menu (U6).

## Files kept

Scripts and raw output: `scratchpad/walkc_*` (start/ctl scripts, `walkc_gen.py`, `walkc_c.py`, `t13a.py`, `t13b.py`, `t12a.py`, `t09a.py`, `t09b.py`), screenshots `scratchpad/walkc_shots/`, profile `scratchpad/walkc_profile/` (system.log, qt.log, history). Log lines: `.agent-logs/WALK-C.log`.
