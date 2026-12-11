# Rust action contract (stage F)

Written 2026-12-11 by agent R-WIRING. How a built-in action is ported to Rust so
several agents can port actions at the same time. The code is
`native/crates/core/src/wiring.rs` and `native/crates/core/src/event.rs`
(crate `gremlin_core`); actions live in `native/crates/actions/` (crate
`gremlin_actions`), one module per action.

## 1. What the wiring does (already built)

- `Wiring::build(&Profile, &ActionFactory)` mirrors `CodeRunner._setup_profile`:
  one binding per `<action-configuration>`, its root action built through the
  factory. An axis or hat used as a button gets a virtual button
  (`VirtualAxisButton` / `VirtualHatButton`) whose button events go to a virtual
  input (`UUID_VIRTUAL`) that carries the root action, as Python does.
- Lookup with mode inheritance as `EventHandler.build_event_lookup`: a mode
  uses its own binding for an input, else the nearest parent's.
- `Wiring::process_event(Event)` mirrors `EventHandler.process_event`: the
  current mode is set on the event, pending bindings of the press mode get the
  ending event as Foreign first (06 S38-S38d), then the current mode's bindings
  as Native. While paused only always-execute bindings run. A panicking binding
  is logged and the others still run.
- Modes: `ModeStack` mirrors `ModeManager` (`start_run`, `end_run`,
  `switch_to` with the Oldest / Newest loop resolution, `temporary`,
  `previous`, `unwind`, `cycle`). `Wiring::drain_mode_changes()` gives the
  names Python emits as `mode_changed`.

## 2. The trait

```rust
pub trait Action: Send {
    fn process(&mut self, event: &Event, value: &mut Value,
               ctx: &mut ActionContext<'_>) -> bool;          // __call__
    fn waits_for_end(&self) -> bool { false }  // AbstractFunctor.waits_for_end
    fn reset(&mut self) {}                     // AbstractFunctor.reset
    fn always_execute(&self) -> bool { false } // ActionProperty.AlwaysExecute
}
```

- `process` gets the event, the shared `Value` and the `ActionContext`
  (section 5: outputs, Run timers, requests, Logical Device sends); a container
  passes the same `ctx` to its children; change `value.current` to
  pass a changed value to the actions after this one (Python passes the same
  `Value` object on). Return true when the action acted. A parent runs every
  child whatever they return (`base_classes.py` `_process_event`).
- `Value::mode_type()` is `Native` or `Foreign` (06 S38a).
- Activation: hold an `Activation` (`Activation::from_element(element)?`) and
  call `activation.should_execute(value, inverted)` where Python calls
  `self._should_execute(value, inverted)`; answer `waits_for_end()` with
  `activation.awaiting_end()` plus your children's `waits_for_end()`. Python
  raises for `disallowed`; Rust does not run it.
- `is_end_value(current, inverted)` is Python's `_is_end_value`.

## 3. Registration and building

```rust
pub type ActionBuilder =
    fn(&Element, &BuildContext<'_>) -> Result<Option<Box<dyn Action>>>;
factory.register("map-to-vjoy", build_map_to_vjoy);
```

- The tag is the action's `type` attribute in the profile library.
- The builder reads the action's `<property>` values with
  `property_text(element, "name")` (numbers with `profile_xml::parse_py_float`,
  booleans are `True` / `False`).
- Return `Ok(None)` for an action Python treats as unfinished
  (`base_classes.is_unfinished`: `is_valid()` false); the wiring leaves it out
  with Python's one warning line (05 Q3).
- Return `Err(GremlinError::Profile(..))` only where Python's load or functor
  construction raises; it fails the Run start.
- Containers build their children through the context:
  `ctx.build_ids(&action_ids(child_element))` (Python `util.read_action_ids`:
  every `action-id` below the element, in file order). Unfinished children are
  already left out. Wrap a plain child list in `ActionSequence` if it runs like
  Root.
- Unknown tags need nothing: the wiring builds an `UnknownAction` that does
  nothing and never runs its children (`gremlin/unknown_action.py`).
- `ctx.requests()` gives a `Requests` handle. Change Mode pushes
  `Request::SwitchMode / TemporaryMode / PreviousMode / UnwindMode /
  CycleModes`, and on a Temporary release `ReleaseTemporary(target)`, which
  unwinds only while the current mode is that target and temporary
  (`_release_temporary_mode`; a mode changed to while the button was held
  stays). Pause / Resume pushes `Pause / Resume / ToggleActive`. The wiring
  applies them right after the binding's root returns, and before any
  Logical Device send the binding makes (Python applies them inside the
  action, so a send after a Change Mode is dispatched in the new mode).

Each action crate module exposes `pub fn register(factory: &mut ActionFactory)`;
`gremlin_actions::register_all` (to add in `actions/src/lib.rs`, owned by the
actions lead) calls them all.

## 4. Tests to mirror

For each action, port its Python unit and behaviour tests
(`test/unit/test_<action>*.py`, `test/behaviour/test_<action>*.py`) as Rust
tests in the action's module:

- build the action from a small profile written inline (see
  `wiring.rs` tests: `profile(...)`, `root(...)`, `action(...)`) and drive it
  through `Wiring::process_event`, so the real path is tested;
- press / release / axis values, each activation mode, and Foreign values
  after a mode change (06 S38a: only Both, only the end value, never an axis);
- `waits_for_end` true after a Native press, false after the release;
- outputs are checked through the fake: `let (outputs, rec) =
  Outputs::recording(); wiring.set_outputs(outputs);` then `rec.take()` gives
  every write in order (`output::Write`);
- timers: put the wiring on a started `InputThread` under a `VirtualClock`
  (see `wiring.rs` test `on_input_thread`), press, `clock.step(..)`, check the
  writes; Stop with `wiring.stop()`.

## 5. The action context (added 2026-12-11 by agent R-OUTCTX)

Code: `native/crates/core/src/output.rs`, `run_scope.rs`, and `ActionContext`
in `wiring.rs`. The wiring builds one context per binding call (and per due
timer) on the input thread.

```rust
pub struct ActionContext<'a> {
    pub outputs: &'a mut Outputs,
    /* the wiring's dispatch (run scope, requests, bindings): private */
}
impl ActionContext<'_> {
    fn timer<F>(&self, name: &str, delay: Duration, at_stop: AtStop, f: F) -> ActionTimer
        where F: FnOnce(&mut ActionContext<'_>) + Send + 'static;
    fn run_scope(&self) -> &RunScope;
    fn request(&self, request: Request);   // same as the Requests from build
    fn send_logical(&mut self, event: Event);
}
```

Outputs (`ctx.outputs`, Python in brackets). Each output is a trait the app
implements over the output module, `drivers` and `os_win` (core has no driver
dependency); `output::Recorder` is the recording fake for all of them and
`NoOutput` the default (writes answer false).

| Call | Trait | Python |
|---|---|---|
| `write_vjoy(vjoy_id, VJoyWrite::Axis(axis, -1..1) / Button(n, pressed) / Hat(n, HatDirection)) -> bool` | `VJoyWriter` | `output.write_vjoy` (claims, keep-alive, trace are the app's implementation) |
| `write_xbox(pad_id, XboxTarget, XboxValue::Axis / Button / Hat) -> bool` | `XboxWriter` | `output.write_xbox`, `XboxTarget` |
| `key_down(Key)`, `key_up(Key)`; `Key { scan_code, extended, virtual_code }` | `KeySender` | `keyboard.send_key_down` / `send_key_up`; the app's `KeySender` queues to its own key sender thread, in order, and must not block |
| `mouse_press(MouseButton)`, `mouse_release`, `mouse_wheel(i32)`, `mouse_motion(dx, dy)` | `MouseSender` | `sendinput.mouse_press` / `mouse_release` / `mouse_wheel` / `mouse_relative_motion` |

Keys and mouse buttons pressed during a Run are held (`run_scope.hold`, R4);
`Wiring::stop` releases what is still down, last pressed first.

Run timers (`ctx.timer`, Python `run_scope.timer`): `f` runs on the input
thread after `delay` on its clock, with a fresh context; its requests
follow it and its Logical Device sends run inside it, as a binding's do. `ActionTimer::cancel()` /
`is_alive()`. `AtStop::Cancel` (Tempo, Double Tap, Smart Toggle, keep-alive)
is cancelled at Stop; `AtStop::Fire` (a pulse's release) runs at once at Stop,
before held keys are released (its requests and sends are dropped, input is
cut). No timer runs after its Run. The timer function cannot borrow the
action: share what it needs (child actions, state) through
`Arc<Mutex<..>>` (`sync::lock`), captured by the closure.

The app wires the timers once: `wiring.run_scope().set_host(Arc::new(input_thread.clone()))`
and `set_runner(..)` with a closure that locks the wiring (held by `Weak`) and
calls `wiring.run_due_timers()`.

Logical Device re-entry (`ctx.send_logical(event)`, Map to Logical Device's
emit), changed 2026-12-11 by agent R-FIX to Python's order: the event (mode
left empty = the current mode; marked synthetic) is dispatched at once,
inside the call, on the input thread (`modules/runtime.py`, 06 S100): the
requests made so far are applied, then the sent input's bindings run (and
their own sends, nested), then `send_logical` returns and the sending
action goes on, then the next action of the same binding, then the event's
next binding. A send nested more than `MAX_HOPS` (8) deep is dropped and
logged once per Run (06 S94); the event-carried chain (`ld_chain`, S94a) is
not ported. How: the wiring keeps its bindings and state in `Dispatch`,
apart from `Outputs`, and takes a binding out of its table while it runs.
One difference is left: a binding reached again by its own chain while it
runs (a loop: A sends to A, or A to B to A) cannot run inside itself in safe
Rust while `process` takes `&mut self`; Python re-enters the same object.
It runs again right after it returns, at the hop depth it was sent at, so
the hop count and the loop's outputs match Python and only the order
against the rest of that binding differs. Matching it would need
`process(&self)` with every action's state behind `Cell` / `RefCell`.

## 6. Left for later (not in the contract yet)

- `vjoy_value` / `xbox_state` reads, `write_vjoy_axis_linear`, mouse motion
  loops (`MouseMotionManager`), `release_owner` for macros, the loop-guard
  notice (`signal.showNotification`), `ld_chain` on events.
- `ActionProperty` list passed down to children (`properties` argument), the
  Feedback state registry (`action_state`), mode-change callbacks
  (`ModeChangeActions`, 06 S88), script callbacks in the dispatch (S38b),
  `Event.raw_value`, `osc_address`, `ld_chain`, OSC bindings whose input is
  gone, the Input Monitor and Trace hooks, `rename_mode` / `drop_mode` while
  running, and `log_once` for the unknown-mode warning.
