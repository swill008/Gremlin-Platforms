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
