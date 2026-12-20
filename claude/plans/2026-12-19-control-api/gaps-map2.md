# Control API gaps from program-map pages 06-10, 12-15 (A-MAP2, 2026-12-19, analysis only)

Method. Existing methods confirmed in code (`native/crates/ctl/src/cli.rs`, `native/crates/app/src/shell`): state, devices, log, commands, options.list, option.get/set, profile.load/save, run.start/stop, command.run, trace.on/off/status (and trace.log), window.list/open/read/click/type/press/key/set/drag/resize/close/screenshot. Approved list = PROPOSAL.md (plugins.*, program.*, profile.state/undo/redo/export/import, bindings.list/get, modes.list/switch, health.list, history.list/restore, search.query, library.list/apply, vjoy.read, outputs.recent, drivers.status, osc.send/recent, input.simulate, events.tail, wait.until, log.mark, api.batch, window.popups/errors/wait, input.inject, device.fake_add/remove, dialog.answer). Page 13 section 8 also names a test-mode family (`test.reset`, `test.send_input`, `test.plug/unplug`, `test.step_clock`, `test.read_outputs`, `test.set_driver`, `test.set_windows`, `test.set_scans`, `test.read_tray`, `test.osc_loopback`, `test.answer_dialog`, `test.clipboard`, `test.fire_timers`); the approved `input.inject`, `device.fake_*`, `dialog.answer` overlap it, so I did not propose more test.* commands. Page 11 does not exist. Pages 01-05 were not scanned except where a spec line from 02/03/05 is cited as the owner of a thing the listed pages point at (those refs are marked "via"). Page 14 only for threads/watchdog.

Effort note: no timing data for building any of these; sizes below are relative only (S small, M medium, L large).

R = read-only, W = writes. "T" = also fine in test mode only / refuse outside (for real-world side effects).

| # | Proposed command | R/W | Why useful | Spec ref | Size |
|---|---|---|---|---|---|
| **Run and outputs (06)** | | | | | |
| 1 | `run.pause`, `run.resume` | W | Pause is a flag the dispatch reads and drops all events (S36); testers need to drive it without a Pause action bound. Pairs with `state` showing Paused. | 06 S2, S36, entry "Pause / Resume" | S |
| 2 | `run.status` | R | Run number, running mode, paused, uptime, last "Run start took N ms: step X ms" marks (`_Marks`), last Stop stage results. Gives tests and support the start-up timing breakdown without reading the log. | 06 section 4 (`SLOW_RUN_MS`, `run_scope`), S1-S8 | S |
| 3 | `outputs.held` | R | Everything currently held down: keys, mouse buttons, vJoy/Xbox buttons, Map to Mouse motion. Finds stuck outputs; proves "quit leaves nothing held". | 06 S17, S21, S87 | M |
| 4 | `outputs.release_all` | W | Panic button: release every held key/button at rest (what Stop does), without stopping the Run. Support fix for a stuck key. | 06 S17, S21 | S |
| 5 | `vjoy.devices` | R | Per vJoy device: claimed by which output module, free/busy/off, axes/buttons/hats counts, keep-alive on/off. `drivers.status` says the driver is there; this says which devices the program holds. | 06 S47, S106 (`open_claimed_vjoy`), keep-alive entry | S |
| 6 | `xbox.pads` | R | Pad count, which slots are plugged, user index of each, driver line. Xbox pads are unreadable via `vjoy.read`. | 06 D-XBOX-PADS, 03 S139-S141, `output.xbox_state` | S |
| 7 | `xbox.read` | R | Live state of one Xbox pad (buttons, sticks, triggers) as the output layer last wrote it, for testing Map to Xbox. | 06 `output.xbox_state`, Xbox Output View | S |
| 8 | `xbox.set_count` | W | Xbox Setup's pad count (plugs/unplugs virtual pads). Needed to prepare a test machine. Refused while running; T. | 06 `XboxSetupModel.apply`, `output.set_xbox_pad_count` | S |
| 9 | `logical.list`, `logical.read` | R | Logical Device rows (type, number, system and user names, group) and their current values. Logical Device is an output and a source for other bindings; today nothing reads it. | 06 section 4 (Logical page), S13 | S |
| 10 | `logical.add`, `logical.rename`, `logical.delete`, `logical.group` | W | Build a Logical Device layout (add up to 180 buttons/axes/hats, names, groups). Same owner as the Logical page, one Undo step each; refused while running. | 06 Logical page entries (`create_many`, `set_user_label`, `delete_parents`, `ensure_group`) | M |
| 11 | `logical.set` | W | Write a Logical Device value as if an action did (while running). Tests rules that read a Logical control. | 06 `LogicalDevice[...].update` + emit | S |
| 12 | `inputs.read` | R | Live value of a physical control (axis, button, hat, key state incl. "Toggled on") after calibration. `vjoy.read` only sees outputs; this is the input half of every "does it map?" test. | 02 S41a, 06 `live_input`/`pair_live` | M |
| 13 | `profile.new`, `profile.save_as`, `profile.close` | W | Profile life cycle beyond load/save: New Profile and Save As (History records the new file, S7). | 06 S15, 08 S7 | S |
| 14 | `profiles.list` | R | Profiles in the profiles folder (name, path, modified, last run mode). Needed before `profile.load`. | 06 section 4 (open/load), 01 folders | S |
| 15 | `profile.settings.get`, `profile.settings.set` | R / W | Startup Mode, Macro Default Delay, vJoy Initial Values, axis re-send options: the Profile Settings that decide how a Run starts. | 06 S5-S9 | S |
| 16 | `autoload.status`, `autoload.match` | R | Foreground process, which auto-load rule matches, whether "Keep running" applies; `autoload.match(exe)` says what would load without needing that program in front. | 06 section 4 ("Auto-load") | S |
| 17 | `scripts.check` | R | Try-load every script of the profile and return the S12 error text ("Script 'trim.py' couldn't load: ...") without a Run. | 06 S10, S12 | S |
| 18 | `macros.list`, `macro.play`, `macro.cancel` | R / W | List macros in the open profile; play one (while running) and cancel; tests macro steps, delays and release order without a button. | 06 S19-S21, 05 macro editor (via) | M |
| 19 | `timers.list` | R | Live run timers: Tempo / Double Tap / Smart Toggle timeouts, `@periodic` scripts, vJoy keep-alive, pulses pending. Diagnoses "button never released". | 06 section 4 / 6 (`run_scope.timer`, `PeriodicRegistry`, `flush_pulses`) | M |
| **Trace and performance (01/06/14)** | | | | | |
| 20 | `trace.controls` (list, tick, untick) | R / W | Per-element tracing (the program's chosen way, not widening Live): list ticked controls, tick one by device/control. `trace.on` alone traces nothing specific. | 06 section 4 ("Tracing turned on", S86), 01 S146-S147 | S |
| 21 | `trace.lines` (since a cursor, with category filter) | R | Read INPUT/OUTPUT/BLOCKED/EVENT lines as data with timestamps. Overlaps `events.tail` only if that carries trace lines; confirm before building. | 06 `trace_watch`, 01 S185 | S |
| 22 | `perf.response` | R | Input-to-output latency: for the last N events or for a `input.simulate` call, time from event received to value written (min/median/max). Needed for "response times" claims and regressions. | 06 `write_vjoy`, 14 R-INPUT heartbeat | M |
| 23 | `threads.list` | R | Program threads by name (input thread, script timers, SSM, plugin workers, watchdog): alive, last beat, queue depth. For hang hunts; matches the hang tool's view. | 14 R-INPUT (`input_thread`), WATCHDOG (01 S112-S113) | M |
| 24 | `watchdog.status` | R | Whether Log When Not Responding is on, last stall time and stack report path. | 14 WATCHDOG, 01 S112-S113 | S |
| **Screen Saver Mode (12)** | | | | | |
| 25 | `ssm.status` | R | The S9 status table as data: Listener, idle time, "last reset by", Hold reason (full-screen program, controller in use, awake requests), next action times, `last_away` (devices off/back). Core of any SSM test. | 12 S9, S18, S19, S7, S7b, S15 | S |
| 26 | `ssm.settings.get`, `ssm.settings.set` | R / W | The switches and waits: Screen saver / Power off displays timers, hold options, movement %, controller hold minutes. (Only needed if `options.list` does not already expose them; check.) | 12 S2, S4-S7b | S |
| 27 | `ssm.test`, `ssm.test_cancel` | W (T) | "Test now": start the 5 s test and cancel it. Tray "Turn displays off now" does real display power-off, so T. | 12 SSM2 start_test/cancel_test, entry "Test now" | S |
| 28 | `ssm.devices.list`, `ssm.device.set` | R / W | Devices in Screen Saver Mode: Automatic / Manual choice, Remove, last scan result. | 12 S12, S27, S35 | S |
| 29 | `ssm.awake.list`, `ssm.awake.ignore` | R / W | "What keeps the PC awake": Programs and System lists, and the Ignore switches (R needs the admin shield for System). | 12 S13, S14, S17 | S |
| 30 | `ssm.wake.list`, `ssm.wake.tick` | R / W | Wake PC tab devices and which are ticked. | 12 S28-S33 | S |
| 31 | `ssm.idle_reset` | W (T) | Reset the idle clock as a counted key/mouse event would, so a test can walk timers with `test.step_clock` without real input. | 12 S3 | S |
| **Device Mapping Editor (07)** | | | | | |
| 32 | `dme.state` | R | Which device, view-only or editing, dirty, recovery copy waiting, plane (foreground/background), selection. | 07 section 4 (open, Edit Mapping, Save, Cancel) | S |
| 33 | `dme.edit`, `dme.save`, `dme.cancel` | W | Enter Edit Mapping, Save, Cancel (the same gates as the menu: refused while running; Save writes the map and History entry). Window clicks work but are fragile. | 07 `enterEdit`, `saveEdit`, `cancelEdit` | M |
| 34 | `dme.items` | R | Chips, shapes and pictures of the map (id, kind, label, mapped control, plane, locked/hidden). Read-out for tests and for AI checks of a layout. | 07 `rig_layers`, `rig_selection`, Layers panel | M |
| 35 | `dme.export` | W | Print & Export area to PDF / PNG / JPG at a scale, to a path. | 07 `exportTo`, `RigRenderer.exportFactor` | M |
| 36 | `dme.templates.list`, `dme.templates.apply`, `dme.templates.save`, `dme.templates.export`, `dme.templates.import` | R / W | Layout templates by name; apply to a device, save from a device, and move them between PCs. | 07 `saveTemplateAs`, `templateNodes`, Manage Templates | M |
| 37 | `dme.layout.copy` | W | Copy Device Map from Device (mirror, with background) between sticks. | 07 `copyLayoutFrom`, S76 | S |
| 38 | `dme.recovery.list`, `dme.recovery.restore`, `dme.recovery.drop` | R / W | Crash-recovery copies of an edit; test the recovery path without killing the program. | 07 `offerRecovery`, `restoreRecovery`, `clearRecovery` | S |
| **History, device packs, auto mapping (08)** | | | | | |
| 39 | `history.detail` | R | One entry's text: what changed in words, before/after file text, files and pictures involved, restore targets. `history.list` only lists. | 08 S1-S12, `HistoryModel.detail`/`describe` | S |
| 40 | `history.stats`, `history.clear` | R / W | Count, size on disk, days and size limits; Clear History (asks first, destructive: T or explicit confirm flag). | 08 S12b (Clear History), S18 | S |
| 41 | `device.export` | W | Export a device to a `.gmap` pack (setup, sounds, pictures); `peek` returns the size first. Distinct from `profile.export`. | 08 S49a, `exportPackAsync`, `peekPackDeviceById` | M |
| 42 | `device.import.preview` | R | Plan of an import from a `.gmap`: counts, left out, moves, drivers, what Replace would overwrite, warnings (S64, S137, S139). Safe to call before the write. | 08 `previewPackImport`, `preview_import`, S45a | M |
| 43 | `device.import`, `device.import_undo` | W | Import as new device or onto an existing one (pieces, Replace / Link…) and Restore Import. Refused while running. | 08 `importPack`, `import_as_new`, `undoImport`, S118 | M |
| 44 | `automap.preview`, `automap.create` | R / W | Auto Mapping Tool: list the 1:1 actions it would create (with Overwrite on/off) and create them. Returns the "no profile open" message instead of failing. | 08 `Tools.createMappings` (AUD-BMH-06), Auto Mapping entries | S |
| 45 | `device.rename`, `device.reset_name`, `device.delete` | W | Home card / Library rename (F2), Reset Name, Delete Device and Delete File (the "stick deleted" autosave). Deletion is T or needs the app's own confirmation. | 10 S7, S67, S68; 08 S12, `hardware_profile.delete_device` | S |
| **Device Library (10)** | | | | | |
| 46 | `library.save` | W | Save Configuration to Library (name, description) for one stick. `library.apply` is approved; its counterpart is missing, so a script cannot create what it applies. | 10 S72, S73, card menu "Save Configuration to Library…" | S |
| 47 | `library.copy.preview`, `library.copy`, `library.swap`, `library.vjoy_output` | R / W | Copy to Another Stick, Swap with Another Stick, Change vJoy Output; the preview is the "Before you copy" plan (programs with Link…, keys, addresses, sounds, modes). Refused while running (S71). | 10 S69, S70, S71, S6a; `library_copy`, `library_swap` | L |
| 48 | `library.rename`, `library.remove`, `library.restore_deleted`, `library.autosaves` | R / W | Rename/describe devices and configurations, Remove from Library, bring back Deleted devices, list autosaves. | 10 S7, S9, S67-S73 | M |
| **OSC, sound, speech (09)** | | | | | |
| 49 | `osc.status` | R | Listening (host, port), last bind error and the program holding the port, enabled, auto-release, sender allow-list, blocked senders count. | 09 S1-S9, S18, batch 3 allow-list | S |
| 50 | `osc.inputs.list`, `osc.inputs.add`, `osc.inputs.remove`, `osc.inputs.import` | R / W | OSC inputs (address, mode, settings, number). Add one without Listen, import a list or a TouchOSC layout. | 09 S10, S12, S14-S16, batch 3 import | M |
| 51 | `osc.targets.list`, `osc.targets.set` | R / W | Targets list (Default 127.0.0.1:8000 first) used by Send OSC and Feedback. `osc.send` is approved but needs the target names. | 09 S9, S96 | S |
| 52 | `osc.listen` | W | Single capture of the next message (what Add Inputs > Listen does), returning address and values with a timeout. | 09 S17, S18, `listen_once` | S |
| 53 | `osc.companion_check` | R | Check Companion setup (reads only): result lines. | 09 `OscCompanionCheck`, S144 | S |
| 54 | `osc.feedback.state`, `osc.feedback.resend` | R / W | Feedback rows and their current sent values; force a full resend (what the sync address does). | 09 S155, `osc_feedback.resend_all` | S |
| 55 | `audio.status`, `sound.play`, `tts.speak`, `tts.voices` | R / W | Is the playback thread and TTS engine up, play a file at a volume, speak text with mode/voice, list voices. Lets a script prove Play Sound and Text to Speech actions. | 09 Sound and speech entries, Voice Settings | M |
| **Drivers, HidHide, modules (06/02/03 via)** | | | | | |
| 56 | `hidhide.list`, `hidhide.set` | R / W (T) | Hidden devices and whitelisted programs; set by device. Setting changes the real driver, so T. | 06 Drivers window (S185-S188), 08 S15 (HidHide choices recorded), 02 (via) | M |
| 57 | `drivers.check`, `drivers.install` | R / W (T) | Run the driver check (Xbox/ViGEm, vJoy, HidHide) with the fix the window would offer; install/update steps ("Finish update", pending.json). Install is admin work: T and never silent. | 06 S185-S188 | M |
| 58 | `modules.list`, `module.get`, `module.set` | R / W | Module Setup of an input module: claimed or not, per-device options. The claim decides whether hardware events reach the bindings. | 03 (via), 06 "A claimed hardware event" | M |
| 59 | `calibration.get`, `calibration.set`, `calibration.reset` | R / W | Per-axis calibration of a device (centre, range, inversion). Needed to explain odd input values. | 03 / 08 (via: `CalibrationModuleModel`) | M |
| **Bindings and profile content (04/05 via; approved list only reads)** | | | | | |
| 60 | `bindings.add`, `bindings.set`, `bindings.remove`, `bindings.move` | W | The write half of `bindings.list/get`: add an action to a control in a mode, change its settings (including Response Curve points, deadzones, sensitivity curves, Tempo times), remove, reorder. One Undo step; refused while running; same owner as the editors. This is what makes the API useful for building profiles, not just reading. Plugins already have `addBindings`; this is the general form. | 05 (via: S50, S163, S164 response curve), 06 S13, 15 S9 | L |
| 61 | `curve.eval` | R | Evaluate a binding's Response Curve (or deadzone) at given input values and return outputs; checks curve shapes without a stick. | 05 S50, S163, S164 (via) | S |
| 62 | `modes.add`, `modes.rename`, `modes.delete`, `modes.set_parent` | W | Mode tree editing (modes.list/switch are approved; creating modes is not). Mode rename/delete close open panes with a notice. | 04 (via), 06 S5, signals `modeRenamed`/`modeDeleted` | S |
| **Support and discovery** | | | | | |
| 63 | `options.changed` | R | Only options that differ from defaults, with names as Options shows them. Smaller than `options.list` for a bug report. | 08 S15 (which settings count), 01 options (via) | S |
| 64 | `options.reset` | W (T) | Reset one option or all to defaults (test setup). | 01 options (via) | S |
| 65 | `support.bundle` | W | Write one zip with version, options (changed), devices, drivers, health, recent log, trace, thread/watchdog status, run timings; secrets and paths of the user's profiles left out. For a user report or an AI session. | 06 S2 status, 13 log/version.json, 14 WATCHDOG | M |
| 66 | `help.topics`, `help.read` | R | Help chapters as text (the built-in Help the glossary follows), so an assistant answers from the program's own words. | 01 Help (via), `DialogHelp.qml` chapter ids | S |
| 67 | `cards.list` | R | Home cards with their status lines (OSC card line, Xbox pads, vJoy, Screen Saver Mode) as text; the window reads can do it but are slow and layout-bound. | 09 D-09-OSC-CARD-LINE, 06 Home cards | S |
| 68 | `health.fix` | W | Apply the offered fix of one `health.list` row (e.g. Link… a program, relink a device). | 08 import "Link…", 10 S69 | M |

## Already covered (not listed above)

Run start/stop, profile load/save, mode switch, Pause via `command.run` (but see 1), health list, history list/restore, search, library apply, vJoy read, outputs.recent, drivers.status, osc.send/recent, input simulate/inject, fake devices, dialog answer, events/wait/batch, window.popups/errors/wait, all plugins.*. Test-mode set (`test.*`, page 13) covers clock stepping, clipboard, plug/unplug, tray read, driver and scan fakes.

## Most valuable 10

1. `bindings.add / set / remove / move` (#60). The approved list can read bindings but not write them; every "build a profile", "test a curve or macro" or "fix this setup" job from a script or an AI assistant stops here. Biggest, so build behind the existing editors' owner.
2. `inputs.read` (#12). Without the physical side, `input.simulate` and `vjoy.read` only prove half a path; also explains calibration and wiring complaints.
3. `ssm.status` + `ssm.settings` + `ssm.test` (#25-27). Screen Saver Mode is all timers and holds; the status table (S9) as data lets a tester drive it with `test.step_clock` and assert Hold reasons. Real power-off only in test mode.
4. `device.export / import.preview / import` (#41-43). Device packs carry the setup between PCs and have a rich plan with warnings (S45a, S64, S118); a preview-then-apply API is a safe pair for assistants.
5. `library.save` and `library.copy / swap` with preview (#46-47). The Library is the main backup/copy path; `library.apply` alone cannot create what it applies.
6. `run.pause/resume` + `run.status` (#1-2). Pause is a core runtime state with no direct control; run status with start-step timings gives the "response times / why slow" readout.
7. `outputs.held` + `outputs.release_all` (#3-4). Stuck keys are the most common support symptom, and the spec promises nothing is held after Stop or quit (S17, S21): a read-out makes that testable.
8. `trace.controls` + `trace.lines` (#20-21) and `perf.response` (#22). Per-element tracing is the program's chosen debug style; response-time numbers are not available anywhere today.
9. `logical.list / read / set / add` (#9-11). The Logical Device is an output and an input for other rules, and has no read-out at all; also Xbox `xbox.pads / read` (#6-7) for the same reason.
10. `support.bundle` (#65) with `options.changed` (#63) and `threads.list` / `watchdog.status` (#23-24). One call gives a user, tester or assistant the whole state for a bug report and for hang hunts.

Close runners-up: `osc.status / inputs / listen` (#49-52), `dme.state / save / export` (#32-35), `scripts.check` (#17), `autoload.match` (#16), `history.detail` (#39).

## Cautions

- Anything marked T touches the real machine (display power, HidHide, driver install, Xbox pads, Delete Device, Clear History): refuse outside test mode or require the same question the window asks.
- All writes keep Undo/History, refuse while running where the window refuses, and never overwrite unsaved work silently (the PROPOSAL.md safety line).
- Pages 01-05 were not scanned; #12, #58-62, #63-66 rest on references from the listed pages and need a spec check against 01-05 before they are added to the batch. #21 may duplicate `events.tail`; #26 may duplicate `option.get/set`.
