# Control API additions: proposal (2026-12-19 evening, planning only)

Approved: all commands below, as the next batch after gripe list 2 is tested and installed (user: "add all of them, next batch"). User: "we should add more api commands as well", "lets add these as well as primary program commands", "what about program exit? we have been needing that one", "give this more thoughts and lets add more api commands ... what else can help you?". Nothing built yet.

Existing control API (for reference): state, devices, log, commands, options.list, option.get/set, profile.load/save, run.start/stop, command.run, trace.on/off/status, window.list/open/read/click/type/press/key/set/drag/resize/close/screenshot.

## Plugins (approved by the user: "ok, lets add these")
plugins.list, plugins.enable / plugins.disable, plugins.call, plugins.notices / plugins.dismiss, plugins.snapshots, plugins.events. Safety: enabled plugins only, same worker and time limit; plans that write files still need the plugin window's own confirmation.

## Main program (approved 2026-12-19: "add all of them, next batch")
- Program: program.exit (stop the profile, save or report unsaved changes, close the Device Helper), program.restart, program.version (version, commit, build time), program.paths.
- Profile: profile.state (file, unsaved changes, mode), undo, redo, profile.export, profile.import.
- Bindings: bindings.list, bindings.get. Modes: modes.list, modes.switch. Health: health.list. History: history.list, history.restore. Search: search.query. Library: library.list, library.apply.
- Live values: vjoy.read, outputs.recent (last keys and vJoy values sent).
- Drivers: drivers.status (vJoy, ViGEm, HidHide). OSC: osc.send, osc.recent.
- Test input: input.simulate (a fake button or axis press through the bindings, no hardware).
- Scripts and tests: events.tail, wait.until, log.mark, api.batch.
- Windows: window.popups, window.errors (QML warnings and errors), window.wait.
- Test mode only: input.inject (a fake heard control for the listener), device.fake_add / device.fake_remove, dialog.answer.
Safety: all need "Allow control from other programs"; changes keep Undo and never overwrite unsaved work silently; the test-mode commands are refused outside test mode.

## Correction after the analysis (2026-12-19)
The spec (page 13) already has a test-mode family: test.answer_dialog, test.clipboard, test.fire_timers, test.osc_loopback, test.plug, test.plug_keyboard, test.unplug, test.read_outputs, test.read_tray, test.reset, test.send_input, test.set_driver, test.set_scans, test.set_windows, test.step_clock. So the approved input.inject, device.fake_add/remove, dialog.answer and the test half of outputs.recent are served by test.send_input, test.plug/unplug, test.answer_dialog and test.read_outputs (extended where needed), not new names.

## Analysis: further gaps (gaps-map1.md, gaps-map2.md, gaps-tests.md): ALL approved 2026-12-19 (user: "add everything, approved plus tier 1 and tier 2"); built after gripe list 2, likely in two batches (Tier 1 with the approved list first, then Tier 2)
Tier 1 (the analysis's top items across all three):
- Bindings write side: bindings.add / set / remove / move, actions.types (what action kinds exist and their fields).
- Live inputs: inputs.read (a device's current axis, button, hat values).
- Waiting and state: wait.idle, a `wait: true` flag on commands, test.snapshot / test.restore (state between tests), test.clock.set / advance (wall clock in test mode).
- Direct reads instead of files: settings.get, settings.flush, profile.get, library.get, modules.get.
- Menus and errors: menu.read, errors.list, log.since, window.close_all, window.find, window.scroll, element screenshots (window.screenshot with `item`), animations off in test mode.
- Run: run.status, run.pause / resume; outputs.held, outputs.release_all.
Tier 2:
- Trace and performance: trace.read / set, trace.controls, perf.response, threads.list, program.ping.
- Modules and claims: claims.list, module.get / set, calibration.get / set / save, hidhide.state, devices.info / rescan.
- Screen Saver Mode: ssm.status, ssm.test (test mode).
- Device packs and Library: device.export, device.import (preview, then import), library.save / copy / swap.
- Logical Device and Xbox: logical.read, xbox.pads / read.
- Profile parts: profile.settings, scripts.list / set, modes.add / rename / remove.
- Support: support.bundle (log, settings, versions zipped for a bug report), options.changed.
- Help: help.get / search, updates.status, whatsnew.
Safety stays as above; anything that touches the real PC (HidHide changes, device resets, displays off, driver install, Xbox pads, deletes) is test-mode-only or needs a confirm flag; no updates.install.

## Answers for batch 1 (user 2026-12-19: "all as recommended except: 2b")
1a waits don't block other calls; 2b plugins.enable is allowed with an explicit `confirm: true` flag; 3a input.simulate allowed in normal mode while a profile runs, never touching hardware; 4a outputs.recent in normal mode, off until first asked, a short ring; 5a reuse existing names (state for run status, test.step_clock for clock advance, the program's log call for errors) and add only new ones; 6a program.restart refused in test mode; 7a undo/redo take a scope plus an API undo list for the API's own binding changes and undo.list; 8a profile.export copies to a file without changing the open profile, profile.import merges another profile's bindings into the open one with Undo; 9a confirm: true for library.apply and outputs.release_all, osc.send test-mode only in batch 1, history.restore refuses entries that touch the "Allow control" switch.

## Answers for batch 2 (user 2026-12-19: "all as recommended")
1a device import / Library copy and swap: preview unless confirm: true; copy/swap refused while running. 2a scripts.set add and remove need confirm: true. 3a device.export refused ("busy") while the Export Device window is open. 4a modes.remove needs confirm: true when the mode has bindings. 5a no HidHide change call; hidhide.state read only. 6a close the back doors: option.set on HidHide's saved setup and command.run of "Turn displays off now" are refused through the API outside test mode. 7a ssm.test test mode only. 8a calibration.set stages, calibration.save writes (one History entry), set {save: true} does both. 9a perf.response reads Response Times as data; new perf.latency measures press-to-output delay with input.simulate and the outputs ring. 10a support.bundle: no profile unless include_profile with confirm: true; written to <data>/diagnostics, never over an existing file. 11a config Entry keeps its default (options.changed; enables a later reset). 12a Help copied out once as data and cached. 13a trace.set writes no History (log only). 14a threads.list shows the input and window threads' beats now.

## Answers 2026-12-19 20:55 (user: "all as recommended, install when finished, ensure all living doucments are updated when finsihed.")
1a Plugins window default size fits everything (no scroll). 2a program.exit saves the main window position and answers busy when any window has unsaved edits, unless discard: true. 3a Qt popup/scroll-bar animations off in test mode only. 4a keep C10's three guards (bindings.set treat_as confirm; window.close_all test mode only; history.restore outside_ok/discard). 5a plugin notices are not counted in Health's red number. 6a install as soon as everything passes, even overnight (backup, close Gremlin, silent install, start via Explorer, written report). 7a wait.until as built; spec S63 matches the code; gremlin-ctl keeps only `wait until state`.
