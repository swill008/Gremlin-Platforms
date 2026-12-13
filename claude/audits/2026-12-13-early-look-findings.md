# Early look of the Rust program (2026-12-13)

The user tried the batch-2 build (fu21-b2 2528e722d) on the side monitor: normal mode, real hooks, temp USERPROFILE (scratchpad/early_profile). Each finding: what the user saw, the verified cause, the fix and its branch.

| # | Seen by the user | Verified cause | Fix |
|---|---|---|---|
| 1 | Tracing on, but no red frame / warning on screen (01 S110, S147) | `qml/DebugFrame.qml` and its model exist and follow tracing, but nothing in the Rust program adds the frame to the windows; Python's `gremlin/ui/debug_mode.py` `DebugFrameAdder` did (coverage map missed it) | DEBUG-FRAME (fu21-debugframe): port the adder and `hidden_frames` |

Startup log (lead): one false ERROR "TODO (TMP-83) ... profile_qml::install" (stale line; deleted by MAPPER, batch 4).
| 1b | (lead, live via gremlin_ctl with USERPROFILE=early_profile) state says tracing: yes; the main window read has no DEBUG badge/frame item (only the Debug menu button) | confirms #1 | — |
Note: the gremlin MCP server cannot reach the early-look program because it reads the control key from the real USERPROFILE; gremlin_ctl with USERPROFILE set to the temp folder works.
| 2 | Sensitivity window does not capture control stick input when opened | Not found in code: the feed is wired as in Python (claude/audits/2026-12-13-sensitivity-live-input.md). Live read: window open on VKBsim Gladiator EVO OT L · X Rotation, Stick 0 %. Python and Rust follow only the row's own axis; likely another axis was moved (unverified) | Closed: user checked, the window follows its own axis as intended (2026-12-13) |
| 3 | Device Bindings: moving a control highlights the row's edge, not the whole row as in Python | The whole-row fill (`ControlTree.qml` `ledOn`) and the axis bar read `DeviceLiveState`; Python feeds it from the input module (`rust_install._viewer_state_forward`, `viewer_run_changed`), the Rust program never did. The edge is the jump flash, which works | HL-ROW (fu21-hlrow 747dcf696 + vJoy Viewer feed) |
| 4 | Moving a control does not animate its value slider (the row edge does light) | Same cause as 3 (the axis bar reads `DeviceLiveState`) | HL-ROW |
| 5 | Sensitivity window: the live dot/value is not fluid (jumpy) and feels very sensitive | The engine's input pump only wakes every 100 ms in the real program: dill's callback enqueues but nothing wakes the pump (`drivers/src/events.rs:115-139`, `app/src/test_mode.rs:88-90, 1777-1812`); Python emits each event at once. Adds up to 100 ms to every input (Run, highlight, Record Inputs, Sensitivity). Values are calibrated the same as Python | PUMP-WAKE (pump waits on the driver queue itself) |
| 1c | (lead, live, batch 4 build 31773a31a) tracing: yes; the main window now holds item gremlinDebugFrame over the whole window (0,0 1636x1141) and the DEBUG badge text | finding 1 FIXED, confirmed live | — |
| 6 | The program stopped responding at 07:33:34 (batch 4 build; tracing on) | Blocked, not looping (CPU flat). ~6/s 'No parameter with key (calibration ...)' ERROR lines from 07:26 (8,984; log rotated), stopping at the same second: likely a deadlock around the new log-when-made errors (lead's lead, unverified). Dump: scratchpad/hang_0735 | HANG investigating. User: at the time they started a video and ran a program to change the audio output device |
