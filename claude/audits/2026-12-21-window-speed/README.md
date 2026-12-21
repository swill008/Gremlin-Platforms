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
- vJoy Viewer: VIEWER-SPEED fixing (read once per build), 2026-12-21.
- The rest: approved 2026-12-21 ("approve as recommended", option a; decision D-WINDOW-SPEED-OWNER, program map 01 section 12). Being fixed in the window-speed batch: one per-build snapshot (`AskOnce` / `Engine::build_facts()`) for the Device Mapping Editor, Xbox page, Device Bindings page, Home cards, vJoy picker, HidHide, control API state; Live Log load added to the batch for timing. Gaps: WINDOW-SPEED in the section 10 of pages 01, 02, 03, 07 and 13.
