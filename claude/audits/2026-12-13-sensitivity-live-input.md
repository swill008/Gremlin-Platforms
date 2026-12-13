# Sensitivity window: live stick input (SENS-INPUT, 2026-12-13)

User finding (early look, batch-2 build): "the sensitivity window should capture control stick
input when the window is opened. it doesn't right now." Lead's follow-up: on Device Bindings the
row's animated value slider does not move either, while the row highlight does.

Read-only study. Python read from branch `Gremlin-Platforms` (`gremlin/ui/sensitivity_window.py`,
removed on rust-port; also frozen at `native/crates/ui/src/sensitivity_window/testdata/py_model.py`)
and this checkout; Rust read from `fu21-j3` (tip 2753a24a3). The Sensitivity code has not changed
since batch 2 (`git log 2528e722d..fu21-j3` on the files below is empty), so the running build has it.

## Summary

1. **Sensitivity window: the Rust feed is wired end to end, the same way as Python.** Every hop
   was read (below) and none is missing, stubbed or test-only. The live window, read just now,
   holds a number (Stick "0 %", live dot shown; both are blank when the value is NaN), so it has
   a value for its axis (X Rotation of VKBsim Gladiator EVO OT L). **Not verified:** whether that
   value changes when that axis moves. I could not move a stick, and the user may have moved a
   different control. Python, like Rust, follows **only the axis the window was opened on**
   (the row's own axis), never the stick being moved.
2. **Device Bindings row slider: a verified gap, but not the same feed.** The rows' live value is
   the `DeviceLiveState` model. Its only feed was the hybrid Python glue
   (`gremlin/ui/rust_install.py:5772-5778`, `InputModuleRuntime().event.connect(_viewer_state_forward(module))`
   into `gremlin_ui.viewer_live_event`). In the Rust program, no code calls
   `input_viewer_model::live_event` (`native/crates/ui/src/input_viewer_model.rs:1463-1483`, headed
   "What Python calls"). `git grep` on fu21-j3 finds callers only in `python.rs:4105-4119` (the pyext
   bridge, not built into the Rust program). The sister call `viewer_event` (the pair live throttle,
   `rust_install.py:5664-5684`) also has no Rust caller. The highlight works because it uses a
   different feed (`ProgramBus::emit_joystick`, `app/src/main_run.rs:16-19`). The Sensitivity
   window uses a third feed (`Engine::follow_module_events`), which is wired. **So one fix will
   not cover both.** The row fix is a new `follow_module_events` listener that calls
   `input_viewer_model::live_event` (and `viewer_event`). Once that exists, it is worth checking
   whether the Input Viewer window's live values are also dead in the Rust program (unverified).

## Python path (how it follows the stick)

- Opening: `SensitivityWindow.qml` `load()` sets `_model.layout`, then `_model.open(inputKey)`.
- `_read` (`sensitivity_window.py:411-450`): `self._axis_id = parsed[1]` and
  `self._device_uuid = self._layout._device_guid()` (`:427-428`), i.e. the Device Bindings page's
  device and the row's axis. Then `_connect_feed()` (`:446`) and the seed
  `self._live = self._cached_live()` (`:448`).
- `_connect_feed` (`:1544-1556`): `InputModuleRuntime().event.connect(self._on_event, queued)` and
  `.key_event.connect(...)`, once per model (`_feed_on`). This is queued to the main thread unless
  the input thread is inline (`_queued`, `:1017`).
- `InputModuleRuntime` (`gremlin/modules/runtime.py:89-122, 252-268`) is fed by
  `EventListener().joystick_event`, which is always on. The Run is not needed. Only inputs that
  the device's input module claims get through (`should_forward`).
- `_on_event` (`:1584-1615`): drops synthetic events and anything that is not this device and this
  axis (`:1601-1604`). It stores `_live_pending` and starts a 33 ms single-shot timer.
  `_flush_live` (`:1617-1623`) then emits `liveChanged`.
- `_cached_live` (`:1558-1582`): the input cache's last value, but only if the module claims the
  axis and the axis has been `seen`. Otherwise NaN.
- Stopping: it never disconnects. The connection lives as long as the model, and the model lives
  as long as the window (the window is reused). A reopen on another axis only changes the filter.

## Rust path (fu21-j3) and where it could break

| Hop | Where | State |
|---|---|---|
| Engine pump, started when the engine is made (not by Run) | `app/src/test_mode.rs:894` (`start_pump`), `:1779-1812` | wired |
| Every driver event: cache, bus (`listen.emit_joystick`), then the claim gate, then module listeners | `test_mode.rs:1842-1881` (`forward_joystick` at `:1866`, listeners at `:1877-1880`) | wired; "Refused while no Run is on" refers only to `input.deliver` after the listeners |
| Gate | `core/src/modules.rs:1426-1452, 1690-1708` | the same rule as Python. The user's module file claims axes 1-6 (`early_profile/.../modules/VKBsim Gladiator EVO OT L/module.json`) |
| Program installs the window backend | `app/src/shell/program.rs:676-697` → `sensitivity_wiring::install_program` (`sensitivity_wiring.rs:228-253`) | wired (the window works and reads its axis) |
| `follow_input` → `follow_module_events` + `follow_key_events` | `sensitivity_wiring.rs:102-117`; `feed_of` `:60-80` | wired |
| Hub subscribes once at construction, posts each event to the main thread | `ui/src/sensitivity_world/side.rs:262-275` | wired |
| `read` answer gives the device and axis to the feed filter | `sensitivity_world/window.rs:124-128` → `side.rs:396-411`; the device is `normalize_uuid(page.deviceUuid())` (`backends/sensitivity/read.rs:348-352`) | wired. The page's uuid is `found.guid.to_lowercase()` (`app/src/layout_pages.rs:186-190`), the event's is `guid_text` (`test_mode.rs:133-139`), and both are compared after `normalize_guid` (`side.rs:516`) |
| `connect_feed` sets `feed_on` | `sensitivity_model.rs:853` → `side.rs:390-394` | wired |
| `hear` filters on device and axis, then `heardAxis(value)` | `side.rs:497-524` | wired; a missing method would log "the window model has no …" (`sensitivity_world.rs:148-152`), and the log has no such line |
| `heard_axis` sets `live_pending` and starts the 33 ms live timer; `flushLive` emits `liveChanged` | `sensitivity_model.rs:1497-1525`, `side.rs:443-493`, `drain` `:561-591` | wired |
| Seed from the cache | `sensitivity_model.rs:854-860` → `test_mode/sensitivity_feed.rs:18-28` | wired |

No TEMP stand-in, test-only feed or missing subscription was found on this path. Tests cover the
hub (`sensitivity_world/tests.rs:318-340`) and `feed_of` (`sensitivity_wiring.rs:267-314`), but
only with fakes. No test drives the real pump through the window.

## Live evidence (read only, 06:54-06:58)

- `state`: run stopped, profile "test profile Gremlin Platforms.xml", tracing off.
- `windows`: "Sensitivity —  VKBsim Gladiator EVO OT L   · X Rotation" is open.
- `window read … details`, twice, 2 s apart: `sensitivityStickBarText` "0 %",
  `sensitivityOutputBarText` "0 %", `sensitivityLiveDot` at the centre (447, 496). The text is
  `percent(liveValue)`, which is "" when NaN (`qml/SensitivityWindowGraph.qml:122-127`), so the
  window holds a real value of about 0. That value comes either from the cache seed or from events.
- `log`: 16 lines since the 06:49 start. There are no Sensitivity errors and no "has no heardAxis".
  The only error is the known TMP-83 line.
- Not shown: any change while the window's own axis moves. That needs someone to move it.
- Side note: the title and the module's `device` name carry the driver's padding
  (" VKBsim Gladiator EVO OT L  ").

## Recommendation

1. **Settle the Sensitivity finding with one guided live check, then fix only if it fails.**
   - a) (recommended) The user opens Sensitivity… on a row and moves **that row's** axis while the
     lead reads `window read <title> details` (read only). If the Stick % follows, the feed works,
     and the finding is about which control the window follows (see 2). If it does not follow,
     the break is after the gate, between `follow_module_events` and `heardAxis`. Then add an
     off-screen test that drives the real pump into the window (test mode: `test.*` axis event,
     then read `sensitivityStickBarText`). That test would have caught it. Effort: live check no
     timing data, rough guess 2-3 min; test plus fix 5-10 min (timings.md: Rust port agent).
   - b) Skip the check and write the real-path test straight away. Effort: 5-10 min (timings.md:
     Rust port agent). It may only prove the path works.
2. **Design suggestion for the user (a spec change to 05 S160, needs the user's yes): Python's
   approach is weak where the user expects "the stick I move".** Python follows only the
   binding's own axis, with nothing on screen saying so. If the user moves the main stick while
   the window is on X Rotation, nothing happens. This matches the finding.
   - a) (recommended) Keep following the window's own axis (it is that axis's curve), and say so
     in words when it has not moved: the Stick bar's tip and an empty state of "Move X Rotation to
     preview". When another axis of the same device moves, show a small "Switch to <axis>" link
     that reopens the window on that axis (`reopen`, with the unsaved-changes ask). Trade-off:
     no surprise retargeting, and a little UI work. Effort: 5-10 min (timings.md: Rust port agent)
     plus spec and Help 3-8 min (timings.md: agent docs).
   - b) Follow the last moved axis of the page's device automatically. Trade-off: no clicks, but
     the curve being edited and the input shown can differ, and noisy axes (throttles, dials)
     steal the preview. Effort: 5-10 min (timings.md: Rust port agent) plus spec.
   - c) Leave as in Python and only add the wording. Effort: 3-8 min (timings.md: agent docs).
3. **Device Bindings row slider (verified gap, separate from 1):** add the
   `follow_module_events` listener in the Rust program that calls
   `gremlin_ui::input_viewer_model::live_event` (and `viewer_event` for the pair throttle), queued
   as the Python glue was. Pass it to HL-ROW. Effort: 5-10 min (timings.md: Rust port agent).
