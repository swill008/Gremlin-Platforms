# Behaviour suite

Tests of what the program does, written so another build of the program
(the Rust port, `claude/plans/rust-port.md`, stage B "behaviour suites
moved onto the test interface") can pass them unchanged.

Each test drives the program in **test mode** (spec 13 S32-S37) from the
outside, the way another program would: it sends Test Stick inputs and
reads what reached the fake vJoy 1, keyboard and mouse. Nothing here
imports the program's code; the only Python the tests share with the
program is the control API client, `tools/gremlin_mcp/mcp_ctl_client.py`.

## Running

    python test/run_tests.py test/behaviour

The folder is one part of `test/run_tests.py` (and of CI). One program is
started for the whole session (about 4 s); each test then takes about 2 s.

If Gremlin-Platforms is already open on the PC, today's program refuses to
start a second copy, and every test here is skipped with a message saying
so: close it, or point `GREMLIN_BEHAVIOUR_PROGRAM` at a build that skips
that check.

## The program under test: `GREMLIN_BEHAVIOUR_PROGRAM`

A command line, e.g.
`GREMLIN_BEHAVIOUR_PROGRAM="C:/build/gremlin_platforms.exe"`. Empty: the Rust
program (`gremlin_app.exe`, found by `rust_program()` in `harness.py`). `--test-api` is added when
the command doesn't have it, and `GREMLIN_TEST_API=1` is set as well.

## What a program must provide (the harness contract)

1. **Start** from the command line in test mode, off-screen
   (`QT_QPA_PLATFORM=offscreen` is set; a program without Qt must show no
   window either), with `USERPROFILE` pointing at a temporary folder.
   No network: `GREMLIN_OFFLINE=1`.
2. **Read the user folder** the harness prepares: a copy of `user/`, that is
   `Gremlin Platforms/modules/Test Stick/` (the stick's input module,
   claiming every input) and `Gremlin Platforms/modules/vJoy 1/` (the vJoy 1
   output module), as the Device Library saves them (`module.json`,
   `device.json`).
3. **Open the control API** within 90 s: write
   `%USERPROFILE%/Gremlin Platforms/api/endpoint.json` and answer on its
   pipe with the protocol of `tools/gremlin_mcp/mcp_ctl_client.py` (version 1, "Allow
   control from other programs" counted as on in test mode).
4. **Answer these calls** (spec 13):
   - `run.start`, `run.stop` (answer `{"run": "running"}` on start),
   - `profile.load {path}` (a full path to a profile file),
   - `state` (`mode` is the current mode's name),
   - `test.send_input {device: "Test Stick", kind, id, value}`; answers
     `handled: true` once the input has been handled,
   - `test.read_outputs` (`vjoy["1"]`: `axes` as -1..1 by axis number,
     `buttons` as a list of the pressed ones, `hats` as `[x, y]`, `changes` as the list of every write since the last
     `test.reset`, in order: `{"kind": "axis"|"button"|"hat", "id", "value"}`
     with the new value: axis -1..1, button true/false, hat `[x, y]`; a
     repeat press of a button already down is listed again),
   - `test.step_clock {ms}` (moves the program's clock),
   - `test.reset`.
5. **Provide the fake devices**: one stick "Test Stick" (device id
   `7e570001-0001-7e57-7e57-000000000001`, 6 axes, 64 buttons, 2 hats) and
   vJoy 1.
6. **Read the profiles** in `profiles/`, in the profile format of today's
   program (`<profile version="17">`).

Between tests the harness stops the Run, puts the stick inputs the test
moved back at rest (axes 0, hats centred, buttons up) while the Run is
stopped, loads the next profile (a copy in a temporary folder), calls
`test.reset` and starts the Run.

## Adding a scenario

1. Put the profile in `profiles/`: inputs on the Test Stick's device id,
   outputs with Map to vJoy on vJoy 1 (or Map to Keyboard, read from
   `outputs()["keyboard"]`). The pilot's profiles are the ones in
   `test/action_interaction/profiles/` with the Logical Device swapped:
   inputs 1-4 stay 1-4 on the Test Stick, Logical Device outputs 11-14
   became vJoy 1 outputs 1-4.
2. Write a `test_*.py` here using the `gremlin` fixture (`harness.Gremlin`):
   `load(name, changes=None)` (`changes` edits action properties in the
   copy: `{action id: {property: value}}`), `press`, `release`, `tap`,
   `axis_in`, `hat_in`, `tap_hat`, `step(ms)`, and the reads `button`,
   `buttons`, `axis`, `hat`, `mode`, `outputs`.
3. Check behaviour through outputs only. Timing goes through `step(ms)`,
   never a real wait.

## Ported so far

| Here | From test/action_interaction/ | Notes |
|---|---|---|
| `test_basics.py` | `test_basics.py` | `test_button_advanced`'s tap half; its 2 s hold is a press and a release, as in `test_simple` |
| `test_split_axis.py` | `test_split_axis.py` | all |
| `test_merge_axis.py` | `test_merge_axis.py` | all 6 operations, the operation set in the profile copy |
| `test_hat_to_buttons.py` | `test_hat_to_buttons.py` | "no further event" read as "no button down" |
| `test_chain.py` | `test_chain.py` | all 3; Chain reads the program's clock, so its timeout is stepped |
| `test_modes.py` | `test_modes.py` | all but `test_switching_to_a_mode_the_profile_does_not_have_is_ignored` (it switches the mode from inside the program; no call does that) |
| `test_condition.py` | `test_condition.py` | `test_basic`, `test_release_during`, `test_current_input`; the condition reads Test Stick button 2 (checked, works) |
| `test_pause_resume.py` | `test_pause_resume.py` | all 3; the pause is read from a probe remap (button 4 to vJoy button 4), as `state` has no paused field |
| `test_axis_delta.py` | `test_axis_delta.py` | all 6; the 50 ms pulse release is stepped |
| `test_treat_as_button.py` | `test_treat_as_button.py` | all 4 |
| `test_map_to_keyboard.py` | `test_map_to_keyboard.py` | single key, combination, sequential; keys read by scan code from `test.read_outputs` |
| `test_tempo.py`, `test_double_tap.py`, `test_double_tap_tempo.py`, `test_smart_toggle.py` | same names | all; profile thresholds kept; pulses read as states over 10 ms steps (`timed.watch`) |
| `test_button_auto_release.py` | same | all |
| `test_condition_tempo.py` | `test_condition.py::test_condition_with_tempo` | `condition_tempo.xml` is that test's part of condition.xml |
| `test_macro.py`, `test_macro_scheduling.py` | same | all written; xfail until macro waits follow `test.step_clock` (being fixed); the Count restart can't be read from state alone |

| `test_response_curve.py` | new | Piecewise Linear, Cubic Spline, inverted, deadzones |
| `test_axis_sensitivity.py` | new | S152 formulas, Center and One end, clamping on load |
| `test_dual_axis_deadzone.py` | new | inner circle, outer square |
| `test_map_to_vjoy.py` | new | axis Absolute and Relative, button, Invert activation, hat |
| `test_map_to_xbox.py` | new | buttons, sticks, triggers, D-pad |
| `test_map_to_mouse.py` | new | buttons, X buttons, wheel, axis/button/hat motion stepped 10 ms at a time |
| `test_change_mode.py` | new | per-mode bindings, inheritance, Switch to the current mode, Cycle from outside the list, release after a mode change (06 S38) |
| `test_map_to_logical_device.py` | new | button, axis, hat, inverted button, unbound control; the second hop is waited for by stepping the clock |
| `test_load_profile.py` | new | switch during a Run, the new profile runs, a missing file leaves the Run |
| `test_description_reference.py` | new | Description changes no output; one action on two inputs (what Reference makes) |
| `test_own_keys_and_stop_rest.py` | new | a key the program sends comes back as keyboard input (`profiles/key_loopback.xml`); Stop rests vJoy through recorded writes, which appear in `changes` |
| `test_health.py` | new (W-MAP30) | the Health count in `state` (`avjoy_map_to_vjoy.xml`): a profile whose outputs are all there has no problems; a binding to a vJoy that is not there is counted; a button the vJoy lacks is counted; opening a good profile clears the count; 4 tests |
| `test_state.py` | new | the `state` keys in Python's order, and Screen Saver Mode off; 2 tests |
| `test_scripts.py` | new (G-APP, 2026-12-11) | a profile's `<script>` callbacks drive vJoy and switch the mode, and a periodic callback runs on the clock (`profiles/script_callbacks.xml`, `scripts/follow_and_tick.py`); W-MAP30 adds the selection index, the hat direction, the macros (toggled from a script, and run without an input callback), a vJoy axis written by its place in the axis list, a periodic function registered twice keeping the later one, the script folder on `sys.path` when a script fails, a script still failing at Run leaving its folder off `sys.path`, and a retry at Run (its top-level code runs twice); 12 tests (new profiles `script_gaps.xml`, `script_periodic_macro.xml`, `script_linear_axis.xml`; scripts `script_gaps.py` and the others in `scripts/`) |

## Not ported

- Run Command (it would start a real program); Play Sound, Text to Speech (no captured output in test mode); Send OSC (OSC is off in test mode); Map to Logical Device in Relative mode.

- `test_basics.py::test_button_advanced` with a real hold time (its tap half is ported).
- `test_modes.py::test_switching_to_a_mode_the_profile_does_not_have_is_ignored`: no call switches the mode from inside the program.

## Running on a PC where the program is open

The second-copy check stops a test-mode program while the user's own copy
is open, so the suite skips. To run it anyway, point
`GREMLIN_BEHAVIOUR_PROGRAM` at a wrapper that skips that check, started
with the full path of the Poetry environment's `python.exe` (a bare
`python` lacks the program's dependencies and exits 1 with no output).

`test_infrastructure.py` tests the old in-process harness itself and has no
counterpart here.
