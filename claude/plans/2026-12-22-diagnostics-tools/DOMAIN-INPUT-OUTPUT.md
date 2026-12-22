# Toolbox study: the input and output path (X-INPUT, 2026-12-22)

Read-only study, started 04:11 (agent clock). Paths are in E:\RustBuild\wt\act-stage2; "claude/" means its claude folder. The planned Memory row and `perf.memory` (claude/plans/2026-12-22-memory-trace/OPTIONS.md) are not repeated. Facts about the whole program that another scout already inventoried are in `HAVE.md` in this folder and are only referred to here. Anything I did not read in code is marked "unverified".

Area: physical devices, the input thread, input modules and claims, wiring and bindings, actions, modes, macros and timers, and the outputs (vJoy, ViGEm Xbox pads, keyboard, mouse, OSC out), plus latency and dropped or doubled events.

## 1. What the program already has for this area

### 1.1 Control API calls (claude/control-api-reference.md; spec claude/program-map/13-control-api.md)

| Call | What it gives | Where |
|---|---|---|
| `devices`, `devices.info`, `devices.rescan` | the device list as the program sees it, as Device Information shows it, and a rescan | reference, heading list at lines 441-493 |
| `inputs.read` | a device's input values as the program reads them; an input its input module does not claim reads neutral | reference :697-714 |
| `logical.read` | the Logical Device's controls and values | reference :898 |
| `vjoy.read`, `xbox.pads`, `xbox.read` | what each vJoy device holds as this program set it (owned or not); the Xbox pads and their last report; never plugs a pad | reference :2336, :2795, :2810 |
| `outputs.recent` | ring of the last 500 outputs (vJoy, Xbox, keys by scan code only, mouse), each with `seq`, `t_ms`, `kind`; off until the first ask; a read reports `dropped` entries that fell out | native/crates/app/src/outputs.rs:49 (limit), :105-:115 (note), :131-:160 (read) |
| `outputs.held`, `outputs.release_all` | keys and mouse buttons the Run holds now; let go of them (needs `confirm: true`) | reference :1171, :1207 |
| `input.simulate` | only during a Run: a made-up input run through the bindings as if the device sent it; never reaches the device | reference :676 |
| `perf.latency` | press-to-first-output delay through the `input.simulate` path, min, median, max in ms, count presses; real outputs happen, so `confirm` outside test mode | native/crates/app/src/shell/diag_calls/latency.rs:12 (call), :123 (measure), :178 (wait_for_output) |
| `perf.response` | Response Times lines as data (device steps of `slow_ms` or more) | reference :1245 |
| `threads.list` | threads and timers, heartbeats of the input and window threads (`silent_ms`), `dropped_events` of the input queue; no queue depth | native/crates/app/src/shell/diag_calls/threads.rs:26; the call's own text says so at register.rs:153 |
| `modes.list`, `modes.switch`, `bindings.list/get`, `profile.get`, `health.list`, `claims.list`, `modules.get`, `module.set` | read and change the wiring; Health findings of the open profile | reference headings :179-:217, :338, :533, :1017-:1037 |
| `events.tail`, `log.since`, `trace.read` | notices (mode changes and others), whole log lines after a marker, trace lines with running numbers | reference :512, :877, :2222 |
| `osc.recent`, `osc.send`, `test.osc_loopback` | OSC messages the Monitor kept; sending (test mode); loopback test | reference :1132, :1151, :1920 |
| `drivers.status`, `hidhide.state` | vJoy, ViGEmBus and HidHide state and versions | reference :494, :619 |

### 1.2 Test-mode calls (only with `--test-api`; reference :1845-:2155)

`test.plug`, `test.plug_keyboard`, `test.unplug` (fake sticks); `test.send_input` (an event through the joystick driver's own callback, the path real hardware takes; spec 13 S33); `test.read_outputs` (vJoy, Xbox, keys, mouse sent, with a marker); `test.set_driver`, `test.set_scans`, `test.set_windows`; `test.clock.set`, `test.step_clock`, `test.fire_timers` (virtual time for Tempo, Double Tap and macro timers); `test.snapshot`, `test.restore`, `test.reset`. Engine code lives in native/crates/app/src/test_mode/ (`engine_parts.rs`, `engine_pump.rs`, `live.rs` mention `outputs.recent`). Real-run tests in `test_mode/main_run/tests/` (spec 06 line 589 names `gripes1.rs`, 15 tests with fake devices).

### 1.3 Trace rows and control tracing

- Control tracing (spec 02 S95, claude/program-map/02-devices-input.md:365): per ticked stick control, a RAW line (value as the driver gave it, before the claim gate; axes at most 10 a second by default, `axis_rate` setting, native/crates/core/src/trace.rs:352) and a WIRING line (claimed or "not claimed, dropped", the mode, the actions that ran by name or "no actions"); EVENT lines for plug, unplug and re-initialise. Also the unclaimed-dropped line (spec 02 S43; test name at 02 line 338). Spec 06 S189 adds the vJoy keep-alive reset line (06 line 414).
- Timing row (native/crates/core/src/trace_timing.rs:1-45): six hops (driver to emit, waited behind earlier events, hand-over, gate to wiring, actions, end to end), one summary line every 10 s, one stall line per episode over 50 ms (`STALL_MS`). Off costs one atomic load per hop.
- Response Times row parts `devices`, `device-answers`, `device-maps` (HAVE.md section 2).
- OSC row (rate-limited OSC / BLOCKED lines, spec 09 D-09-OSC-TRACE).
- Live Log Reader's Input Monitor tab: a capture of events from the event handler (spec 01 line 115; owner native/crates/core/src/input_monitor.rs).

### 1.4 Tools and other

`tools/latency_report.py` (tables per hop from trace.log and system.log, `--compare`); `tools/osc_send.py` (send OSC to a running program); native/crates/input_tester (the separate Gremlin Input Tester program; its folder is included in Save Diagnostics, per HAVE.md section 3); Save Diagnostics Devices, Module files and Device exports parts (HAVE.md section 3).

### 1.5 What is NOT there (checked by absence in the lists above; unverified that no hidden code exists)

- No record of a session that can be played again; `input.simulate` and `test.send_input` take one event per call.
- No answer to "why did this binding not fire": the WIRING line names the actions that ran, or "no actions", but not which bindings were considered, which condition, mode or claim stopped each one. (Reading only the S95 text; I did not read wiring.rs for a hidden reason field.)
- No per-binding hit counters (grep for `hit_count` and `hits:` in core/src/wiring.rs found nothing).
- No diff of outputs against an expectation; `outputs.recent` and `test.read_outputs` give raw lists.
- No view of the whole path for one event in one place: RAW, WIRING, Timing summary and `outputs.recent` are four separate stores with different keys, so a person joins them by time.
- `outputs.recent` is off until the first call asks, so the output for a problem that already happened is gone.
- `threads.list` gives no queue depth and no per-event drop reason (register.rs:153).

## 2. Kinds of problem this area will have, and diagnosis today

Times are my estimates unless a source gives one; the timing table (claude/timings.md) has no kind for diagnosis work, so each is "no timing data; rough guess".

| # | Problem (likely future) | Evidence it is real | Diagnosed today by | Rough time today |
|---|---|---|---|---|
| P1 | A button does nothing in the game | the whole product; 02 S43 (unclaimed inputs read neutral and are dropped); to-do 225 line 95 lists Devices and input hands-on gaps | trace on, tick the control, read RAW then WIRING, then `outputs.recent`, then `vjoy.read`, then the game's own side (not visible) | 15-40 min, more if a second user's PC |
| P2 | Output is wrong (wrong vJoy button, hat direction, half axis, swapped axis, wrong mode) | spec 06 S195, 05 S185-S186 (hat and half axis from a button), to-do 211 mode badge | read bindings, `modes.list`, Output View, compare by eye | 10-30 min |
| P3 | Stuck or doubled output (held key never released, button pressed twice, Tempo or Double Tap firing after Stop, key release lost by Windows) | spec 06 S27, S31, S195; 06 gaps G1-G5 (line 563); 02 map G17 (lost key release, line 569 of 02 page, page numbering from my grep: `G17 | A key release lost by Windows`) | `outputs.held`, `outputs.recent` read by eye for press without release | 10-20 min |
| P4 | Input arrives late or in bursts (latency, queue wait, stalls) | Timing row exists for this (spec 01 S179); `latency_report.py` | trace Timing row, `tools/latency_report.py`, `perf.latency` | 10-15 min on this PC; on a second user's PC the person must run it |
| P5 | Dropped input events | `dropped_events` counter exists (threads.rs:26) | read the counter; cannot say which device or when | 5 min to learn "yes, some dropped", no way to name them |
| P6 | Device appears, disappears, renamed, re-enumerated after a Windows or driver update, or ids change | to-do 225 lines 95-96 (plug and unplug hands-on), audits/2026-12-20-missing-devices, 2026-12-14-unplugged-device-names.md | `devices`, `devices.info`, EVENT lines in trace, `drivers.status`, HidHide state | 20-60 min; real hardware not reproducible by agents (all tests use fake sticks, to-do 225 line 92) |
| P7 | vJoy driver errors, device not owned, keep-alive and sleep or display-off effects | spec 06 S54, S189, S192 (failing driver pauses the Run once), SSM page 12 | `vjoy.read` (owned false), trace keep-alive line, system.log | 15-30 min |
| P8 | Xbox pad not showing or wrong slot | spec 06 S99, `xbox.pads` | `xbox.pads`, `xbox.read`, ViGEmBus state | 10-20 min |
| P9 | A profile mistake: two inputs to one output, missing Logical control, unused action, wrong mode inheritance | to-do 6 (Problems panel idea, line 108), `health.list` | `health.list` for what it checks; the rest by reading the profile | 10-30 min |
| P10 | Macro or script misbehaves (timing, a failing action stops others) | spec 06 S35, `scripts.list`, plugin events | system.log, trace lines by action name; no step-by-step record of a macro | 20-60 min |
| P11 | OSC out not arriving | OSC row, `osc.recent`, `tools/osc_send.py` | OSC trace row, Monitor | 10-15 min |
| P12 | Regression: output differs after an upgrade for the same input | no tool; tests are unit tests of single actions | by hand, or by a new unit test | 30-90 min |
| P13 | Second user's PC problem that cannot be seen | Save Diagnostics exists | ask the person to tick Save Diagnostics (with trace); outputs ring and the Timing summary are in it only if they were on (unverified: whether `outputs.recent`'s ring is in the zip, not seen in HAVE.md section 3) | a day of round trips |

## 3. Proposed toolbox items

Layers: CA = control API call; TR = trace row (unticked by default; "off means off"); TM = test-mode call; SD = Save Diagnostics section; TS = tools/ script; DR = Help or doctor check. Size: small (a few hours of code and tests), medium (one to two days), large (more). These are my rough sizes; no timing data in claude/timings.md for toolbox items. Cost while unused: "zero" means one atomic load or none.

### Core toolbox now

**I1. Signal path row (a "Path" trace row): one line per ticked event with the whole path.** Joins what today are four stores: device and control, raw value, claim result, mode, the binding(s) considered with the reason each did or did not run (not claimed, wrong mode, condition false, action disabled, paused, Run edit lock), actions run, outputs written (kind, target, value), and the per-hop times of the Timing row for that event. Answers P1, P2, P4. Layer: TR (new row `path`, with a per-control tick like RAW/WIRING, `axis_rate` limit applies) plus `trace.read` already reads it. Cost unused: zero (same one-check design as S95). Risk: wiring hot path; must not allocate when off; the "why not" reasons need small additions in wiring.rs (not read; unverified how hard). Size: medium. This is the live signal path view and, with the reason field, the "why did or didn't it fire" explainer in its running form.

**I2. `binding.explain` call: dry-run explainer.** Given a device, control and optional value and mode, answers for each binding of that control in the open profile: would it fire now, and if not, which gate stops it (claim, mode, condition, pause, edit lock, plugin hold), plus what it would output. It does not run actions. Uses `inputs.read`, `claims.list`, `modes.list` data that already exist as separate calls. Layer: CA (read only). Cost unused: zero. Risk: must share the real gate code or it will drift from the Run; build it from the same function as I1's reason field, never a second copy. Size: medium. For a second user, a person can run it from gremlin-ctl or the MCP server.

**I3. Per-binding and per-output counters (`bindings.stats`).** For each binding: events seen, fired, dropped by reason (claim, mode, condition), last fired time; for each output target: writes, last value, last write time. Cheap counters kept only while a switch (`counters on`) is on; reset call. Answers P1, P3, P5 ("which device dropped events"), and finds dead bindings in long use. Layer: CA plus a Trace tab row "Counters" that prints a summary line every interval like the Timing row (trace_timing.rs:36 shows the pattern). Cost unused: zero when off. Risk: small; counters are atomics. Size: small to medium. Also fills the gap that `dropped_events` is one number (threads.rs:26).

**I4. Always-on small output journal and a "last 60 s" snapshot in Save Diagnostics.** Today `outputs.recent` is off until first asked (outputs.rs:90-:115), so the evidence of an event that already happened is gone, and a second user's bundle holds nothing about it. Proposal: a tiny always-on ring (for example the last 200 entries, only the kind, target, value, time; keys by scan code only as today, so no passwords) that is written into the Save Diagnostics zip as a new part "Recent outputs and inputs". Layer: SD plus the existing ring switched on at Run start. Cost unused: one lock and a small push per output while a Run is on, so not strictly zero; measure with `perf.latency` before and after and keep it only if the median does not move (a decision for the user, since it changes always-on cost). Risk: privacy (keys); keep scan codes only as outputs.rs:~40 documents. Size: small. This helps P13 most.

**I5. `outputs.check`: output diff against an expectation.** Call that takes a list of expected outputs ({kind, target, value or edge, within_ms, order}) and a stimulus (a list of `input.simulate` events, or `test.send_input` in test mode), runs them, then compares with the outputs ring and answers matched, missing, extra, late. Layer: CA (needs `confirm` outside test mode, like `perf.latency`, latency.rs:12). Cost unused: zero. Risk: it presses real buttons outside test mode; gate by confirm and by the same refusal as `perf.latency`. Size: medium. Used for P2, P3, P12 and as the shared engine for I6.

**I6. Record and replay of an input session.** Record: a ring of real input events (device, control, value, time since start) written to a file while a switch is on (the Input Monitor already captures events: core/src/input_monitor.rs, spec 01 line 115, so reuse its tap rather than a second one). Replay: `session.replay {file, speed, confirm}` feeds events through `input.simulate` (real run, real outputs, so confirm) or through `test.send_input` in test mode, with an optional `expect` file for I5. Uses: reproduce "it only happens after twenty minutes of flying" on any copy; regression check after an upgrade (P12) without hardware; a second user records, the developer replays. Layer: CA plus a file format (JSON lines) plus a Save Diagnostics part "Input session" when one exists. Cost unused: zero (recorder is off). Risk: recordings contain what the user pressed, but not key text typed by outputs (inputs are from sticks); still mark the file "contains your controller movements" in the README. Timing: replay is only as exact as the Windows timers; use `test.step_clock` (reference :2122) for exact timing in test mode. Size: large for the first useful version; small if limited to test mode only. I would build I1 to I5 first and I6 as a second stage, because I6 needs I5 to be worth anything.

### Core toolbox now (smaller items)

**I7. Doctor checks for this area (Help or `health.list` style, plus `doctor` call).** Cheap read-only checks that name the usual causes: a vJoy device the profile uses is not owned or missing (`vjoy.read`, drivers.status), ViGEmBus missing while an Xbox binding exists, an input claimed by an input module the Run did not start, two bindings writing the same vJoy output, a device used by the profile that is currently not plugged in, HidHide hiding a device Gremlin needs (hidhide.state), vJoy keep-alive off while displays turn off (spec 06 S54), `dropped_events` above zero, last output age (the `output.last_write_age_s()` in spec 06 S189). Each finding says what to do. Layer: DR/CA (`health.list` already has `check?`, reference :533, so new checks may be added to it rather than a new call; unverified how its checks are declared). Cost unused: zero (run on demand). Risk: low, read only. Size: small per check, medium overall. Fills P1, P6, P7, P8, P9 and is what a second user could run and send as text.

**I8. `devices.history`: device arrival and removal journal.** Persist the EVENT lines for plug, unplug, re-initialise and id changes (today EVENT lines go to the trace only while tracing is on, S95) into a small always-on file (one line per change, with name, vendor/product id, instance, time) and a call that reads it, plus a Save Diagnostics part. Answers P6 after the fact ("my stick vanished at 02:10 after Windows updated"). Layer: CA plus SD. Cost unused: nearly zero (one line per hardware change, which is rare). Risk: low; no input values in it. Size: small. Not to be confused with Tools > History, which is configuration only (memory note "History is configuration only"): this is a diagnostic log file, not a History entry.

### Later

**I9. Stuck-output watchdog (a trace row "Stuck" plus a doctor check).** While a Run is on, flag any key, mouse button, vJoy button or Xbox button held longer than N seconds (default 30, a tick option) whose source input is released, which is the signature of P3 (lost release, mode change during a hold). The trace row prints once per episode; `outputs.held` already gives the state. Needs a source link from each held output back to its input, which is a wiring change (unverified). Cost unused: zero. Size: medium. Later because I3 and I1 collect the data this needs.

**I10. Output-layer fault injection in test mode (`test.fail_output`).** Make the fake vJoy or Xbox driver fail the next N writes, or delay them, so the "failing driver pauses the Run once" rule (spec 06 S192) and its recovery can be tested without a real driver. `test.set_driver` exists for driver install state (reference :2051) but not for write failure (unverified: whether a failure mode exists in the fake driver in outputs.rs:407 area). Layer: TM. Cost unused: none (test mode only). Size: small. Later: the rule is already tested by unit tests in the spec's list.

**I11. Event storm and soak generator (`test.storm`).** Test-mode call that sends N events a second for T seconds from M fake sticks (random axes, button chatter) with a seed, then reports dropped events, queue stall episodes, `perf.latency` percentiles and memory (using the planned `perf.memory`), so every release can be checked for input-thread overload and leaks in the input path without a human. Layer: TM + a `tools/` script that runs it and prints a table (like tools/memory_parts.py which already runs steps over the pipe, HAVE.md section 8). Cost unused: none. Risk: PC load; follow the memory note "PC load limits" (one load loop at a time). Size: medium. Later because I3 (counters) gives it the numbers to read.

**I12. Queue depth and per-device rate in `threads.list`.** Add input queue depth (now and peak), events per second per device, and the last N drop reasons to the existing call. It extends an existing call's gap (register.rs:153). Layer: CA. Cost unused: one atomic add per event if kept always; make it part of the I3 counters switch if the user wants zero. Size: small.

**I13. Macro and script step trace (`macro` row).** One line per macro step and per script callback, with the step name, start time, waited time and the output it produced, so a hanging or mistimed macro (P10) is readable. Layer: TR. Cost unused: zero. Risk: touches the macro engine and plugin host (unread; unverified size). Size: medium. Later: only after the first real macro bug.

**I14. Output Views and Input Monitor "export last N seconds" button.** One click to save what the Input Monitor and Output View show as a file in the diagnostics folder. Mostly covered by I4 and I6; list only because a user, not an agent, can use a button. Layer: window. Size: small. Later.

**I15. Expected-profile regression packs (`tools/` script plus `profiles/regression/`).** A folder of small profiles each with a recorded session (I6) and expected outputs (I5); a script loads each in test mode and prints pass or fail. This is the regression guard for upgrades (P12) built from I5 and I6, not a separate engine. Layer: TS. Cost unused: none. Size: medium to build the first five. Later, after I5 and I6.

## 4. What I would not build (judged)

- A separate "live signal path window". The Path trace row (I1) already appears in the Trace tab and in `trace.read`; a new window means new QML, a new response-time budget and more screens to keep in sync with the spec. Offer it later only if the user wants a picture; the draft image would have to come first (memory note "Image first for UI changes").
- Capturing game-side state: not visible to the program (unverified for any game integration besides the Elite plugin).

## 5. Dependencies and order

1. I1 and I3 share one new hook point in wiring (the reason a binding did not run); build the reason field once and use it in I1, I2, I3 and I7. Spec: a new row means 01 S146/S148 additions and an entry in claude/program-map/13-control-api.md for each new call; the user must approve first (change control, CLAUDE.md rule 2). Not started by me.
2. I2 and I5 are read or confirm-gated calls and need only spec lines.
3. I4 and I8 change always-on behaviour (small files and a ring), so they need the user's say, and I4 needs a latency measurement with `perf.latency` before it ships.
4. I6 needs I5. I11 and I15 need I3, I5 and the planned `perf.memory`.

## 6. Proposed order

Core now: I1 (Path row), I2 (explain), I3 (counters), I4 (always-on journal in Save Diagnostics), I5 (output check), I7 (doctor checks), I8 (device journal). Then I6 (record and replay) as stage two of the core. Later: I9, I10, I11, I12, I13, I14, I15. I did not size in hours because the timing table has no data for toolbox items; the small, medium and large labels above are my guess.

End 04:13 (agent clock).
