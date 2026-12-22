# Window open times and repeated slow questions (2026-12-21)

The user asked (17:20): "it seems to take quite a while for vjoy viewer to launch. can you check the times?", then "check each window to see if we do the same elsewhere".

## Measured (installed 2.0.7 dev build, user's PC, Run going, Response Times trace, 17:30)
`window-times-trace.txt` holds the raw lines. On screen after ("First paint"):
- Live Log 2.8 s (2.5 s of start-up code with no step inside, so the cause is not named yet).
- vJoy Viewer 1.9 s: about 15,700 "List the vJoy devices" calls per open (10,448 inside "List the device's mapped inputs").
- Device Mapping Editor 1.1 s (map card 375 ms, QML 167 ms, about 320 ms untimed).
- Help 0.48 s (QML 347 ms); HidHide 0.45 s (Ask HidHide 227 ms).
- Device Pack, Device Library, Module Setup 0.29-0.33 s; Options, What's New 0.26-0.27 s; the rest 0.11-0.19 s or under 0.1 s.

## Code audit (AUDIT-REPEAT, read-only, costs estimated from code)
Shared cause: `EngineFacts::ask` (app/src/test_mode/facts.rs:186-191) calls `engine.health_facts()` for every question, and that enumerates every joystick (`source.devices()`, engine_calls.rs:64-74, untimed). `vjoy_driver_ids` also calls `DllVJoy::layout` (about 10 driver calls, untimed). `AskOnce` (core/src/usages/ask_once.rs) does not cache `plugged`, `file_accessible`, `device_ids`, and is used only in `iter_usages` and `library_contents`.
Ranked:
1. Per-input `item_usages_alone` with the raw facts: Device Mapping Editor (3-5 per-input passes per card, profile cloned per call), Xbox page, Device Bindings page. Fix: one batch call with one `AskOnce` per build.
2. Home / Module Setup cards: three usage walks per refresh (`wires`, `cant_send_bindings`, `vjoy_uses`), about 5 module.json reads and picture probes per card. Fix: one walk, per-build doc and photo map.
3. vJoy picker (`OutputModuleDevices`) per action editor: a forced module-folder scan plus about 90 driver calls per vJoy module, again on every `cantSendChanged`. Fix: a port-owned snapshot.
4. HidHide window: a photo stack per HID row (`photos.begin()` is empty), `reset_available` and two process snapshots per reload, untimed.
5. Control API `state` / `broken_count_of`: no `AskOnce`.
6. `device_name`: copies the profile device list and may run `modules::read_folders` per call.
7. `AskOnce` gaps (`file_accessible`, `plugged`, `device_ids`).
8. Smaller: Library rows read module.json per row; the Xbox page's pad count; the Drivers and Options windows untimed.
Untimed open paths: Home cards, HidHide reload, the vJoy picker, the Xbox window, the Device Bindings page, the Drivers and Options windows, Screen Saver refreshes, the control API `state`.

## Status
Fixed in the window-speed batch, built 2026-12-21; re-timed numbers to follow. Decision D-WINDOW-SPEED-OWNER (program map 01 section 12); the five WINDOW-SPEED gaps on pages 01, 02, 03, 07 and 13 are struck as closed.

Fixed:
- Findings 1-8: `AskOnce` is the one per-build owner of the device answers (`Engine::build_facts()`); the Device Mapping Editor, Xbox page and Device Bindings page take one batch of usages per build (`item_usages_for`); Home and Module Setup cards make one usage walk and one module read per card; the vJoy picker reads once per build; HidHide reads photos and the process list once per reload; the control API `state` and the Health count use the snapshot; `device_name` and the `AskOnce` gaps (`plugged`, `file_accessible`, `device_ids`) are closed.
- vJoy Viewer: one facts snapshot per list build (VIEWER-SPEED).
- Follow-ups 227-230 and two more found on the way: Device Bindings rows share one snapshot per page build (227); the Home card picture reuses the build's module read (228); the vJoy picker reads the module claims once per build (229); the Health count in `state` uses one snapshot (230); the picker reads the OSC file once per build (FU-231, fixed at once, no to-do entry); a claims refresh lists the vJoy driver once (FU-232, no to-do entry). To-do 231 is a different item: the shim window-tools tests that stall under load.
- Live Log: the Debug view draws once on open and hidden tabs wait; a growing log file adds only its new rows; Live's new rows no longer show twice (LIVE-DUP).
- Three new Response Times rows (Device answers per build, Lists and cards, Live Log) time these steps; unticked by default.

Still open: the shim window-tools tests stall when run beside heavy builds (the lead's to-do).

## Re-timed after the fixes (installed dev build, user's PC, 19:04-19:06; Run stopped this time, it was going at 17:30)
On screen after ("First paint"), before -> after:
- vJoy Viewer 1,866 ms -> 373 ms ("List the device's mapped inputs" 893 ms in 12 calls -> 64 ms; "List the vJoy devices" no longer slow enough to show).
- Live Log 2,788 ms -> 232 ms (start-up code 2,519 ms -> 81 ms; no more "Not responding").
- Device Mapping Editor 1,124 ms -> 488 ms (map card 375 -> 66 ms).
- Help 475 -> 172 ms; HidHide 447 -> 395 ms (Ask HidHide 223 ms remains: one driver call); Device Library 319 -> 222 ms; Device Pack 330 -> 183 ms; Module Setup 290 -> 151 ms; Options 266 -> 145 ms; What's New 258 -> 220 ms; the rest 100-180 ms.
Raw lines: window-times-after-trace.txt.
