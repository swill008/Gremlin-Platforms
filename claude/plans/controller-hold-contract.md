# Controller hold (12 S7b, D-12-CONTROLLER-HOLD) — build contract, 2026-11-26

Spec: claude/program-map/12-screen-saver-mode.md S7b. Release held: commit
locally only, no push, no CI, no release.

## A. `gremlin/controller_activity.py` (new; agent CA)

```python
MOVEMENT_DEFAULT_PCT = 5; MOVEMENT_MIN_PCT = 1; MOVEMENT_MAX_PCT = 50
HOLD_DEFAULT_S = 300; HOLD_MIN_S = 60; HOLD_MAX_S = 3600
WINDOW_S = 1.0

class ControllerActivity:
    def __init__(self, now: Callable[[], float] = clock.monotonic) -> None
    def configure(self, *, movement_pct: int, hold_s: int) -> None   # clamps
    def set_ignored(self, windows_ids: Iterable[str]) -> None
        # Devices-tab instance ids ("HID\\VID_28DE&PID_1142&MI_02\\..."):
        # a DILL device whose vendor_id/product_id match a VID_/PID_ pair is ignored.
    def note_axis(self, device: str, axis: int, value: float, name: str) -> None
        # value -1..1. O(1): per (device, axis) anchor (t0, v0); counts when
        # abs(value - v0) / 2 * 100 >= movement_pct and now - t0 <= WINDOW_S,
        # then re-anchors; an anchor older than WINDOW_S re-anchors at (now, value).
        # The first value seen for an axis only anchors (never counts).
    def note_press(self, device: str, name: str) -> None   # button down / hat off centre
    def in_use(self) -> tuple[bool, str]   # (now - last_use < hold_s, device name)
    def clear(self) -> None
    def attach(self) -> None  # connect to event_handler.EventListener().joystick_event (idempotent)
    def detach(self) -> None
        # The slot: physical devices only (dill device is_virtual / vJoy /
        # Xbox outputs never count), ignored VID/PID skipped; Axis -> note_axis
        # (event.value), Button with is_pressed -> note_press, Hat value != (0,0)
        # -> note_press. Runs on whatever thread emits: lock-protected, no Qt,
        # no logging per event. Device name from dill device list, looked up
        # once per device and kept.

def tracker() -> ControllerActivity   # the one instance
```

## B. `gremlin/screen_saver_mode.py` (agent CORE)

- `HOLD_CONTROLLER = "controller"`.
- `Settings`: `hold_controller: bool = True`, `controller_movement_pct: int = 5`,
  `controller_hold_s: int = 300`.
- `Status.hold_device: str = ""` (the device name while hold == HOLD_CONTROLLER).
- `_hold()` order: locked, no wake device, full screen, **controller**, display flag.
  Controller: `settings.hold_controller and activity.in_use()[0]`.
- The core gets its tracker from `controller_activity.tracker()` (injectable for
  tests like `_api`); applying settings calls `configure(...)`,
  `set_ignored(<saved Devices-tab ids>)`, and `attach()` when enabled and
  hold_controller, `detach()` otherwise (and on stop).
- Trace (S16): hold begin/end lines name the device for the controller hold;
  the settings-applied line adds "hold game controller on/off, movement N%,
  hold N min".

## C. Model + UI (agent UI): `gremlin/ui/screen_saver_mode_model.py`, `gremlin/ui/option.py`, `qml/WindowScreenSaverMode.qml`

- Keys in group `screen-saver-mode`: `hold-controller` (bool, default True),
  `controller-movement-pct` (int 1-50, default 5), `controller-hold-min`
  (int 1-60, default 5). Registered like `hold-fullscreen`; option.py labels
  "Hold off while a game controller is in use", "Movement needed", "Hold for".
- Model: `holdController`/`setHoldController(bool)`,
  `controllerMovementPct`/`setControllerMovementPct(int)`,
  `controllerHoldMin`/`setControllerHoldMin(int)` (clamped; invalid keeps saved);
  `saved_settings()` passes the three (hold minutes * 60).
- `_hold_text`: `"controller"` -> "On hold: a game controller is in use (<hold_device>)",
  plain "On hold: a game controller is in use" when no name.
- QML (mock-up approved 2026-11-26): under the S7 row, a Switch
  objectName `ssmHoldController` "Hold off while a game controller is in use";
  indented rows "Movement needed" [box objectName `ssmControllerMovement`] "% of the axis range, within 1 s";
  "Hold for" [box `ssmControllerHold`] "min after the last button press or movement";
  note "Buttons and hats always count. A throttle resting anywhere doesn't.
  Devices on the Devices tab and Gremlin's own vJoy and Xbox outputs never count."
  Values greyed (enabled: false) while the switch is off.

## D. Spec, map, Help, glossary (agent DOCS)

Page 12 sections 2-5, 10, 11 and S9/S16 cross refs; page 01 if the state
snapshot (01 S185) gains `hold_device`; README counts; glossary row for the three
words; Help topic "Let the screen rest with Screen Saver Mode" in qml/help/tools.js.

## E. End-to-end test (agent E2E): `test/unit/test_ssm_controller_hold_e2e.py`

The real path: a fake DILL axis/button event through
`EventListener._joystick_event` -> tracker -> `ScreenSaverMode._hold()` ->
model `_hold_text`. Resting throttle never holds; 5% within 1 s holds; vJoy
never holds; a Devices-tab VID/PID never holds; hold ends after Hold for.
