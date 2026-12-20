# Control API gaps from program-map pages 01-05 (agent A-MAP1, 2026-12-19, planning only)

Compared against: the existing API (state, devices, log, commands, options.list, option.get/set, profile.load/save, run.start/stop, command.run, trace.on/off/status, window.list/open/read/click/type/press/key/set/drag/resize/close/screenshot, qt.log, and the test-mode test.answer_dialog / test.read_tray) and every command approved in PROPOSAL.md (plugins.*, program.exit/restart/version/paths, profile.state, undo, redo, profile.export/import, bindings.list/get, modes.list/switch, health.list, history.list/restore, search.query, library.list/apply, vjoy.read, outputs.recent, drivers.status, osc.send/recent, input.simulate, events.tail, wait.until, log.mark, api.batch, window.popups/errors/wait, input.inject, device.fake_add/remove, dialog.answer). Skipped as covered: anything the approved list or `option.*` already reaches (including Options switches such as Start with Windows, Device change behavior, Minimize to tray).

Spec refs use the page number and S number (for example 03 S99 = page 03-modules, statement S99). Section 4 refs are given as "01 s4" with the row topic.

R = read-only, W = writes (changes the profile, a module file, a setting or the PC). "TM" = refused outside test mode.

## Table

### A. Profile content (the big hole: bindings are readable but not editable)

| Proposed command | R/W | Why useful | Spec ref |
|---|---|---|---|
| actions.types | R | List the action types offered for an input kind (button, axis, hat, key) with their settings schema (field names, kinds, limits). Needed before any script or AI assistant can build a binding; also lets a test check "which actions are offered". | 05 S1-S10 (A. Which actions exist and are offered) |
| bindings.add {device, input, mode, action, settings} | W | Create a binding without driving the action pane by clicks; the one command that turns the API from "can read the profile" into "can build a test profile". One Undo step, refused while running. | 05 S35-S41 (draft/OK/Undo), 04 S68-S69 |
| bindings.set {id, settings, treat_as?} | W | Change one setting or "Treat as" on an existing binding (virtual button settings checked, the 04 S70 question answered by a `confirm` flag). | 04 S69-S70, 05 section C |
| bindings.remove {id} / bindings.reorder {device, input, mode, ids} | W | Delete and reorder (drag) bindings; shared actions stay shared (04 S71). | 04 S71, S76; 05 S75 |
| keyboard.keys / keyboard.add_key {key} / keyboard.remove_key {key} | R / W | The Keyboard page's list of added keys and the add / delete steps; keys are stored in the Keyboard module layout, so a script cannot press keys on the page. | 05 S72-S76, 03 S125 |
| modes.add / modes.rename / modes.delete / modes.set_parent {mode, ...} | W | Manage Modes edits (inheritance tree). Refused while a Run is going (04 D-04-NO-MODE-EDITS-RUNNING). Pairs with modes.list/switch. | 04 "Modes: the tree and Manage Modes" (S45 area), 02 S59 |
| profile.new | W | File > New Profile; the guard for unsaved changes needs an explicit `discard` flag. Without it a script cannot start from an empty profile. | 01 s4 (File > New, Ctrl+N), 04 "Profile file" |
| profile.recent | R | The Recent list (path, last use); lets a test load "the last profile" or verify auto-load adds to Recent. | 01 s4 (File > Recent), 04 S18 |
| profile.settings.get / profile.settings.set {key, value} | R / W | Startup Mode, Macro Default Delay (with "use the Options default"), vJoy Behavior, vJoy Initial Values. Today they are reachable only by `window.read`/`window.type` on object names (13 D-13-INITIAL-VALUES). A real call avoids the window and returns the 04 S66-S67 clamped values. | 04 S62-S67, S96-S98 |
| profile.diff | R | What differs between the open profile and the saved file (the "unsaved changes" detail behind the `*`). Useful for "did my edit change only what I meant". | 04 section Undo/History, 01 s4 (profileDirty timer) |
| scripts.list / scripts.add {file} / scripts.remove {name} / scripts.set_variable {name, var, value} / scripts.reload | R / W | User scripts: the instances, their variables, required-variable state and load errors (S87 retry). A script author can test their script through the API with run.start and input.simulate. | 04 S84-S91, S95, S99 |
| undo.list | R | The names of the Undo and Redo steps (50 steps, per device page). Approved undo/redo act blindly; this shows what they would undo. | 05 S35-S41 |

### B. Devices, modules, calibration, HidHide

| Proposed command | R/W | Why useful | Spec ref |
|---|---|---|---|
| devices.info {device?} | R | The Device Information rows in full: Name, Axes, Buttons, Hats, VID, PID, Joystick ID, Device ID, twin name, "left out" vJoy with the reason, "this program's Xbox pad". `devices` today lists devices only. Needed to assert S9, S11-S21 and to support a user ("why is my vJoy left out"). | 02 S1-S24, S94 |
| devices.rescan | W (re-reads devices, no PC change) | Force the 0.2 s debounced rescan and wait for it; tests hot-plug logic without waiting for Windows. In test mode combine with device.fake_add. | 02 S25-S27, S8 |
| input.read {device?, input?} | R | Live value of physical stick inputs (calibrated axis, raw, button, hat, toggled-on state) from the claimed feed, as Home, Device Bindings and the Input Viewer show them. Approved vjoy.read covers only vJoy outputs; nothing reads the input side. Core for "did the stick move reach the program". | 02 S37-S43, S41a, S207 |
| input.listen {kinds, timeout_s, mouse?} | R | Run the program's Listen once and return the control it heard (axis needs a big move, hat off centre, Esc hold cancels). Real hardware, or input.inject in test mode. Tests Listen rules and lets an assistant ask "press the button you want". | 02 S61-S65 |
| claims.list {device?} | R | Which controls the input module claims (the gate for every action), per device, with friendly names; Keyboard "all keys" case. The most common "why does nothing fire" answer. | 03 S-B (Claims and the input gate), 02 S43, S48; 03 S37-S44 |
| module.get {device} / module.list | R | Module file details: file, bound device id, kind (input/output), damaged state, claims, names, device image yes/no, offline flag. module.list also shows the damaged-file / Start Fresh cases. | 03 sections A, G, P, S44-S46, S150 |
| module.set {device, claims?, names?} / module.save {device} | W | Module Setup without clicking: tick claims, rename controls, save with read-back check (S48), keeping unsaved work rules (S49 uses `discard`). | 03 S41-S51, S123-S124 |
| module.import {device, file} / module.undo_import / module.delete_file {device} | W | The Module File dialog. Delete keeps the autosave in the Device Library; import keeps only matching controls and names the left-out ones. | 03 S54-S63 |
| calibration.get {device, axis?} | R | Stored low/centre/high and "Not saved" state per axis. | 03 S99-S114 |
| calibration.set {device, axis, low, centre, high} / calibration.save {device, axis?} / calibration.capture {device, axis, kind} | W | Set and save a curve (refused when low is not below high, S103), or run Calibrate Center / Extrema capture against a fake stick. Lets a test fix calibration instead of hand-turning an axis. | 03 S102-S108, 02 S37-S39 |
| devices.alias {device, name} / devices.delete {device} | W | Card alias and Delete Device (refused while running); lets tests reset a device's whole setup. | 03 sections H, J, K |
| device.image.set {device, file} / device.image.remove {device} | W | Add / remove the Device Image (input modules only), same file path as the card menu and Module Setup. Low priority, completes the module set. | 03 S52, S137 |
| hidhide.state | R | Installed, in use by another program, "Gremlin controls HidHide", enabled, mode (allow/block), program list, hidden devices with the "NOT hidden" check (S98), last write result. Home of the many S66-S77 questions and a support staple ("is my stick hidden?"). | 02 S66-S83, S96-S98 |
| hidhide.set {control?, enabled?, mode?, start_auto?} / hidhide.apps {add/remove path} / hidhide.hide {device, on} | W (TM for the real driver) | Change HidHide from a script; refused in test mode and off-screen runs (S80) except on the fake. Apps list works before the control switch is on (S68). | 02 S68-S76, S80 |
| devices.reset {devices[]} | W (elevated pnputil, TM and refused) | Reset Devices window action. Report only the result rows (S129). Recommend: test-mode fake only, real call never by API. | 02 S124-S137, S144 |
| xbox.pads | R | The program's own Xbox pads: count, ViGEm present, state (no claims, 03 Q). Complements drivers.status. | 03 section Q, 02 S2, S26 |

### C. Running, pausing, auto-load

| Proposed command | R/W | Why useful | Spec ref |
|---|---|---|---|
| run.pause / run.resume | W | Pause and Resume actions as a command (only "always execute" actions run while paused). Today only the Pause action itself can do it. | 02 S57, 04 S91 |
| run.restart | W | Stop then run, honouring the same path as Device change behavior Reload; avoids a race between two calls. | 02 S32, 01 s4 (Toolbar Run/Stop) |
| foreground.get | R | The foreground program the auto-loader sees (path, whether it could be read) and the profile that program would pick, including the "default profile" and the "waited for unsaved edits" state. | 02 S84-S90a, 01 s4 (Options > Profiles) |
| autoload.list / autoload.set {exe, profile} / autoload.remove {exe} | R / W | The auto-load table (program to profile) and the "when a program has no profile" choice; today only reachable as rows in an Options widget. | 02 S84-S90a, 01 s4 (auto-load remove) |
| autoload.simulate {exe_path} (TM) | W | Pretend a program got focus, to test auto-load without launching a game. | 02 S84-S89 |

### D. Trace, diagnostics, responsiveness

| Proposed command | R/W | Why useful | Spec ref |
|---|---|---|---|
| trace.read {after?, points?, limit?} | R | Read the Trace tab's lines (the last 5000) or from a marker, filtered by point (RAW, WIRING, OUTPUT, EVENT, HIDHIDE, OSC, TIMING, RESPONSE, OUT OF STEP, BLOCKED). trace.on/off/status exist, but a script cannot read the result without opening the file. This is the best single read-out for "where did the stick event go". | 01 S146-S151, S200, S205; 02 S95-S98 |
| trace.set {devices?, controls?, points?, osc?, axis_lines?, max_size_mb?, keep_on?} | W | Tick devices, controls and rows (Window, Timing, Response Times parts, OSC areas) and the two number options with their range checks, without clicking the Trace tab. | 01 S146, S148, S149, S205 |
| trace.clear {file?} | W | Clear View / Clear Trace File (the file clear is the destructive one: needs `confirm: true`). | 01 S149 |
| program.ping | R | Round trip through the main thread and the input thread: main-loop latency, input-thread heartbeat age, last freeze (5 s watchdog) and its stacks. Lets a test or assistant tell "program busy" from "API dead" without a screenshot; also what wait.until needs underneath. | 01 S112-S113, S205 |
| response.recent {after?} | R | The Response Times step list (window opens, profile load/save, Run start) when ticked; gives automated performance guards without parsing trace.log. | 01 S205 |
| logs.read {file, level?, find?, after?, limit?} | R | System, user, events, qt and trace log by file, level and find (the Live Log Reader's Debug tab). The existing `log` call is one stream; this adds the file choice, Show level, Find and traceback grouping, and reads the whole file for large logs (S107). | 01 S96-S111 |
| diagnostics.save {path} | W (writes one zip) | Save Diagnostics from the API (collects logs, trace.log, settings). Support: "give me your diagnostics" with no clicking. | 01 s4 (Help > Save Diagnostics), 01 S132 |
| status.read | R | The footer status line, "(unsaved changes)", the shared message line with its Undo (import result, save problem), and the title `*`. These are the read-outs the user actually sees after a command and are hard to read through window.read. | 01 S64, S142, s4 (showSaveResult, saveProblem) |

### E. Windows, tray, updates, help

| Proposed command | R/W | Why useful | Spec ref |
|---|---|---|---|
| tray.state | R | Tray icon present, tray menu items with checked/greyed state, window hidden to the tray, Minimize to tray on. `test.read_tray` exists only in test mode. | 01 S174-S179, s4 (Tray menu) |
| tray.action {Show/Hide, ScreenSaverMode, TurnDisplaysOff, Run, Stop, Exit} | W | The tray menu's own entries by name, ending in the same code (including the quit path with its unsaved-changes question). Needed to test tray-only paths (minimized to tray). | 01 s4 (Tray menu, tray left-click), S173 quit request |
| window.minimize / window.restore / window.focus / window.move {window, x, y} | W | `window.resize` exists but not these. Tests of the minimize-to-tray path (S207: live values stop while hidden), multi-monitor placement and "remembers its place". | 01 s4 (Minimize with Minimize to tray on), S207, S145 |
| options.show {page} | W | Open Options on a page by id, as a Help `show:optionpage/<id>` link does (including This profile pages). `window.open` opens the window but not the page. | 01 s4 (Options This profile; Help link Show me) |
| options.reset {key} / options.defaults {section} | W | The Options Reset buttons (stored default restored). Complements option.get/set; a test can return a profile of settings to defaults without knowing each default. | 01 s4 (Options switch / number / combo Select or Reset) |
| help.topics / help.get {topic} / help.search {text} | R | The built-in Help book: chapters, one chapter's text, search matches. Lets an AI assistant answer a support question from the program's own wording, and lets a test check every "[help: X]" tag in the spec resolves to a real topic. | 01 S-Help viewer (section "Help viewer"), s4 (Help F1, Help search) |
| help.link {link} | W (opens window) | Run a Help "Open >" / "Show me >" link and report whether it is greyed (`_helpLinkCheck`); finds broken Help links. | 01 s4 (Help link Open / Show me) |
| updates.status | R | Version, last check time, newer version found, skipped version, download state (idle / downloading / ready / failed), install kind (installed vs portable, S117). | 01 S114-S123 |
| updates.check {silent?} | W (one network call to GitHub) | Same as Help > Check for Updates; reports the found version. Refused in test mode. | 01 S114-S116, S122 |
| updates.skip {version} / updates.cancel | W | Skip This Version and Cancel the download (deletes partial file, S119). Real install (`updates.install`) stays deliberately NOT proposed: it quits the program and runs an installer. | 01 S116, S119, S117 |
| whatsnew.list / whatsnew.get {version} | R | Every shipped release-notes version with date, installed/latest tags, and the notes text; whether the after-update bar would show (S183, S204). | 01 S183, S203-S204 |
| screensaver.state / screensaver.set {on} / displays.off | R / W | Tray's Screen Saver Mode toggle and "Turn displays off now" as commands (defined in page 12, reached from page 01's tray). Real display power is a PC action, so displays.off is TM / confirm only. | 01 s4 (tray menu), 12 (page 12) |

## Most valuable 10 (in order)

1. **bindings.add / bindings.set / bindings.remove with actions.types** (plus bindings.reorder). Reading bindings is approved; without writing, no script, tester or AI can build the profile a test needs, and every end-to-end test still hand-clicks the action pane. Biggest single gain.
2. **trace.read** (with trace.set). Tracing can be switched on but its lines cannot be read; RAW / WIRING / OUTPUT lines are the answer to "did the stick event reach vJoy and why not". Pairs with input.simulate and outputs.recent.
3. **input.read** (live value of physical sticks, buttons, hats, toggled state). The input half of vjoy.read; makes "press a button, check the program saw it" testable and supports "is my stick moving" calls.
4. **claims.list and module.get / module.set**. "Nothing fires" is almost always a claim problem (03 B, 02 S43, S48); read-out plus a way to set claims removes a click-heavy setup step from every test.
5. **program.ping** and **status.read**. A cheap way to tell a frozen program from a quiet one, and to read what the user sees after an action (save problem, unsaved mark, message line). Both help every other command's tests and support sessions.
6. **hidhide.state** (read first; hidhide.set only on the fake in test mode). The most common support question ("is my stick hidden, is HidHide on") needs a read-out that also shows the NOT hidden check.
7. **devices.info and devices.rescan**. Full Device Information (twins, left-out vJoy with reasons, Xbox pads) is the other top support question and is needed to test hot-plug debounce with device.fake_add.
8. **profile.settings.get / set and scripts.* ** . Closes the object-name workaround for Initial Values, Startup Mode and macro delay, and gives script authors a test loop (add script, set variable, run.start, input.simulate).
9. **calibration.get / set / save**. Calibration is applied before every action (02 S37) and is a frequent cause of "wrong value"; a fake stick plus set/save lets tests pin the curve instead of turning an axis by hand.
10. **help.get / help.search and updates.status** (with whatsnew.get). Gives an AI assistant the program's own documented wording for support answers, lets a guard test check every `[help: X]` spec tag, and shows the version/update state in one read. All read-only and low risk.

Runners-up: run.pause/resume/restart, autoload.list + foreground.get, tray.state + tray.action, modes.add/rename/delete, diagnostics.save, window.minimize/restore.

Safety notes: every writing command keeps the approved rules (needs "Allow control from other programs", no silent overwrite of unsaved work, Undo kept); anything touching the real PC (hidhide.set, devices.reset, updates.check, displays.off, trace.clear on the file) is refused in test mode or needs `confirm: true`; updates.install and a real driver install are deliberately left out.
