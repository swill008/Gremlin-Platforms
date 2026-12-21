# Which thread each input's claim check runs on (06 S100), 2026-12-21

Read-only trace of act/stage2 (after the port clean-up merges), started because TESTS15 found
that the joystick claim check does not run on the input thread as 06 S100 says. The lead
spot-checked the key facts (real mode builds the same Engine: runtime/mod.rs:404,
shell/program.rs:365-372; the dill callback only enqueues: drivers/src/events.rs:148;
`input.simulate` calls `feed_input`: test_mode/live.rs:393).

| Input kind | Arrives on | Claim check (thread) | Hand-off to the input thread | Matches S100? |
|---|---|---|---|---|
| Joystick from the driver | dill callback thread, then the pump thread (`engine_pump.rs:16`) | `engine_pump.rs:135` → `modules/input.rs:161`, **pump thread** | `engine_pump.rs:143` `deliver` | **no** |
| Joystick from the control API `input.simulate` | control API thread | `engine_pump.rs:135`, **control API thread** | `engine_pump.rs:143` | **no** (and it can race the pump for arrival order) |
| Keyboard | keyboard hook thread (`event_hook.rs:449`), woken to the input thread | `engine_pump.rs:263`, input thread | `test_mode.rs:592` `call`; dispatch `engine_pump.rs:281` | yes |
| Mouse | mouse hook thread (`event_hook.rs:498`), drained on the input thread | none; never enters the wiring (listeners/recorder only) | `hook_host.rs:297` | n/a |
| OSC | osc_net listener, then the OSC manager thread | none (OSC is always forwarded, `gate.rs:80-87`) | `osc_host.rs:1336` `call` → `deliver_now` | yes |
| Axis refresh (Run start, mode change) | input thread | `axis_refresh.rs:60`, input thread | already there | yes |
| Logical Device, macro Joystick step, virtual buttons | input thread (inside an action) | none | inline (`wiring/dispatch.rs:82, 510`) | yes |
| Unplugged-stick releases | device-list timer thread | none | `engine_devices.rs:302,312` `deliver` | handed off; whether a check is intended is not verified |
| `test.send_input` key / mouse | control API thread → `call_wait` | key: input thread | `engine_pump.rs:455/471` | yes |

Not verified: whether a claim check is intended for unplug releases and for a macro's
Joystick step (Python and the spec say nothing explicit); the control API server's thread for
`input.simulate` (server.rs).
