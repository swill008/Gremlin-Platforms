# Early look of the Rust program (2026-12-13)

The user tried the batch-2 build (fu21-b2 2528e722d) on the side monitor: normal mode, real hooks, temp USERPROFILE (scratchpad/early_profile). Each finding: what the user saw, the verified cause, the fix and its branch.

| # | Seen by the user | Verified cause | Fix |
|---|---|---|---|
| 1 | Tracing on, but no red frame / warning on screen (01 S110, S147) | `qml/DebugFrame.qml` and its model exist and follow tracing, but nothing in the Rust program adds the frame to the windows; Python's `gremlin/ui/debug_mode.py` `DebugFrameAdder` did (coverage map missed it) | DEBUG-FRAME (fu21-debugframe): port the adder and `hidden_frames` |

Startup log (lead): one false ERROR "TODO (TMP-83) ... profile_qml::install" (stale line; deleted by MAPPER, batch 4).
