# GAP06: page 06 (runtime and outputs), section 10 gap audit, 2026-12-11

Every gap on `claude/program-map/06-runtime-outputs.md` section 10 that was still open, checked against today's code. Closed gaps (marked done, fixed, closed or won't fix) were skipped. Totals: 1 VALID, 5 FIXED, 4 STALE, 4 USER, 0 UNPROVEN. G17 and THR-IMPORT-DELAY were changed from VALID to STALE by the lead's decision (not faults: by design).

### 06 G14 — Clock rule not followed in mouse, audio, script timers, vJoy wrapper, pulses, output layer
Verdict: FIXED
Proof: catch-up batch 3 (ae635492) changed `audio_player.py`, `modules/output.py`, `user_script.py` and `vjoy/vjoy.py`. Every named place now reads `gremlin.clock`: `sendinput.py:330-353` (`clock.monotonic()`, `clock.sleep`), `audio_player.py:228` `clock.sleep(0.01)`, `user_script.py:245-274`, `vjoy/vjoy.py:521` and `:914` `clock.sleep(0.05)`, `modules/output.py:82`, `:121` and `:368`. Pulses go through `run_scope.timer("pulse release", ...)` (`base_classes.py:752`). A search of these files for `time.time(`, `time.sleep(`, `time.monotonic(` and `time.perf_counter(` finds nothing.

### 06 G17 — TTSManager.stop leaves the engine alive across Runs
Verdict: STALE (lead decision 2026-12-11: not a fault, by design; section 6 row "TTS engine" says "`stop()` stops speech; the engine stays", and S105 keeps the engine on the main thread)
Proof: `gremlin/tts.py:107-117`: `stop` sets `_running = False`, clears the queue and calls `self._engine.stop()`. The engine and its `stateChanged` link are released only in `close` at exit (`tts.py:119-128`).

### 06 G18 — Test plan rows TB-02 and W-06..09 use the old words
Verdict: FIXED
Proof: GL-220, batch 3 (ae635492). `claude/test-plan.md:78` TB-02 reads "Run starts the profile and Stop stops it; the bottom bar shows Running / Stopped" (reworded, GL-220), and `:91` reads "~~W-06..09~~ Retired (GL-220, 09 Q17)". Test: `test_batch3_C1.py::test_test_plan_rows_are_current` (09 Q17 row in `claude/final-test-plan/09-osc-sound-misc.md:113`).

### 06 THR-QUICK-STOP — A quick Stop / Run / Stop can make the status flicker
Verdict: VALID (cosmetic)
Proof: `gremlin/ui/backend.py:710-713`: Stop sets `self._starting = False` at once. `:723-731`: `_on_run_started`, coming from the earlier Run, still emits `activityChanged`. `gremlinActive` (`:677-678`) returns the live `self.runner.is_running()`. So the status shown depends on when the queued Run and Stop finish on the input thread.

### 06 THR-IMPORT-DELAY — Script import and file reads delay the Run start
Verdict: STALE (lead decision 2026-12-11: not a fault, by design; D-06-INPUT-THREAD, S100 and S102)
Proof: `gremlin/code_runner.py:915-918`: `RunControl.start` calls `threads.assert_input("RunControl.start")` and runs `CodeRunner.start`, which imports the scripts at `:556` (`self._setup_user_scripts()`) and starts OSC feedback at `:626`. The status reads Starting until `runStarted` comes back (`backend.py:692-701`).

### 06 THR-NO-UI-PAUSE — The window has no Pause button
Verdict: USER
Proof: spec S102 (06, line 403) says "the window has no Pause button; Pause and Resume are the action's". The code matches the spec: `qml/Main.qml:2325` only appends " (Paused)". Adding a button would change the spec, so only the user can ask for it.

### 06 To-do 48 — vJoy loopback stand-in for the integration tests
Verdict: STALE
Proof: the user closed to-do 48 on 2026-10-12 without a build (e84790ac: "48. DONE (user 2026-10-12)"). The to-do audit (4a806a7d, `claude/audits/2026-12-11-todo-audit/part-B.md:115-117`) removed it. `test/integration/conftest.py:43-51` still skips these tests unless `GREMLIN_REAL_VJOY=1`, so this is a closed choice, not an open concern.

### 06 AU-117 — Other Run/Stop leftovers (macro key, vJoy relative loop, script keys, Logical Device values)
Verdict: FIXED
Proof: the page's own gaps G2 (GL-048), G3 (GL-049 `run_scope.hold`), G4 (GL-048) and G5 (GL-050) are done. Stop's stages in `gremlin/run_scope.py:34-44` cover them: END_WORK (macros and loops), RELEASE_HELD (keys and mouse buttons) and NEUTRAL (Logical Device values, `code_runner.py:680`).

### 06 AU-64 — Suspected races; the 1 s output-claims block
Verdict: FIXED
Proof: `gremlin/modules/output.py:129-140`: when `registry.outputs()` fails, the code says "Keep the last good claims (an empty list blocked every vJoy output, 06 RB16)" and returns (G9, GL-083). The races it named are fixed as G15 (GL-059: `VJoyProxy._lock`, `logical_device._VALUE_LOCK`).

### 06 AU-119 — Tests that wait a fixed short time
Verdict: VALID (the remaining part)
Proof: `test/unit/test_osc_run.py:184` `_wait(150)`, `:241` `_wait(50)`, `:278` `_wait(80)  # kept: the same value must NOT pulse`. The macro waits were not recounted.

### 06 APP5 — The OSC listener opens a LAN port on every Run
Verdict: FIXED
Proof: d7eaa746 ("OSC as an internal device") added `_needs_port`. `gremlin/osc.py:880-887` returns `self._always or self._learn or bool(self._holders) or (self._running and self._uses_osc)`, and `:1056` sets `self._uses_osc = profile_uses_osc()`. So a Run opens the port only when the profile uses OSC inputs, or when the user has turned on "Listen for OSC messages". The default host is `127.0.0.1` (`osc.py:45`). Test: `test_osc_run.py::test_run_opens_port_only_when_profile_uses_osc_inputs` (line 350).

### 06 "Things nothing owns" — Logical Device values have no reset owner
Verdict: STALE
Proof: `gremlin/logical_device.py:536-540`: `reset_values`, "Every input back to neutral ... at Stop, so the next Run starts from rest (decision R1, 06 S85)". Stop's NEUTRAL stage runs it (`gremlin/code_runner.py:680` `on(stage.NEUTRAL, "Logical Device", self._logical_device_neutral)`, `:731-736`). Not resetting at profile load is decision D-04-LD-FILE.

### 06 KEEPALIVE-OPTION — Not yet tried on the user's PC
Verdict: USER
Proof: needs a live check on the user's PC, with an older vJoy and with vJoy 2.2.2. The code exists (`gremlin/modules/output.py:66-69`, keep-alive state).

### 06 DRV-2 — Tools › Drivers not yet tested on real drivers
Verdict: USER
Proof: needs real drivers and the real helper on the user's PC. `gremlin/ui/drivers_model.py`, `qml/WindowDrivers.qml`, `qml/DialogDriverPrompt.qml` and `qml/XboxDriverCheck.qml` exist.

### 06 TRACE-ADDITIONS-06 — Built, not tried on the user's PC
Verdict: USER
Proof: needs a live try on the user's PC. The code exists: `gremlin/modules/output.py:85` `def last_write_age_s()` and `gremlin/trace.py:1115` `def vjoy_keep_alive`.
