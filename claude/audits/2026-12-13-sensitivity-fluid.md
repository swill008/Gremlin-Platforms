# Sensitivity window: live preview not fluid, "very sensitive" (SENS-FLUID, 2026-12-13)

User finding (early look, batch-2 build): in the Sensitivity window opened on VKBsim Gladiator
EVO OT L · X Rotation (the twist axis), the live preview follows the axis, but "it is not fluid
and very sensitive".

Read-only study, 07:02-07:09. Python read from branch `Gremlin-Platforms`, Rust from `fu21-j3`.
Builds on `2026-12-13-sensitivity-live-input.md` (SENS-INPUT), which traced the feed hop by hop.

## Summary

1. **Not fluid: verified cause, and it is not in the Sensitivity window.** In the Rust program the
   driver's events wait in a queue until the engine's pump thread wakes, and nothing wakes it when
   dill sends an event. It wakes on its own only every `PUMP_IDLE` = 100 ms. So every axis event
   reaches the program in batches, about 10 times a second, and the window shows about 10 steps a
   second. Python handled each dill event when it arrived. The same delay applies to everything
   behind the pump: the Run's input (up to 100 ms of added delay to every mapped input), the row
   highlight, Record Inputs and the Input Viewer. The Sensitivity window's own code (33 ms timer,
   last value wins, no animation) is the same in both programs.
2. **"Very sensitive": no code difference found.** The window shows the same quantity in both
   programs: the axis value calibrated by the input module (here the default DirectInput curve,
   because the module file has no calibration), clamped to -1..1, with the same curve applied for
   Output. **Unverified:** the most likely reason it feels too sensitive is the 100 ms batching.
   Each step shows the whole movement of the last 100 ms, so small twists show as jumps. Check
   again after the fix for 1. If it still feels too sensitive, the twist axis needs calibrating in
   the input module (the same in Python).

## 1. Fluidity, step by step

| Step | Python (`Gremlin-Platforms`) | Rust (`fu21-j3`) | Same? |
|---|---|---|---|
| Driver callback | `event_handler.py:207-212` sets `dill.DILL.set_input_event_callback(self._joystick_event_handler)`. `:214-262` calibrates and emits `joystick_event` **from the dill callback, per event** | `drivers/src/source.rs:112-125` sets `events::on_input_event`. That callback only does `queue.push` (`drivers/src/events.rs:115-139`). **No wake** | **No** |
| Getting to the program | Qt signal: `InputModuleRuntime._on_hid` (`modules/runtime.py:248-269`), then `.event`, queued to the window's thread, per event | Pump thread `app/src/test_mode.rs:1777-1812`: `engine.pump()` then `wake.wait_timeout(PUMP_IDLE)` (`:1803`). `PUMP_IDLE` = 100 ms (`:88-90`, whose comment says "it is woken at once by each input"). The only `pump_wake.set()` callers are test-mode `input` (`:2026`), `wait_listed` (`:2047`), shutdown (`:1090`) and tests (`:4080`, `:4337`, `:4388`, `:4466`). The real dill queue is made at `:636-637` (`source.start(queue)`), and its sender holds no wake | **No: batches every ~100 ms** |
| Real program uses this pump | n/a | `app/src/runtime/drivers.rs:178-200` (`DillSource::new(dill)`) goes into `Engine::over` and then `build` (`test_mode.rs:595-637`). This is the same engine and pump as test mode | |
| Pump to window | n/a | `pump` (`test_mode.rs:1843-1882`) drains everything queued, then module listeners. The hub posts each event to the main thread (`ui/src/sensitivity_world/side.rs:262-275`). There is no dropping and no bounded queue (main posts; the driver queue holds 10 000 events, `test_mode.rs:75`) | per event, yes |
| Window filter and timer | `_on_event` (`sensitivity_window.py:1584-1615`): last value in `_live_pending`. The single-shot timer is started only when it is not active (`:1613-1614`). Interval 33 ms (`:263-267`). `_flush_live` `:1617-1623` | `hear` (`side.rs:497-524`) calls `heardAxis`. `heard_axis` (`sensitivity_model.rs:1510-1525`) stores the last value and starts the "live" timer only when it is not active. `start_timer` (`side.rs:443-472`) is a `clock.call_after` single shot of `LIVE_MS` = 33 ms (`side.rs:22`). `fire` (`:476-493`) runs on the main thread. `flush_live` (`sensitivity_model.rs:1497-1502`) | **Yes** |
| QML | `qml/SensitivityWindowGraph.qml`: dot `_dotX` from `liveValue`, no `Behavior`/animation | `git diff Gremlin-Platforms fu21-j3 -- qml/SensitivityWindowGraph.qml` is empty. `SensitivityWindow.qml` differs only in how the model is made (`Gremlin.Backend` import, `SensitivityWindowModel {}`) | **Yes** |

So in Python the dot moved up to about 30 times a second (one repaint per 33 ms while the stick
moves). In Rust it moves in bursts of about 10 a second. When a pump pass delivers a burst, the
33 ms timer starts on the first event of the burst and fires after the rest have arrived, so it
shows the burst's last value. Tests did not catch this because test mode's `input` sets
`pump_wake` itself (`test_mode.rs:2025-2026`), so no test sends an event through the real
callback path without that wake.

## 2. "Very sensitive": the value shown

| Item | Python | Rust | Same? |
|---|---|---|---|
| Value in the event | `_apply_calibration` (`event_handler.py:509-532`): the module's curve, else `util.with_default_center_calibration` (-32768, 0, 0, 32767; `util.py:675-677`) | `to_event` (`test_mode.rs:159-185`) to `InputModules::calibrate` (`core/src/modules.rs:1644-1648`) to `Calibrations::apply`/`curve` (`:404-423`): the module's curve, else the older settings' curve, else `Curve::default()` = (-32768, 0, 0, 32767, centre) (`:277-288`). `Curve::apply` (`:329-345`) is `with_center_calibration`/`no_center_calibration`, and the `curves_calibrate_as_python_does` test is at `:2812` | **Yes** |
| This stick's calibration | The module file `early_profile/Gremlin Platforms/modules/VKBsim Gladiator EVO OT L/module.json` has no `calibration` key (claims axes 1-6), so the default curve is used in both | | same |
| Window clamp | `max(-1, min(1, value))` (`:1612`) | `value.clamp(-1.0, 1.0)` (`side.rs:516-521`) and again `py_max/py_min` (`sensitivity_model.rs:1512`) | **Yes** |
| Output and percent | `outputNow` = `_curve_value(curve)(self._live)` (`sensitivity_window.py:782-789`), `percent()` in QML | Ported model. The golden tests from the frozen Python model (`ui/src/sensitivity_window/testdata/golden.json`) hold 49 states with a non-NaN `outputNow`. The QML `percent()` is the same file (`SensitivityWindowGraph.qml:120-127`) | **Yes** (by the parity tests; not re-derived here) |
| Deadzone | Not applied in the window (only the curve's own shape) | same | same |

No difference was found. The "very sensitive" feel is **unverified**. The likely reasons are
(a) the 100 ms steps from section 1, and (b) the twist axis being uncalibrated, so its short
physical travel maps to the full -1..1 (the same in Python).

## 3. Live evidence (read only, 07:03-07:04)

- `state`: run stopped, profile "test profile Gremlin Platforms.xml", tracing off.
- `windows`: only the main window and a hidden Input Tester. **The Sensitivity window is closed
  now**, so the dot's steps could not be read. The SENS-INPUT reads at 06:54 and 06:58 had it open
  at "0 %" with the stick at rest.
- `log`: no Sensitivity or pump errors. The only error is the known TMP-83 line.
- The 100 ms batching is verified from the code above, not from a live read. A live check: open
  Sensitivity… on the row, twist steadily, and read `window read <title> details` in quick
  succession. The Stick % should change in steps about 100 ms apart (the reads themselves are too
  slow to time this well. The trace log's timing probes, `trace_timing`, would show it, but turning
  tracing on is a change, so it was not done).

## Fix (matches Python: each driver event handled as it arrives)

1. **Wake the pump for every driver event.**
   - a) (recommended) The pump thread waits on the driver queue itself: `receiver.recv_timeout(PUMP_IDLE)`
     instead of `wake.wait_timeout(PUMP_IDLE)` (`test_mode.rs:1789-1803`). It handles that event,
     then drains the rest as today. The dill thread keeps doing only a `try_send` (AGENTS.md "the
     dill callback only enqueues"). Calls that set `pump_wake` without queueing (`wait_listed`,
     the `told` turn, shutdown) then wait up to 100 ms, as an idle pump does today. Either keep a
     short wait for them (for example look at `pump_wake` every 10 ms), or have them queue a no-op
     item. Add a real-path test: an event pushed through `events::on_input_event` with an
     installed queue (no `pump_wake.set()`) reaches a module listener well under 100 ms. That test
     fails on today's code. Fix the `PUMP_IDLE` comment. Effort: 5-10 min (timings.md: Rust port
     agent).
   - b) Give the queue a wake: `events::install` also takes the engine's `pump_wake`, and `enqueue`
     sets it after `push`. Smaller change, but the dill thread then takes the signal's mutex and
     notifies a condvar on every event. That is short, and lighter than Python's Qt emit from that
     thread, but it is more than "only enqueues". Same test. Effort: 5-10 min (timings.md: Rust
     port agent).
   - Not recommended: lowering `PUMP_IDLE` to a few ms (constant polling, and it is still a delay).
2. **After 1, recheck "very sensitive" with the user** (no code). If it still feels too
   sensitive, calibrate the twist axis in the module's calibration (Python behaves the same). No
   timing data; rough guess 2-3 min for the live check.
3. **Design choice for the user (better than Python, a spec change, needs the user's yes):** smooth
   the dot in QML with a short `Behavior on` x/y (`NumberAnimation`, about 30-50 ms), or show
   updates at the screen's refresh instead of the 33 ms timer. Python had neither. Trade-off: it
   looks smoother, but the dot lags the real value by the animation time. Effort: 3-8 min
   (timings.md: agent fix) plus spec 3-8 min (timings.md: agent docs).

Note for the lead: fix 1 also removes up to 100 ms of added delay from every input in a Run
(mapped axes, buttons and hats all go through the same pump to `input.deliver`). That is a
program-wide latency gap, not only a Sensitivity issue, and it belongs on the map pages for the
engine and drivers (section 10 known gaps) when the fix is planned.
