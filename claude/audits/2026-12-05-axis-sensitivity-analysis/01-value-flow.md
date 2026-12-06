# 01 — How an axis value travels today (agent FLOW, 2026-12-05)

Read-only code analysis for `claude/plans/axis-sensitivity-plan-2.md`
(Axis Sensitivity action + Sensitivity window). Branch
`feature/steam-controller`, HEAD 2a0267fd. No program, test or spec file was
changed. Labels: **VERIFIED** = read in code (lines given) or proven by the
throwaway test below; **UNVERIFIED** = inference not proven.

## The path, end to end

| Step | Where | What happens |
|---|---|---|
| 1. Driver event | `gremlin/event_handler.py:214-238` `EventListener._joystick_event_handler` | Wraps the DILL (DirectInput Listener Library) data; any exception is logged once, never raised into the driver thread. |
| 2. Axis cache + Event | `event_handler.py:245-261` `_joystick_event` | Calibration applied (`_apply_calibration`), the input cache axis updated (`:247-249`), a new `types.Event(JoystickAxis, value=calibrated, raw_value=driver value, mode=NO_MODE)` emitted on `joystick_event`. Buttons do the same at `:262-276`: the input cache button state is updated **before** the event is emitted. |
| 3. Claim gate | `gremlin/modules/runtime.py:112` connects `joystick_event` to `_on_hid`; `:248-268` forwards only inputs the input module claims (`should_forward`) on `InputModuleRuntime.event`. |
| 4. Into the event handler | `gremlin/code_runner.py:588-590` connects `event` / `key_event` / `virtual_event` to `EventHandler.process_event`. |
| 5. Mode + lookup | `event_handler.py:726-761` `process_event` (input thread only, `:735`): sets `event.mode` to the current mode (`:736-737`), `_matching_callbacks` (`:851-876`) looks up `self.callbacks[device_guid][mode][event]`. The key `event` hashes on device, type and identifier only, not the value (`gremlin/types.py:845-867`), so one axis's events find that axis's callbacks and nothing else. |
| 6. Registration | `code_runner.py:849-858` `_setup_profile`: one `CallbackObject` per binding (action sequence) of each input item, keyed by that input's Event. `build_event_lookup` (`event_handler.py:661-687`) copies parent-mode callbacks to child modes. |
| 7. Run callbacks | `event_handler.py:792-825` `_run_callbacks`: pending Foreign callbacks first (06 S38), then each callback in order, each in its own try/except (`:811-821`). |
| 8. Binding → Value | `code_runner.py:279-286` `CallbackObject.__call__` → `_generate_values` (`:359-373`): **one new `Value(event.value, mode_type)` per event** for an axis; then `self._functor(event, value)`. The functor tree is built once per Run in `_physical_event_setup` (`:294-299`, `root.functor(root)`). |
| 9. Root | `action_plugins/root/__init__.py:40-52` `RootFunctor.__call__`: `for functor in self.functors["children"]: functor(event, value, properties)` — same `value` to each child, in order. |
| 10. Functor tree | `gremlin/base_classes.py:643-672` `AbstractFunctor.__init__` builds child functors per selector (unfinished actions left out, `:664-666`); `_process_event` (`:688-706`) calls every child with the same `event, value, properties`. |
| 11. Response Curve | `action_plugins/response_curve/__init__.py:76-90`: reads `value.current`, applies deadzone then curve, writes `value.current = ...` in place. It never calls `_should_execute` (its data is `ActivateDisabled`, `:553`). |
| 12. Condition | `action_plugins/condition/__init__.py:71-96` → `_process_axis` (`:106-117`) → `_select_functors` (`:153-167`) → `self._process_event(functors, event, value, properties)` — the same `value`. |
| 13. Map to vJoy | `action_plugins/map_to_vjoy/__init__.py:88-110`: `_should_execute(value)` (activation Both by default, `:305`), then for an absolute axis `output.write_vjoy(vjoy_id, "axis", input_id, value.current)`; relative mode uses `event.value` and `value.current` (`:108-110`). |
| 14. Output module → vJoy | `gremlin/modules/output.py:613-625` `write_vjoy` → `_write_vjoy` (`:628-660`): not running → blocked; not claimed by the vJoy output module → blocked; device open; `dev.axis(input_id).value = float(value)` (`:648-649`). |

## Answers

### 1. Is one `Value` passed through the whole list? — VERIFIED (yes)

One `Value` is made per event per binding (`code_runner.py:363`, `:373`,
`:285-286`). `RootFunctor` (`root/__init__.py:51-52`) and
`AbstractFunctor._process_event` (`base_classes.py:705-706`) pass that same
object to every child, in order. Response Curve assigns `value.current` in
place (`response_curve/__init__.py:90`), so every later action sees the shaped
value; `value.raw` keeps the original (`base_classes.py:88-90`). This matches
spec 05 S80. Throwaway test 2 (below) confirms it with the real
`ResponseCurveFunctor`.

Note: each binding (CallbackObject) gets its own Value, so two separate
bindings on the same axis do not share shaping (`code_runner.py:285` runs per
callback). VERIFIED.

### 2. Does a value changed inside a Condition's TRUE/FALSE list carry out? — VERIFIED (yes, today)

`ConditionFunctor._process_axis` passes the same `value` it received to the
chosen list (`condition/__init__.py:117` → `base_classes.py:705-706`). Nothing
on the axis path copies it:

| Place checked | Copies Value? |
|---|---|
| Event handler (`event_handler.py:726-825`) | No; it never builds a Value (an Event is cloned only for a VirtualButton mode change, `:746`, and a Foreign hat centre, `:837`). |
| Binding (`code_runner.py:279-286`, `:359-373`) | Makes the one Value per event; no copy after. |
| Root (`root/__init__.py:51-52`) | No. |
| `_process_event` (`base_classes.py:705-706`) | No. |
| Condition axis path (`condition/__init__.py:106-117`) | No. |
| Condition `_functor_cache` (`:69`, `:112-116`) | Caches the list of functors, not a Value. |
| Condition hat path (`:147-149`) | Makes `Value(HatDirection.Center)` only for the centre sent to the old list on a hat branch change; not the axis path. |
| Response Curve (`response_curve/__init__.py:90`) | Writes in place. |

So with Condition → TRUE: [shape A] / FALSE: [shape B], then Map to vJoy after
the Condition in the outer list, Map to vJoy writes the shaped value.
Throwaway test 1 drives the real `RootFunctor` and `ConditionFunctor`: 0.8
became 0.4 when TRUE ran a ×0.5 step and stayed 0.8 when FALSE ran ×1.0; the
action after the Condition saw exactly those values.

Caveats (VERIFIED):
- If the condition cannot be evaluated (`MissingOscInput` or a `GremlinError`,
  `condition/__init__.py:161-167`) the list is `[]`, nothing shapes, and the
  outputs after the Condition get the unshaped value.
- A Condition set to activation Press or Release on an axis: `_should_execute`
  (`base_classes.py:783-785`) tests `bool(value.current)`, so Press skips the
  value 0.0 and Release runs only on 0.0. The default for Condition is Both
  (`condition/__init__.py:322`, `base_classes.py:168-169`); the window should
  write Both.
- Split Axis deliberately does **not** carry out: it copies the value
  (`split_axis/__init__.py:61`, `:68`, comment cites 05 Q10). Condition has no
  such copy. This difference is not written in the spec for Condition (gap,
  see 5).
- On a branch change the old list is reset (`condition/__init__.py:113-115`,
  `reset_functor_tree`, `base_classes.py:841-846`); the default `reset()` does
  nothing (`:826-828`), so a pure shaping action needs no reset.

### 3. Does an axis binding run when the precision button is pressed? — VERIFIED (no, only on its own axis events)

Callbacks are found by the Event's device, type and identifier
(`types.py:866-867`, `event_handler.py:865-868`), and an axis binding is
registered only under its own axis Event (`code_runner.py:850-858`). A button
press reaches only the button's bindings. Consequence for the plan: pressing
the precision button with the stick still does not change the vJoy output; the
new sensitivity applies from the next axis event (any movement, even jitter).
Also VERIFIED: 06 S9's re-send of physical axis values happens at Run and at a
mode change only, not on a button press. If the plan wants an instant switch,
that is new behaviour (e.g. the button re-sending the axis), needs a spec
statement and is not in today's code.

### 4. How do Joystick and Keyboard conditions read "held"? — VERIFIED

- Condition evaluation: `ConditionFunctor._condition_truth_state`
  (`condition/__init__.py:169-188`) calls each condition with the event's
  `value`; `AbstractCondition.__call__` (`condition/condition.py:115-126`)
  reads `s.get(value)` for every state, then the comparator. For a button the
  comparator ignores the axis value and checks
  `state == self.is_pressed` for all states (`comparator.py:236-246`).
- Joystick: `JoystickCondition.__call__` (`condition.py:716-723`) returns
  False if the stick is unplugged (05 S146); `State.get` (`:637-675`) reads
  `inputs.button_pressed(guid, id)` (`:668`), which is
  `input_cache.Joystick()[guid].button(id).is_pressed` behind the claim gate
  (`gremlin/modules/inputs.py:52-55`). The cache is written by the event
  listener before the button event is emitted (`event_handler.py:263-265`).
  It is read live on every axis event; nothing is cached in the condition.
- Keyboard: `KeyboardCondition.State.get` (`condition.py:480-481`) →
  `inputs.key_pressed` (`inputs.py:64-70`) → `input_cache.Keyboard().is_pressed`
  (`input_cache.py:660-671`), a dict written by `_keyboard_handler`
  (`event_handler.py:444-454`) on the first press and on release (repeats
  skipped).
- Claim gate (VERIFIED, `inputs.py:53-54`, `:68-69`; spec 06 S46): the
  precision button or key must be claimed by an input module, or it always
  reads not pressed and the FALSE list always runs. The window's **Press…**
  should only offer claimed inputs, or claim, or warn.
- Thread note (UNVERIFIED): the joystick cache is written on the event
  listener's thread and read on the input thread; Python's GIL makes the bool
  read safe, but ordering between a button event and an axis event already
  queued is not checked here.

### 5. Spec coverage and gaps — VERIFIED (read on pages 05 and 06)

Covered:
- 05 **S80** (`05-actions-editors.md:423`): a binding runs its actions in order;
  a value changed by Response Curve is what later actions see (Split Axis part
  replaced by **Q10**, `:714`).
- 05 **Q10** (`:714`): Split Axis's change stays inside its two lists.
- 05 **Q9** (`:713`): Axis Delta uses the value shaped by earlier actions.
- 05 **S145** (`:498`): Condition branch memory; a change of axis branch
  resets the old list.
- 05 **S146** (`:499`): a check on an unplugged stick is false; read through
  the input module.
- 05 action table row Condition (`:159`) and Response Curve (`:148`, "later
  actions see the new value").
- 06 **S33** (`06-runtime-outputs.md:317`): only claimed inputs run actions.
- 06 **S35** (`:319`): one failing action doesn't stop the others.
- 06 **S38/S38a** (`:322-323`): axis values never go to the old mode.
- 06 **S46** (`:334`): conditions read through the input modules.
- 06 entry-point row (`:144`): claimed hardware event → gate →
  `process_event` → callbacks of the event's mode.

Gaps (no statement today; need the user before the plan relies on them):
1. Whether a value shaped **inside a Condition's list** carries out to
   actions after the Condition. Code says yes (answer 2); the spec is silent,
   and Q10 sets the opposite rule for Split Axis. Plan 2's "outputs written
   once after the Condition" depends on this, so it needs a new statement
   (and a test that fails if Condition ever copies the value).
2. That changing the precision button does not move the output until the
   axis moves (answer 3) — not stated; the window's Help should say it, or a
   new behaviour be specified.
3. No statement for an Axis Sensitivity action or a Sensitivity window
   (expected: new).

No contradiction between today's code and S80/Q10/S145/S146 was found.

## Throwaway test (run, not committed)

`C:\Users\Stacie\AppData\Local\Temp\claude\906eff5ad66bc77c\92da7f9b-4d46-40ac-95ec-690942d95479\scratchpad\flow\test_flow_value.py`,
run with the Poetry venv Python, a temp `USERPROFILE`, no vJoy loaded
(log `.agent-logs/FLOW.log`): 2 passed.
1. Real `RootFunctor` → real `ConditionFunctor` (TRUE: ×0.5, FALSE: ×1.0)
   → recorder after the Condition: saw `[0.4, 0.8]`.
2. Same with a real `ResponseCurveFunctor` (default curve) after the ×0.5 in
   TRUE: the recorder saw the shaped value; `value.raw` stayed 0.8.
