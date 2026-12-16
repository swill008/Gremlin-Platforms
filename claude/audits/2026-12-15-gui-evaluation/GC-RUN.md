# GC-RUN: actions at Run (05 groups I, K, L) and runtime outputs (06 section 8)

Agent GC-RUN. Program: released 2.0.2, off-screen test copy, own user folder `E:\GuiCheck\GC-RUN\home`.
Start 08:13, end 08:35 (machine clock).
Method: own profile builder (`E:\GuiCheck\GC-RUN\pb.py`) and the sample profiles in `test/behaviour/profiles`, driven with
`run start`, `test.send_input`, `test.step_clock`, `test.read_outputs`, plus the real screen (toolbar clicks, Manage Modes,
vJoy Viewer, Xbox Output View, dialogs). Screenshots are in `E:\GuiCheck\GC-RUN\shots\`.

## 1. Counts

Counted per statement group in the coverage table (section 3): PASS 52, FAIL 5, NOT TESTABLE 21, NOT REACHED 33.

FAIL: 05 S94 (Load Profile over unsaved changes), 06 S12 (script import message), 06 S36 / 05 S95 (Pause leaves outputs),
06 S190 (start/stop line not at the default log level), 06 S3 partly (tray tooltip, not proven, counted as NOT TESTABLE below).

## 2. Gripes, worst first

### GC-RUN-1 (Bug, high) Load Profile action silently throws away unsaved edits
- Screen: Run, Load Profile action (button press while running).
- What a user sees: they added a mode (any unsaved edit; the title shows `* name` and the status bar says "Running (unsaved
  changes)"), pressed Run, and a Load Profile button fires. The other profile loads and runs at once. The `*` and all edits are
  gone. No dialog, no notice, no log line. Spec 05 S94 says it should not load over unsaved changes, and should say why.
- Steps (repeated twice): profile with button 2 = Load Profile (to a valid file). While stopped, Manage Modes > Add Mode > OK
  (state `unsaved: yes`). Click Run. Press stick button 2. State becomes `profile_name: <other>`, `unsaved: False`.
- Expected: 05 S94, 06 S16. (The auto-load path has the check: `native/crates/ui/src/main_window/backend.rs:648-663`; the
  Load Profile path `Backend::run_profile`, `backend.rs:1231`, calls `load_profile_file` with no check.)
- Same cause makes a failed load (GC-RUN-2) re-read the old profile from its file, so unsaved edits are lost there too
  (`backend.rs:1107-1125`, "put back what was open, read again from its file").
- Screenshot: `E:\GuiCheck\GC-RUN\shots\loadunsaved.png` (after the load: title `b_prof.xml`, no star).
- Certainty: reproduced twice; not a test artefact (the hand-off goes to the same main-window call as normal mode).
- Fix: run the same unsaved-changes check as auto-load before `run_profile`, keep running, and say why once.

### GC-RUN-2 (Awkward, medium) Load Profile to an unreadable file stops the Run and leaves it stopped
- Screen: Error dialog after a Load Profile action.
- What a user sees: a modal "Error: Could not load the profile ...\bad.xml." over the game window with the reason
  ("unclosed token: line 1, column 9") and "The profile you had open (...) is open again." The status bar then says
  "Stopped": the profile is back but not running, and the text does not say so. The input stops working until the user clicks
  Run. For a file that does not exist the Run keeps going (inconsistent).
- Steps: button = Load Profile to an XML file that is not valid XML; run; press it. `state` shows `run: stopped`.
- Expected: 06 S16 ("Stop, load and Run again"); a failed load should leave the old profile running, or the message should
  say it is stopped.
- Screenshot: `shots\loadfail.png`. Certainty: reproduced twice.
- Fix: after a failed load, restart the previous profile's Run if it was running, or add "It is not running" to the text.

### GC-RUN-3 (Bug, medium) Pause leaves outputs stuck, and timers still fire while paused
- Screen: none (vJoy output).
- What a user sees: hold a stick button that maps to a vJoy button; press a Pause button; let go of the first button. The vJoy
  button stays pressed after the release and after Resume until the user presses and releases that button again. A Tempo set
  to "on press" whose long action comes due while paused fires it (vJoy button 4 pressed while paused) and both vJoy buttons stay
  down after release too.
- Steps (repeated twice): profile button 20 = vJoy 20, button 7 = Pause, button 8 = Resume. Press 20, press/release 7, release
  20: `test.read_outputs` buttons still `[20]`; press/release 8: still `[20]`. Tempo (press mode, 0.5 s): press button, Pause, step
  clock 700 ms: vJoy shows both the short and the long output; release: both stay `[3, 4]` after Resume.
- Expected: 06 S36 / 05 S95 say Pause runs nothing; the release is part of what is skipped, so by the letter this is "as built",
  but a held output that never lets go is a wrong output. A timer firing while paused does contradict S36.
- Certainty: reproduced twice; spec literal reading makes it a decision for the user, hence medium.
- Fix: on Pause release what the held bindings hold (or deliver releases while paused), and do not fire timed actions while paused.

### GC-RUN-4 (Missing, medium) A controller change that stops the Run gives no reason
- Screen: main window after plugging or unplugging a controller with Options > Device change behavior = Stop.
- What a user sees: the Run stops on its own. The status bar just says "Stopped"; no notice, nothing in the user log
  (`user.log` empty), no system log line at the default level. Reload does the same stop-and-run with no sign, and a button held
  at that moment is let go (vJoy button released) while the stick button is still down; axes are re-sent, buttons are not.
- Steps: set the option to Stop; Run; `test.plug` (or unplug). About 0.4 s later `run: stopped`.
- Expected: a visible reason ("Stopped because a controller was plugged in"), 06 S42 / glossary Run and Stop.
- Screenshot: `shots\after_devstop.png`. Certainty: medium (no message seen in window or logs; the info level is not recorded
  at default, so a notice may be missing only from the log, but the window shows none).
- Fix: show a one-line notice naming the setting.

### GC-RUN-5 (Bug, medium) A broken script runs silently; the spec'd message is missing
- Screen: Run with a script that fails (syntax error, import error, error at load, file missing).
- What a user sees: Run starts, status "Running", Health shows nothing, no dialog. The script's bindings do nothing. Only
  `system.log` has "Script 'Instance 1' (...) could not be loaded: ModuleNotFoundError ..." (twice per Run).
- Steps: copy `script_callbacks.xml`, point the script at `import nonexistent_module_xyz`; Run.
- Expected: 06 S12 says a failed import shows "Could not run the profile: a module the script needs is missing."; S10 says
  logged and the rest runs (that part works). Neither the text nor any on-screen sign exists.
- Screenshot: `shots\script_missing.png`. Certainty: reproduced for 4 kinds of failure.
- Fix: show the S12 text (or a Health entry) when a script fails to load.

### GC-RUN-6 (Bug, low-medium) vJoy Viewer shows the stick centred when opened with the stick off-centre
- Screen: vJoy Viewer, "Mapped axes" left bar.
- What a user sees: the stick is held at 0.4 (vJoy bar at 70 %), the viewer is opened, and the stick bar sits at 50 % until the
  stick moves again. The vJoy bar is right.
- Steps (repeated twice): Run `avjoy_map_to_vjoy.xml`, send axis 1 = 0.4, open Tools > vJoy Viewer: left bar centre, right bar
  70 %. Send 0.41: left bar jumps to 70 %.
- Expected: 06 S101 live values; the Sensitivity window fills from the input cache at open (05 S162), the viewer should too.
- Screenshots: `shots\vjoyviewer_run3.png` (wrong) and `vjoyviewer_run4.png` (after a move). Certainty: reproduced twice;
  test input goes through the driver callback like hardware, so probably real.
- Fix: seed the viewer's physical bars from the last known values when it opens.

### GC-RUN-7 (Awkward, medium-low) Two inputs on one vJoy button: the first release lets the output go
- Screen: none (vJoy output).
- What a user sees: stick buttons 6 and 7 both map to vJoy button 10. Hold both, let go of 6: vJoy 10 goes up although 7 is still
  down. Last event wins.
- Steps: see above; `read_outputs` shows `[10]`, `[10]`, then `[]`.
- Expected: not in the spec (to-do 6 plans a rule check "two inputs on one vJoy output", not a runtime rule). Listed so the user can
  decide. Certainty: reproduced.
- Fix: count holders per output, or leave and rely on the rule check.

### GC-RUN-8 (Awkward, low-medium) Manage Modes during a Run: edit icons look usable, do nothing, and the text does not say why
- Screen: Tools > Manage Modes while running.
- What a user sees: an orange "The profile is running." and, under it, in white, "The modes you edit here are the ones that run."
  (reads as an invitation). Add Mode and the "Inherits from" boxes are greyed, but the pencil and trash icons stay white and
  clickable; clicking them does nothing and gives no message.
- Steps: Run, open Manage Modes, click the pencil or trash icon (twice). `unsaved` stays no.
- Expected: 06 S13 lock with a reason ("Profile running: stop it to edit" as Device Bindings says).
- Screenshots: `shots\modes_run.png`, `modes_run2.png`. Certainty: reproduced twice.
- Fix: grey the icons and use the Device Bindings wording.

### GC-RUN-9 (Wording, low) Locked Device Bindings: the explanation is small and far from what was clicked
- Screen: Device Bindings while running.
- What a user sees: "Profile running: stop it to edit" is small grey text at the right end of the filter row, beside the
  "All devices" box. Double-clicking a binding row gives no response and no message; right-click works (Module Setup,
  Appearance). Undo and Redo are dim with no reason.
- Steps: Run, open Device Bindings, double-click "Pause and Resume" under Button 1.
- Expected: 06 S13. Screenshot: `shots\bindings_running.png`, `bindings_running5.png`. Certainty: reproduced.
- Fix: flash the note, or show it at the top of the list.

### GC-RUN-10 (Looks, low) Missing-file error dialog is 800 by 500 with an empty black details box
- Screen: Error dialog "Could not load the profile ...nope.xml: the file does not exist."
- What a user sees: a very large dialog with one line of text and a big empty black box beneath it.
- Steps: Load Profile action to a missing file; press it while running.
- Screenshot: `shots\loadmissing.png`. Certainty: reproduced.
- Fix: hide the details box when there are no details (and shrink the dialog).

### GC-RUN-11 (Bug, low) "Profile started" / "Profile stopped" never reach the system log at the default setting
- Screen: `logs\system.log` (and what the user reads from it).
- What a user sees: no start/stop lines. Tracing shows them ("Profile started (mode Default)").
- Cause: `native/crates/app/src/test_mode.rs:1685,1749` write them at info level; Diagnostic logs defaults to Warning
  (`native/crates/app/src/logs.rs:32`), so they are filtered out.
- Expected: 06 S190 (every start and stop writes a line to the system log, tracing on or off). Certainty: reproduced; the option
  default is the cause, not test mode.
- Fix: write them at a level the default keeps, or change the default.

### GC-RUN-12 (Looks, low) Paused is shown only as small status-bar text
- Screen: main window while paused.
- What a user sees: "Status: Running (Paused)" in the bottom-left; the Stop button and everything else look the same as running.
  Easy to miss when a Pause button was pressed by mistake mid-flight.
- Screenshot: `shots\paused.png`. Certainty: reproduced. Expected: 06 S2 is met as written, so this is polish.
- Fix: tint the status text or add a toolbar badge.

### GC-RUN-13 (Wording, low) Home card says "binding outputs not found"; the log says "not claimed"
- Screen: Test Stick card after a binding writes to a vJoy output the module does not claim.
- What a user sees: "2 binding outputs not found" with a red border; the system log says "Output blocked: vJoy 1 button 5 is not
  claimed by its output module. Claim it on the vJoy 1 output module to use it." The card does not say what to do.
- Screenshot: `shots\blocked.png`. Certainty: reproduced. Expected: one wording for one fault.
- Fix: use "not claimed" on the card, tooltip with the log's second sentence.

### GC-RUN-14 (could not prove) Keyboard cannot dismiss or activate: Esc/Enter/Space did nothing
- The Error dialog (OK focused) stayed open after Esc, Enter and Space sent with `window key`; Space on a focused
  "Manage Modes" button and a "Compact view" check box did nothing either. Pressing OK by `window press` worked. This may be a
  limit of the key tool (it reports the right item as focused), so it is not a firm gripe. If real, Esc/Enter on the error and
  Unsaved Changes dialogs and Space on buttons are broken. Not proven; check by hand on the real screen.

### GC-RUN-15 (could not prove) Tray tooltip is "Gremlin-Platforms" both running and stopped
- `test.read_tray` shows the same tooltip in both states and an empty menu (menu is only recorded when shown). S3 asks for
  Run Profile / Stop Profile and a different icon; neither can be read here. Not proven.

## 3. Coverage table

Notation: 05 = `05-actions-editors.md` S numbers, 06 = `06-runtime-outputs.md`. Where one row names several S numbers the result
is the same for all unless split.

### 06 Run and Stop
| S | Result | Evidence |
|---|---|---|
| 06 S1 | PASS | Toolbar Run/Stop by click: state running/stopped; Stop icon blue, Run white; 3 fast clicks end consistently |
| 06 S2 | PASS | "Stopped", "Running", "Running (Paused)", "Running (unsaved changes)", title gets `* ` |
| 06 S3 | NOT TESTABLE | Tray menu and icon not readable in test mode (tooltip same both states, see GC-RUN-15) |
| 06 S4 | PASS | Stopped: press and axis wrote nothing to vJoy |
| 06 S5 | PASS | Toolbar mode kept across Stop/Run; reload starts in startup mode. Fallback for a removed mode NOT REACHED |
| 06 S6, S7, S8, S91 | NOT REACHED | Last Active, macro default delay, vJoy initial values, skipped unreadable control: not set up |
| 06 S9 | PASS | All four combinations of the two refresh options give the documented values |
| 06 S10 | PASS | Broken script: logged twice, rest of profile runs (but see GC-RUN-5) |
| 06 S11 | PASS | Retired |
| 06 S12 | FAIL | Exact text never shown (GC-RUN-5) |
| 06 S13 | PASS | Device Bindings locked with note; Manage Modes locked; Keyboard, OSC, Logical pages NOT REACHED (GC-RUN-8, -9) |
| 06 S14 | PASS | State follows the toolbar and API |
| 06 S15 | PASS | New Profile / Load with unsaved edits asks Cancel / Discard / Save; run-stop order NOT REACHED |
| 06 S16 | PASS | Valid target loads and runs (but see GC-RUN-1, -2) |
| 06 S17 | PASS | Stop with button, axis 0.7, hat held: buttons up, hats centred, axes 0; quit with a 30 s macro running exits in about 1 s |
| 06 S18 | NOT TESTABLE | No way to make a Run fail half way |
| 06 S19 | PASS | Stop/Run clean; Count and Hold macros restart cleanly |

### 06 At Stop
| S | Result | Evidence |
|---|---|---|
| 06 S20 | PASS | Macro in its 5 s Pause ended at Stop; nothing later |
| 06 S21 | PASS | Macro key and Map to Keyboard key released at Stop |
| 06 S22 | PASS | Mouse left/right released; macro mouse button released |
| 06 S23 | PASS | Mouse motion stops; none after restart |
| 06 S24, S25, S27, S31 | NOT REACHED | Pulse-before-driver order, Logical relative loop, script timers, script keys |
| 06 S26 | PASS | Relative axis: Stop then Run at once, no runaway (about 100 writes for one second, then none) |
| 06 S28 | NOT TESTABLE | Sound and speech are fakes without a reader |
| 06 S29 | PASS | vJoy not owned after Stop; Xbox pad list empty after Stop |
| 06 S30 | PASS | Tempo, Double Tap, Smart Toggle pending at Stop: nothing fires in 5 s of clock |
| 06 S32 | PASS | Stop with a 5 s and a 30 s macro returned at once |

### 06 Events while running
| S | Result | Evidence |
|---|---|---|
| 06 S33 | PASS | Unclaimed button 6 and axis 1 give nothing; Logical Device works without claim (file edit needs a restart) |
| 06 S34 | PASS | Child mode uses the parent's binding |
| 06 S35 | PASS | Failing first action, Description, then a good action: the good one runs, release works |
| 06 S36 | FAIL | Outputs stuck during Pause, timers fire (GC-RUN-3); script callbacks while paused NOT REACHED |
| 06 S37 | PASS | Pause then Stop/Run: not paused |
| 06 S38, S38d | PASS | Held vJoy button released after Switch mode (API and toolbar combo); axis-range button releases after mode change |
| 06 S38a, S38b, S38c | NOT REACHED | Press-only/release-only actions, script callback, hat turn |
| 06 S39 | PASS | Enter, leave, jump across (press then release), already inside at Run: no press |
| 06 S40 | PASS | Hat N or E: pressed; NE or others: released |
| 06 S41 | NOT TESTABLE | A plugged test stick has no module (rig) |
| 06 S42 | PASS | Reload, Ignore, Stop all follow the option (about 0.4 s real delay). Spec word "Disable" is "Stop" in Options (spec text) |
| 06 S43 | PASS | Unplug the driving stick (Ignore): held button up and hat centred after about 1-2 s real time; axis keeps its value |
| 06 S44 | PASS | Plugging or unplugging another stick leaves vJoy held and writing |
| 06 S45, S46 | NOT REACHED | Auto-load; condition on a later-plugged stick |

### 06 vJoy output
| S | Result | Evidence |
|---|---|---|
| 06 S47, S48 | PASS | Unclaimed button/axis and vJoy 9: nothing sent, logged once per Run, neutral reads (GC-RUN-13) |
| 06 S49, S50 | NOT TESTABLE | Internal / script object |
| 06 S51 | PASS | Not owned while stopped; viewer does not open device |
| 06 S52 | NOT TESTABLE | No second program to hold the device |
| 06 S53 | NOT REACHED | Output module saved while running (file edit by hand is not picked up until restart; not a gripe) |
| 06 S54, S189 | NOT TESTABLE | 61 s and 122 s of clock with the option on: no write or trace line visible (fake driver, no ticked rows) |
| 06 S55 | NOT REACHED | Driver-missing text; `test.set_driver` changed nothing in a Run |
| 06 S86, S87 | NOT REACHED | Tracing rows need ticking; only the Profile started/stopped trace events seen |
| 06 S106 | PASS | `owned` true right after Run, false after Stop |

### 06 Xbox output
| S | Result | Evidence |
|---|---|---|
| 06 S56, S57 | PASS | Pad appears at first send (Run start axis refresh), gone at Stop |
| 06 S59 | PASS | Button trigger 0 or full; Full axis -1..1 to 0..255 (rest = 128); Upper half 0.5 to 128, -0.5 to 0; dpad bits; hat to stick 32767 |
| 06 S58, S99, S61, S62, S63, S64 | NOT TESTABLE / NOT REACHED | Pad 2+, real pad, two threads, write failure, driver check: not available |
| 06 S60 | PASS | Output View open does not plug a pad |
| 06 S98 | PASS | Pad picture shown; stick dot, LB, RS click, dpad follow live inputs |

### 06 Macros, keyboard, mouse
| S | Result | Evidence |
|---|---|---|
| 06 S65 | PASS | Single, Count 3, Toggle on and off, Hold; default delay between steps NOT REACHED |
| 06 S66 | PASS | Exclusive macro waits (11, then 12); pre-emptive NOT REACHED |
| 06 S67, S68 | PASS | Hold macro first round runs on a tap; empty macro does nothing |
| 06 S69, S88, S90 | NOT REACHED | Stuck step, mode change of mouse motion, Pause of mouse motion |
| 06 S70 | PASS | Key from a macro stopped mid-way released at Stop |
| 06 S71 | PASS | Map to Keyboard hold and release; released at Stop |
| 06 S72, S89 | PASS | Mouse buttons and motion, dropped at Stop; wheel once per press NOT REACHED |

### 06 Sound, Logical Device, threads, drivers
| S | Result | Evidence |
|---|---|---|
| 06 S73-S76 | NOT TESTABLE | Sound and speech are recorded by fakes with no read call |
| 06 S77, S85, S92-S94a | PASS | Self loop and A to B to A stopped; one notice per Run ("Logical Device Loop" window, OK) and user.log line; Logical Device resets at Run |
| 06 S78-S84, S95-S97 | NOT REACHED | Logical Device page (GC-DEVICES / GC-MODULES) |
| 06 S100, S101 | PASS | Live viewers update from the input thread; Stop and API never wait |
| 06 S102 | NOT REACHED | "Starting" status too short to catch |
| 06 S103-S105 | NOT REACHED | Script thread rules, running copy, speech on main thread |
| 06 S185-S189 | NOT REACHED | Drivers window (other agent) |
| 06 S190 | FAIL | Not in system log at the default level (GC-RUN-11); trace has the lines |

### 05 I At Run
| S | Result | Evidence |
|---|---|---|
| 05 S80 | PASS | Response curve then vJoy: values follow the curve; inverted curve reverses |
| 05 S80a | NOT REACHED | Condition with two sensitivities |
| 05 S81 | PASS | See 06 S35 |
| 05 S82 | PASS | Unclaimed output blocked and logged once |
| 05 S83 | PASS | Relative axis moves while off-centre, stops (1 s of no events) |
| 05 S84 | PASS | See 06 S59 |
| 05 S85 | PASS | See 06 S71 |
| 05 S86 | NOT REACHED | Wheel |
| 05 S87 | PASS | Merge Axis average and Dual Axis Deadzone give changing values; unclaimed axis reads centred (axis 1 unclaimed: 0.0) |
| 05 S88 | PASS | Split at 0.5: low side -1 below split value, 1.0 works |
| 05 S89 | PASS | Chain steps 1, 2, 3 then wraps |
| 05 S90, S91 | PASS | Tempo, Double Tap, Smart Toggle timers fire by clock and are cancelled at Stop |
| 05 S92 | PASS | Macro stops at Stop; empty does nothing |
| 05 S93 | PASS | Unknown mode ignored and logged once; Cycle first press moves; empty Switch does nothing; Temporary returns on release |
| 05 S94 | FAIL | GC-RUN-1 |
| 05 S95 | FAIL | Pause/Resume/Toggle work, but see GC-RUN-3 |
| 05 S96, S97 | NOT TESTABLE | Sound, Run Command fakes without readers |
| 05 S98 | PASS | Description does nothing |
| 05 S99 | NOT REACHED | Unfinished action |
| 05 S100 | PASS | Keys, mouse buttons and macro keys released at Stop |
| 05 S101 | PASS | Edits locked while running (Device Bindings, Manage Modes) |

### 05 J, K, L
| S | Result | Evidence |
|---|---|---|
| 05 S102-S108 | NOT REACHED | Edge cases on the editor side (other agents); S105 unplug: axis stays, held button released |
| 05 S109-S111 | NOT REACHED | Send OSC needs the OSC rig (GC-OSC; `test/behaviour/test_osc.py` has the patterns) |
| 05 S112-S120 | NOT REACHED | Editor behaviours (GC-ACTIONS); S114 Merge average only |

## 4. Already known

- Run/Stop not in menu, palette or shortcut (05/01 S70, AU-74 won't fix): palette lists no Run command; left out.
- Xbox Full-axis trigger at rest reads 50 % (LT lit at rest): by 06 S59, not a gripe.

## 5. What works especially well

- Stop leaves nothing held: vJoy, keyboard, mouse, Xbox and macros all let go, and quitting with a 30 s macro takes about a second.
- Mode change while held keeps the release going to the right binding (S38), with the toolbar combo too.
- Loop guard stops Logical Device loops and says so once per Run in a small window and user.log.
- Blocked outputs are logged once and the Home card flags the stick with a red warning.
- All four axis refresh option combinations behave exactly as documented.

## 6. Notes and test-rig limits

- `test.plug` gives a replugged stick a new id, so "unplug and replug the same stick" cannot be tested; the replugged
  "Test Stick" has no module and drives nothing (rig, not a gripe).
- Device-change reactions run in real time (about 0.4 s), not on the fake clock; read state after a real wait.
- Every API call writes a Warning line to `system.log`; the default Diagnostic logs level hides Info lines.
- Run-time scripts: files and tools are in `E:\GuiCheck\GC-RUN` (lib.py, pb.py, s*.py).
- `qt.log` shows no QML warnings from any of the above.
