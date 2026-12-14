# FC-DEVICES: devices, input, modules (02, 03), 2026-12-14

Agent FC-DEVICES. Start 12:36, end about 12:45 (clock `date +%H:%M`).
Setup: `E:\RustBuild\batch-names-app\gremlin_app.exe --test-api`, resources `E:\RustBuild\batch-names-res`, off-screen, temporary USERPROFILE `...\scratchpad\fc\FC-DEVICES\home` (logs, modules and `api\endpoint.json` all under it, so it was my own copy), driven with `gremlin-ctl` under the same env. Test Stick and vJoy built in; Zeta, Alpha, Test Stick again and Probe Stick plugged with `test.plug`. Profile `p1.xml` (Test Stick axes 1-2 and buttons 1-2 to vJoy 1, plus an unplugged "Gladiator NXT" with a stored name). Screenshots in `scratchpad\fc\FC-DEVICES\shots\`. My program was ended with `file.exit` plus Discard; no process of mine is left. The Input Tester I started by hand (pid 32276) was killed by pid; the installed program's tester (pid 21744) was not touched.

Result: 18 PASS, 5 FAIL, 6 NOT TESTABLE. Spec page 02 S1-S151 and 03 S1-S118 are very long; I drove the user-visible device, naming, claim, module-setup and input paths and did not walk every statement.

| Spec ref | What I did | Result | Evidence |
|---|---|---|---|
| 02 S1 | Plugged Zeta, Alpha, Test Stick (twin); `devices` | PASS | Order Alpha, Test Stick, Test Stick (2), Zeta, then vJoy, then not plugged in |
| 02 S3 / 03 S70, S71 | Read Home cards | PASS | Cards for each stick, Keyboard, OSC, vJoy, Xbox 360 Controller, Logical Device |
| 02 S11, S14 | Plugged a second "Test Stick" | PASS | named "Test Stick (2)"; Alpha/Zeta unchanged |
| 02 S25-S27, S33 (plug/unplug) | `test.plug`, `test.unplug` | PASS | `devices`, cards and Health follow (Health changed to "Not plugged in (6)") |
| 02 S151 step 5 (stored name, unplugged) | Unplugged Test Stick with bindings; read Health and Search | PASS | Health heading "Test Stick", Search heading "Test Stick", ghost device "Gladiator NXT" named from profile |
| 02 S151 step 2 (user's name) | Renamed an unplugged stick in Device Library to "Old Stick" | PASS | Health and Search heading "Old Stick", Home card "Old Stick", folder renamed (03 S131) |
| 02 S151 / 03 S73a | Renamed "Probe Stick" -> "Renamed Probe" | PASS (card, library, `expected.json`); see F3 for the API | Home card, Device Library row, `tester\expected.json` say "Renamed Probe" |
| 02 S151 "no Unknown device" | Searched all windows read | PASS | none seen; no raw ids shown (see F5 for the library suffix) |
| 02 S151 vJoy "vJoy Device N" | Cards, titles, monitor, logs, `devices` | FAIL | F1 |
| 02 S151 Delete Device wording | Home card menu > Device > Delete Device on "Old Stick" | FAIL | F2 |
| 02 S151 control API reply | `gremlin-ctl devices` after the rename | FAIL | F3 |
| 03 S13, S14 (claims, gate) | Unticked Button 1 in Input Module Setup, saved while running, pressed it | PASS | no vJoy button 5 output; with it ticked, `test.read_outputs` showed vJoy 1 buttons: 5 |
| 02 S54 / S95 path: press -> binding | Started Run, `test.send_input` button 1 and axis 1 | PASS | vJoy 1 button 5 held; axis 1 -> vJoy axis 3 = 0.6 |
| 03 S29 | Run before vJoy had a module | PASS | one WARNING per output "Output blocked: vJoy 1 button 5 is not claimed by its output module" |
| 03 S28, S36 | Output Module Setup ticked axes 1-3 and button 5; Save Module and Profile; Run again | PASS | outputs sent; "Saved to the module file and the profile." |
| 03 S37, S41 | Input Module Setup from Tools; pressed a button | PASS | row claimed and lit green, "Last change: Button 1 claimed" |
| 03 S42, S43 | Named Button 1; Undo enabled | PASS | file holds `"friendly": {"button:1": "Ffire"}` |
| 03 S46, 02 S30 | Unplugged the stick, pressed Save Module | PASS | "Plug in Test Stick to change its setup. Nothing was saved." Work stays on screen |
| 03 S49 | Cancel with unsaved ticks | PASS | "Unsaved Changes: Cancel / Discard / Save" |
| 03 S78 | vJoy card counts | PASS | after claims "1 button 3 axes 0 hats" |
| 03 S90 | Delete Device three steps | PASS (steps), see F2 for the name | explanation, red confirm, "Device deleted" notice; module folder gone, Health 0 |
| 03 S5, S6 (twin folders) | Re-plugged "Test Stick" with a new id while the old id was unplugged | FAIL | F4 |
| 03 S53 / S150 (axis names) | Module Setup rows | FAIL | F6 |
| 02 S95 trace labels, Input Monitor | Live Log Reader > Input Monitor, pressed button 2 | PASS for the stick, FAIL for vJoy label | `Test Stick · Button 2 pressed [Default] -> Map to vJoy (vJoy 1 B6 (not claimed))` (F1) |
| 02 S99, S110 (Input Tester) | `tools.inputTester`; manual start with my USERPROFILE | PASS (writes `expected.json`; tester starts, writes `result.json`, `tester.log`, ends when killed) | See "Not testable" for the launch from the command |
| 02 S106, S107 | read `expected.json`, `result.json` | PASS | names "Renamed Probe"; tester row names "vJoy Device 1" |

## Failures

F1 (wrong result, cosmetic/naming) vJoy device shown as "vJoy 1", not "vJoy Device 1". Steps: open the program, look at the Home vJoy card ("vJoy 1"), Output Module Setup title ("vJoy 1"), Health and Search ("Map to vJoy: vJoy 1 Button 5"), Input Monitor (`vJoy 1 B6`), the Delete Device dialog and system.log ("Output blocked: vJoy 1 axis 3 ..."), module folder `modules\vJoy 1`. Expected: S151 "a vJoy device reads 'vJoy Device N' everywhere (no 'vJoy N' short form)". Actual: short form in all of those; the Input Tester reads "vJoy Device 1"; `gremlin-ctl devices` says "vJoy Device" with no number (the number is only on the "vJoy 1" side line). Owner (unverified): the vJoy label helper used by `core/src/binding_edit.rs` `device_name` callers / output labels, and `app/src/main_facts.rs`. The Health/Search lines name a control path ("Map to vJoy: vJoy 1 Button 5") so the owner of that label may differ from the card.

F2 (wrong result) Delete Device names the device by its old name. Steps: rename an unplugged Test Stick to "Old Stick" in Device Library, Home card menu > Device > Delete Device. Expected: S151 step 2 / 03 S73a (the user's name). Actual: "Delete Test Stick.", "Delete Test Stick?" and "Deleted Test Stick." while the card above says "Old Stick". Owner (unverified): the delete-device dialog text in the Home card handler (app `main_window.rs` or its device delete wiring), which calls the module's name, not `device_name`.

F3 (wrong result) The control API names a device by its driver name after a rename. Steps: rename "Probe Stick" to "Renamed Probe" in Device Library; `gremlin-ctl devices` still lists "Probe Stick". Expected: S151 "every ... control API reply that names a device" uses the one rule. `tester\expected.json` does say "Renamed Probe" (and keeps `windows_name: Probe Stick`), so only the `devices` reply differs. Owner (unverified): `app/src/test_mode.rs` or the API devices call.

F4 (wrong result, odd state, found by test fakes) Twin plus module folder mismatch. Steps: Test Stick (id ...0001) with a module; unplug it; `test.plug` another "Test Stick" (new id ...0005); `test.plug` also made "Test Stick (2)" (...0004) earlier. After saving Input Module Setup for the plain-named plugged Test Stick, the module went into folder `modules\Test Stick (2)` (its `device.json` says name "Test Stick", id ...0005), and the card of the other stick named "Test Stick (2)" (id ...0004) then showed the same module counts ("1 button 1 axis", "Connected"). Expected: 03 S2, S6, S77 each twin has its own folder and counts; the folder name matches the device's shown name. Actual: folder named for the twin of a different stick. Severity wrong result in a contrived sequence (a real re-plug keeps the id, so the sequence needs two same-name sticks and a changed id). Owner (unverified): the folder sync at scan (`core/src/device_aliases.rs`, device folder naming, 03 S131/S132).

F5 (cosmetic) The Device Library lists two same-named sticks as "Test Stick [7E570001]" and "Test Stick [7E570005]", showing id text. Expected: S151 id only as the last step; the sticks have distinct stored/connected names only because of the test fakes, so likely a disambiguation by design. Record for the lead to decide.

F6 (cosmetic) Input and Output Module Setup rows read "Axis 1", "Axis 2" ... while Health reads "X Axis", "Y Axis" for the same inputs. Expected: 02 S150 one table (X Axis, Y Axis, ...) for names the program shows; a module's own wording stays. Owner (unverified): `qml` module setup list or its Rust model naming axes by number.

Other observations (not failures): Home card menu "Open Device Bindings" is greyed for an unplugged stick that has bindings (not checked against spec). A stale status-bar text "The module file was not written." stayed on the main window after the refused save of an unplugged stick, through later unrelated actions (cosmetic, spec ref not checked). No ERROR lines were written. WARNING lines are only the test-mode and offline lines and the expected "Output blocked ... not claimed" lines. qt.log only "This plugin does not support raise()" (off-screen).

## Not testable

- A real stick moved by a person: held-button release and hat centring on unplug (02 S28) and axes staying put need real hardware events; only fakes available.
- Hot-plug timing (S25, 0.2 s debounce), the 10 s scan wait (S5), failed-scan error dialog (S7): no way to force them from `test.*`.
- vJoy left-out messages (S20-S22), vJoy driver in-use (03 S34), HidHide (02 S66-S83, S96-S98) and Reset Devices (S124-S137): need the real drivers; HidHide must not be changed.
- Keyboard and mouse hooks (S45-S53): test mode never installs them (S91).
- Input Tester launched by `tools.inputTester`: the command wrote `tester\expected.json` under my home but no tester process of mine appeared (only the installed program's tester, which has its own `--gremlin-dir`); I started the tester by hand with my own `--gremlin-dir` instead. Whether test mode suppresses the launch on purpose is unknown, so S110's "starts the tester" is not confirmed. The tester sees the real PC's devices, so my fake sticks showed "missing" (expected).
- Input Tester compare and tray behaviour on screen, Steam check (S108): the real window was not driven.
- Device Library and Device Pack move/copy flows, Calibration, Home layout drags: belong to other areas.
