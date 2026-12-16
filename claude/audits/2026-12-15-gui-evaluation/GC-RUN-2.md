# GC-RUN-2: what GC-RUN did not reach (05 groups I, K, L; 06 runtime outputs)

Agent GC-RUN-2. Released 2.0.2, off-screen test copy, own user folder `E:\GuiCheck\GC-RUN-2\home`.
Start 08:35, end 08:48 (machine clock). Scripts and profiles: `E:\GuiCheck\GC-RUN-2\` (`h.py`, `pb.py`, `s1.py` ... `s13b.py`).
Screenshots: `E:\GuiCheck\GC-RUN-2\shots\` (`logical_run.png`, `trace.png`).
I gave the copy a `vJoy 1` output module (claims copied from GC-RUN), a `Second` stick module (axes 1-2, buttons 1-4) and
edited `configuration.json` (auto-load rows, trace ticks) between restarts. The Run was driven with `test.send_input`,
`test.step_clock`, `test.read_outputs`; the Live Log Reader and Logical Device page by screen.

## 1. Counts

PASS 24, FAIL 8, NOT TESTABLE 9, NOT REACHED 17 (counted per statement or check in section 3; some statements have
a PASS part and a FAIL part and are counted once, as FAIL).

## 2. Three claims settled (second independent reproduction, with code path)

(a) **A vJoy button released during Pause stays down after Resume: CONFIRMED.** My own profile (button 1 = vJoy 20,
button 7 Pause, button 8 Resume), run twice in fresh Runs: hold 1, Pause, release 1: vJoy 20 stays `[20]`; Resume: still
`[20]`; press and release 1 again clears it. (First attempt failed only because I wrote the operation as "pause" in
lower case; the program logs "unknown operation 'resume', using Pause". The file value is `Pause`, `Resume`, `Toggle`.)
Same with a button pressed while paused: nothing happens, nothing stuck.
Code: the release event is dropped before any action sees it, because `matching()` keeps only always-execute
callbacks while paused (`native/crates/core/src/wiring.rs:2754`, `.filter(|&cb| self.active || ...always_execute)`).
By the letter of 06 S36 ("run nothing while paused") this is as built; the result is a held output that never lets go.

(b) **A Tempo long action fires while paused: CONFIRMED (and so does Map to Mouse motion).** Tempo, press mode, 0.5 s:
press, Pause, step clock 700 ms: vJoy shows short and long outputs `[3, 4]` while paused; both stay after release and
Resume. Tempo in release mode: long output `[4]` during Pause and after release. Repeated in two separate Runs.
Map to Mouse motion with axis held at 0.8 keeps moving while paused (30, 60, then 160 counts; stops only on Stop),
against 06 S90 ("Pause should stop Map to Mouse motion"). Code: `run_due_timers` runs every due Run timer with no
paused check (`wiring.rs:2449-2455`); only binding matching checks `self.active`. This contradicts S36 and S90.

(c) **Two inputs on one vJoy button: the first release lets go: CONFIRMED.** Buttons 6 and 7 both = vJoy 10. Hold both:
`[10]`; release 6: `[]` (7 still held); release 7: `[]`. Reproduced again here; same as GC-RUN-7. Spec: nothing in 05 or 06
says what should happen (searched "two inputs", "same output"); to-do 6 only plans a rule-check finding. Code: the vJoy
write is a plain set with no holder count (`native/crates/drivers/src/vjoy_output.rs:263`, `write_button`). A user decision.

## 3. Gripes, worst first

### GC-RUN-2-1 (Bug, medium) Merge Axis keeps using an unplugged stick's last value
- Screen: none (vJoy output of a Merge Axis; also Dual Axis Deadzone by the same read).
- What a user sees: two sticks merged (average); one is unplugged; the output still averages in the unplugged stick's last
  value instead of treating it as centred.
- Steps (twice, each in a fresh program start because a replugged stick gets a new id): module `Second` claims axis 1;
  Merge Axis of Test Stick axis 1 and Second axis 1 -> vJoy axis 1. Second = 0.8, Test Stick = 0.2: output 0.5. `test.unplug`
  Second, move Test Stick to 0.2 again, wait 4 s (polled every 0.25 s): output 0.5075 (expected 0.1 = average of 0.2 and 0).
- Expected: 05 S105 and 02 S28, D-05-UNPLUG-CENTRE: "every action that reads an unplugged stick's axis reads it centred".
- Certainty: reproduced twice. Cause (code): `AppInputs::axis_value` has no connected check and says so ("whether a device is
  connected is the driver's device list ... not an input", `native/crates/app/src/outputs.rs:321-345`). Condition checks on an
  unplugged stick do count false (S146 PASS), so only the axis read is missing it.
- Fix: return 0.0 in `axis_value` for a device that is not in the plugged list.

### GC-RUN-2-2 (Bug, medium) Pause: held outputs stay down, timers and mouse motion keep running (S36, S90)
- Screen: none. See section 2 (a) and (b) for steps and code lines.
- What a user sees: a button held at the moment of Pause stays pressed in the game after the user lets go, even after Resume;
  a Tempo's long press and Map to Mouse motion carry on while the program says "Running (Paused)".
- Expected: 06 S36, S90, 05 S95. Certainty: reproduced twice each. Fix: skip due timers while paused, stop mouse motion on Pause,
  and deliver the release of a held binding (or let go of what it holds) when Pause starts.

### GC-RUN-2-3 (Bug, medium) A script callback does not get the release after a mode change (S38b)
- Screen: none (script + vJoy). What a user sees: a script's "Follow" callback drives vJoy button 7 from stick button 1. Hold
  button 1 (vJoy 7 down), switch mode with the script's Switch button, let go of button 1: vJoy 7 stays down.
- Steps (twice): profile `test/behaviour/profiles/script_callbacks.xml` with its script `follow_and_tick.py` (read from the repo
  tests folder), hold 1, press and release 2 (mode `Second`), release 1, wait 1.5 s: `[7]`. Plain vJoy bindings do release (S38 PASS).
- Expected: 06 S38b "A script callback in the press mode gets the release ... once". Certainty: reproduced twice; I did not
  get a clean no-mode-change control (the control run started in `Second`), so the cause (callback missing the hand-off versus
  the script not being called in `Second`) is not proven; the stuck output is real.
- Fix: send the callback its release in the press mode, as for actions.

### GC-RUN-2-4 (Bug, low-medium) Trace OUTPUT lines are missing for Map to Mouse (S86)
- Screen: Live Log Reader > Trace. With Test Stick button 4 ticked and mapped to Map to Mouse (Left), press and release: RAW and
  WIRING lines appear ("ran Map to Mouse") but no OUTPUT line (twice, `logs\trace.log`). vJoy writes do have OUTPUT lines, and
  blocked ones are marked BLOCKED, including "missing (vJoy 1 has no button 100)".
- Expected: 06 S86 ("OUTPUT lines also cover Map to Mouse: one line per change ... press or release"). Certainty: reproduced twice.
- Fix: write the mouse button and motion changes to the OUTPUT trace point.

### GC-RUN-2-5 (Awkward, medium) A profile with a missing action reference will not open (S107)
- Screen: error from Open Profile / `profile.load`. A profile whose input points at an action that is not in the file
  (either the root, or an id listed under a root's actions) is refused: "The profile '...' didn't open: '<device id>: button 1
  links to an invalid library item 0000...0002'; '<old file>' is still open." The old profile stays open (good), but the text has
  a device id and a library id and no hint what to do.
- Expected: 05 S107 "a profile with a broken action reference opens". Certainty: reproduced for both variants; it may be a deliberate
  parity with the old program (`native/crates/core/src/profile_xml.rs:467`, `profile_model/mod.rs:644,852`), so this needs a
  decision rather than a quiet fix. Fix: open it, drop or keep the dead link and report it in Health; at least use the input's name.

### GC-RUN-2-6 (Bug, low) Maximum Deflection tie goes to axis 1, not axis 2 (S114)
- Merge Axis, operation `maximum-deflection`, axis 1 = 0.5, axis 2 = -0.5 (either order of sending): output 0.5. The spec says a tie goes
  to axis 2 (-0.5). 0.3 against -0.7 gives -0.7 (correct); Closest to Center gives 0.3 (correct). Reproduced twice. Fix: swap the tie rule.

### GC-RUN-2-7 (Awkward, low, could not prove) A latched Smart Toggle is let go by a later release in another mode
- Smart Toggle on button 1 in Default (tap: vJoy 7 latches); switch mode to Other where button 1 = vJoy 8; press button 1:
  vJoy 7 and 8 both end up down; release button 1: both go up. So a Default-mode toggle that is meant to stay on is dropped by an
  unrelated press in another mode. The spec has no statement for this; reproduced twice, listed so the user can decide.

### GC-RUN-2-8 (Wording, low) Debug names reach the user
- Trace line "vJoy 1 Hat 1 = HatDirection.East" shows a program type name; the system log for a macro step that can't be read says
  "('Invalid type in lookup')" and names the macro by its id only ("Macro 00000000-...-0001"). Both are for diagnostics, but the glossary
  rule is plain words. Certainty: reproduced.

### GC-RUN-2-9 (Awkward, low) One bad property stops the whole Run
- A hand-written Map to vJoy hat action without the `button-inverted` property makes Run refuse to start ("Could not run the profile: A
  property named 'button-inverted' is missing."), where a broken script or macro step only logs and the rest runs (S10, S117, S91).
  Only reachable with a hand-edited profile; listed because S91 says a profile start should not fail for one unreadable control.

## 4. Coverage table

### 05 groups I, K, L
| S | Result | Evidence |
|---|---|---|
| 05 S80a | PASS | Condition with two Axis Sensitivity actions (output range 50 and 100), vJoy after it: 0.8 stays 0.8, with button held 0.4 |
| 05 S86 | PASS | Wheel Up sends one wheel event per press over 2 s held (trace lines missing: GC-RUN-2-4) |
| 05 S99 | PASS | Map to Keyboard with no key sends nothing; the next input still runs |
| 05 S102 | NOT REACHED | Needs the Device Bindings "No actions" screen; not set up |
| 05 S103, S104 | NOT TESTABLE | `test.set_driver` changes nothing in a Run (GC-RUN found this too); no driver-missing profile open path in the rig |
| 05 S105 | FAIL | GC-RUN-2-1 (axes); held button release and hat centring PASS in GC-RUN (S43) |
| 05 S106 | NOT REACHED | Twin sticks: only one module name per fake stick set up |
| 05 S107 | FAIL | GC-RUN-2-5 |
| 05 S108 | NOT REACHED | Recovery copy; needs a crash and a 60 s wait |
| 05 S109-S111 | NOT REACHED | Send OSC; needs the OSC rig and a target (agent GC-OSC) |
| 05 S112 | PASS | `avjoy_curve_spline.xml`: -1, 0, 0.5, 1 give -1, 0, 0.3, 1 |
| 05 S113, S115, S116, S118, S119, S120 | NOT REACHED | Editor defaults (Add Action, macro steps, recorded keys); editor agent's area |
| 05 S114 | FAIL | Names Maximum Deflection and Closest to Center work; tie goes to axis 1 (GC-RUN-2-6) |
| 05 S117 | PASS | A macro step with an invalid mouse button: profile opens and runs, step "kept as it was, does nothing", logged once per load; macro editor and rule check text NOT REACHED |

### 06
| S | Result | Evidence |
|---|---|---|
| 06 S5 (fallback) | PASS | Toolbar mode `Other`, load a profile without it: Run starts in startup mode Default, binding works |
| 06 S6 | PASS | Startup mode Last Active: mode at Stop is the start mode of the next load and Run |
| 06 S7 | PASS | Macro Default Delay 0.05: three steps by 300 ms; 2.0: step 1 at 300 ms, step 2 by 2.8 s |
| 06 S8 | PASS | Initial value axis 3 = 0.5 is set at Run start and again at the next Run; moving axis 2 overrides it |
| 06 S12 | NOT REACHED | Done by GC-RUN (FAIL, GC-RUN-5) |
| 06 S24, S25, S27, S31 | NOT REACHED | Pulse order at Stop, relative loop, script timers and keys at Stop: no check could be set up in the time |
| 06 S36 | FAIL | GC-RUN-2-2 (outputs stuck, timers fire). Script callbacks while paused NOT REACHED |
| 06 S38, S38d | PASS | (GC-RUN) |
| 06 S38a | PASS | Both-action releases in the old mode, press-only action does not run again, release-only action does not run; axis after the switch goes only to the new mode's axis (0.3 old stays, 0.6 new). Note a release is also written to the new mode's vJoy 8 |
| 06 S38b | FAIL | GC-RUN-2-3 |
| 06 S38c | PASS | Hat turned after a mode change: old mode's hat 1 centred, new mode's hat 2 follows |
| 06 S41, S46 | PASS | A stick plugged in after Run starts (Ignore) works as a Condition source; its check is TRUE; unplugged it counts FALSE (05 S146) |
| 06 S45 | NOT TESTABLE | Auto-load reads the real Windows foreground window (`app/src/process_watch.rs:95`); `test.set_windows foreground_program` only feeds Screen Saver Mode. Six rows set up in `configuration.json`, nothing loaded in 1.5 s with any program name |
| 06 S53 | NOT TESTABLE | Hand-edited module file is not picked up while running (restart needed; not a gripe per GC-RUN); the program's own save path not tried |
| 06 S55 | NOT TESTABLE | As 05 S103 |
| 06 S69 | NOT TESTABLE | No way to make a macro step hang in a fake driver |
| 06 S78-S81, S83, S84, S95-S97 | NOT REACHED | Logical Device page editing (GC-DEVICES / GC-MODULES) |
| 06 S82 | PASS | Logical Device page while running: note "Profile running: stop it to edit" beside Clear, Undo and Redo dim (screenshot `shots\logical_run.png`) |
| 06 S86 | FAIL (part) | vJoy OUTPUT/BLOCKED lines correct for written, claimed-missing ("vJoy 1 has no button 100") and "not claimed by the vJoy 9 module", axis, hat; Map to Mouse lines missing (GC-RUN-2-4); EVENT lines for Profile started/stopped/start failed present |
| 06 S87 | PASS (part) | Quiet-stick EVENT after 4.0 s PASS. OUT OF STEP warning NOT TESTABLE: the fake driver reads back the program's own value |
| 06 S88 | PASS | Mode change stops Map to Mouse motion (60 counts, then none) |
| 06 S89 | PASS | (GC-RUN) |
| 06 S90 | FAIL | GC-RUN-2-2 (motion continues while paused, twice) |
| 06 S91 | NOT TESTABLE | A control the driver cannot read cannot be made in the fake rig |
| 06 S102 | NOT TESTABLE | "Starting" status: run.start answers after the thread reports; a toolbar click followed by a window read (about 100 ms each) never showed it |
| 06 S103-S105 | NOT REACHED | Script thread rules: one script callback checked (S38b) only |
| 06 S185-S189 | NOT REACHED | Drivers window and keep-alive: other agent; GC-RUN did a 61 s test with no trace line |

### Combinations not in the sample profiles
| Combination | Result | Evidence |
|---|---|---|
| Tempo inside Condition inside Chain | PASS | Chain step 1 (Condition TRUE, button 4 held, Tempo on release): short tap = vJoy 3 pulse; step 2 = vJoy 6; wrap to step 1 with button 4 up = Condition FALSE list = vJoy 5; long hold (700 ms) at step 1 = vJoy 4 on release; Stop leaves nothing |
| Smart Toggle with a mode change | PASS with a note | Tap latches vJoy 7; mode switch keeps it; held across the switch also kept; no stuck output after Stop. Odd release by a later press: GC-RUN-2-7 |
| Macro with a held button at Stop | PASS | Hold macro holding vJoy 9, a key and the left mouse button: Stop lets go of all three, release afterwards and the next Run are quiet, Stop + Run with the button held does not restart the macro |
| Merge Axis with one stick unplugged | FAIL | GC-RUN-2-1 (still plugged: average of both; a stick with no module: reads 0) |
| 50 quick Run/Stop cycles | PASS | 50 cycles (start, press, axis, macro button, stop) in 3.4 s, all ended stopped with outputs at rest. Working set 134.5 MB -> 141.2 MB (after a 2 s wait), handles 647 -> 635, threads 27 -> 21. system.log grew 42 KB (API call lines, trace was on: trace.log grew 89 KB); no new ERROR; qt.log has no warning; user.log empty |
| Press-only mode-change cases S38a-c | see above | PASS, FAIL (b), PASS |
| Logical Device while running | PASS | Page locked with a note; GC-RUN did the loop guard |
| Trace OUTPUT, out-of-step | see 06 S86, S87 | |

## 5. Already known

- Run/Stop not in menu or palette (AU-74), settled. Xbox Full-axis trigger rest value, settled (GC-RUN).
- To-do 6 (Problems panel with "two inputs on one vJoy output") is the planned home for claim (c).

## 6. What works especially well

- 50 Run/Stop cycles in 3.4 s with memory, handles and threads flat and nothing left held.
- Stop lets go of a Hold macro's vJoy button, key and mouse button all at once, even with the stick button still held.
- vJoy OUTPUT trace lines name the exact fault: "has no button 100" versus "not claimed by the vJoy 9 module".
- A bad macro step or script never stops the rest of the profile (S10, S117).
- Condition on a stick plugged in after Run started works without a restart.

## 7. Notes and rig limits

- Auto-load, "Starting" and the out-of-step warning cannot be reached with the test calls (reasons in the table).
- A replugged stick gets a new id: tests that reference a stick by id need a fresh program start per plug/unplug cycle.
- Editing the Trace ticks by click or key in the Live Log Reader did nothing here (`window.click`/`window.key` on the tick items,
  four tries); I set them in `configuration.json` instead. Whether the tick boxes work by hand is not proven (same class as
  GC-RUN-14, probably a limit of the click tool, not a gripe).
- Pause, Resume and Toggle operation values are capitalised in the file; the lower-case text only logs a warning.
