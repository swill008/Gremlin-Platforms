# HOOKS-STUDY: who owns the keyboard / mouse hooks, the listener feeds and input highlighting

Read-only study, 22:11-22:20. Python = frozen 23a1a322. Rust = branch rust-port plus the unmerged branches
fu21-actworlds (ACT-WORLDS) and fu21-listentray (LISTEN-TRAY), read with `git show`.

## 1. How Python owns it (23a1a322)

| Job | Owner | Where |
|---|---|---|
| Low-level hooks (thread, message loop, rehook every 10 s and after a key later than 200 ms, `enabled` switch) | `gremlin/windows_event_hook.py`: `_Hook`, `KeyboardHook`, `MouseHook` (singletons) | `start()` is a no-op when `enabled` is False (`_Hook.start`); `MouseHook.acquire/release` count users, last one out stops it |
| Turning hooks on/off | `enabled=True` by default; off-screen `_no_hooks_offscreen()` sets False | `joystick_gremlin.py:262-265`, called at `:1072` before the first `EventListener`; tests set it False (`test_api.py:713`) |
| Keyboard hook start | `EventListener.__init__`: registers `_keyboard_handler`, `_mouse_handler`, then `self.keyboard_hook.start()` | `event_handler.py:129-151`. So the keyboard hook runs from program start (first `EventListener()`, made by `Backend.__init__`, `ui/backend.py:462`), NOT only during a Run and not only with a window open. `restart()` starts it again (`:190`) |
| Keyboard hook stop | `EventListener.terminate()` (quit step S3) | `event_handler.py:175` |
| Mouse hook start/stop | never by the listener itself. Only `MouseHook().acquire()` / `release()` by (a) `InputListenerModel` when `InputType.Mouse` is wanted (connect `_connect_listeners`, `ui/util.py:106-109`; disconnect `:134-136`) and (b) `MacroRecorder.start/stop` when Mouse is recorded (`ui/util.py:408-410`, `:448-449`). `terminate()` also calls `mouse_hook.stop()` (`event_handler.py:176-179`) |
| Hook callback to program event | `EventListener._keyboard_handler` (`event_handler.py:426-481`): drops own keys while a Run is on (D-02-Q4), repeat filter, emits `keyboard_event` (Event, device `UUID_Keyboard`, `synthetic=is_own`). `_mouse_handler` (`:483-503`) emits `mouse_event` (Event, `InputType.Mouse`, device `UUID_Keyboard`, identifier = button) with no Run gating |
| Signals | `EventListener.keyboard_event / mouse_event / joystick_event / virtual_event` (`event_handler.py:~115-125`). `virtual_event` is emitted only by Run (`code_runner.py:248`) and the Hat as Buttons plugin (`action_plugins/hat_buttons/__init__.py:129`), consumed by `EventHandler.process_event` (`code_runner.py:593`). NOTHING in the Python recorder or listener connects `virtual_event` |
| Input listener | `InputListenerModel` (`ui/util.py:61-330`): holds highlight `listen-N`, connects keyboard (always), joystick (if axis/button/hat wanted), mouse (if Mouse wanted, plus `MouseHook.acquire`); Esc held 1 s aborts; skips synthetic, logical/virtual, and output devices (`_is_output_device`, `:333`) |
| Macro recorder | `MacroRecorder` (`ui/util.py:360-460`): holds `record-N`, connects keyboard/mouse/joystick signals as asked, `MouseHook.acquire`, OSC via `OscRuntime().add_recorder` (only if OSC inputs exist) |
| Search Listen | `search_model.py:1222-1262`: an `InputListenerModel` for stick/key plus `OscRuntime().incoming` (signal `(address, args, peer)`, emitted for every packet, `osc.py:1180`) only when OSC `listenInfo().state == "listening"` |
| Input highlighting | `shared_state` holders set (`shared_state.py:51-100`): `hold/release_input_highlighting(holder, delay)`, `suspend_input_highlighting()` = any holder. Run holds `"run"` (`ui/backend.py:213-220`). `Backend._highlight_input` (`:489-520`) follows `joystick_event` |
| Watchdog | `hooks_block` only reads the singletons' state (`watchdog.py:662-690`) |

Answer to "Run only? window open?": the keyboard hook is always on from program start (unless off-screen/tests);
the mouse hook is on only while a Listen or a Macro Record wants Mouse (counted), plus stopped at quit.

## 2. What Rust already has

| Owner | File | What it does |
|---|---|---|
| `KeyboardHook`, `MouseHook`, `Shared<T>`, `KeyEvent`, `MouseEvent`, `key_event`, `mouse_event`, `drain_key_events`, constants | `native/crates/os_win/src/event_hook.rs` | Complete port of `windows_event_hook.py`: own thread + message loop, bounded queue (`Shared::push` never blocks, counts drops, `:196`), rehook timer (`:296-347`), `KeyboardHook::start(cap) -> Receiver<KeyEvent>` (`:425`), `MouseHook::acquire(cap) -> Option<Receiver<MouseEvent>>` (first user gets the receiver, later users get None, `:469`), `release` (`:489`). No consumer anywhere outside tests: `Grep` of app/ui/core finds only `test_mode.rs:41` and `outputs.rs:25` using the TYPES. No code starts a real `KeyboardHook` or `MouseHook`. |
| Real-mode guard | `os_win/event_hook.rs:278-280` `install()` returns None when `gremlin_core::real_mode::refused()`; `core/src/real_mode.rs` (`enable()` only from `main.rs:266` in normal mode; refused under cargo/tests) | The hook threads can start in a test but install nothing. |
| Key path for the engine (test fakes) | `app/src/test_mode.rs`: `hook_queue: Arc<HookQueue<KeyEvent>>` (`:385`, made `:482-483`), `fake_key_send` (`outputs.rs:496-514`) pushes a `KeyEvent` into it, then `engine.input.call(drain_keys)` (`:485-499`); `drain_keys` (`:1209`) -> `drain_key_events` (own keys skipped while Run on) -> `key_heard` (`:1221`, repeat filter, module gate, `handle_event` only while Run is on). `close_listener` (`:1424`) closes the queue (S3). | This is the "keyboard hook" of test mode: fake sender plays the Windows hook. |
| `Options.no_hooks` | `app/src/runtime/mod.rs:213` (TMP-37, dead until J3); set from `Program::no_hooks_off_screen` (`shell/program.rs:346`) and passed at `:181` | The off-screen switch exists but nothing reads it. |
| Normal-mode runtime | `runtime/mod.rs:317-322`, `shell/program.rs:195-199` (TMP-82): returns "not built (J3)". Rust runtime today is the test-mode `Engine` over fakes only. | So the real hook has no home until J3 builds the real engine. |
| OSC recorders | `app/src/osc_host.rs:772-790` `AppOscHost::add_recorder / remove_recorder` (`Recorder = Fn(&str, Recorded)`); `OscHost::recording()` (`os_win/osc_manager.rs:105`) | Done. ACT-WORLDS wraps it as `EngineOscRecording` (fu21-actworlds `editor_worlds/macro_world.rs:423-445`, over `Engine::add_osc_recorder`, `test_mode.rs:942` on that branch). OSC recording is NOT a gap. |
| Highlight holds, version A (real) | fu21-listentray `app/src/listener_host.rs:124-186`: `HighlightHolds` (named holds + delayed release on the clock) implementing `Highlight`. | The proper owner (`shared_state` twin). |
| Highlight holds, version B (stub) | `app/src/main_window.rs:225-290`: `NoRun { held: Mutex<Vec<String>> }` `hold_highlight/release_highlight/suspend_highlight` (TMP-83, no delay). | A temporary stub; two copies of the same job. |
| Listener streams (LISTEN-TRAY) | fu21-listentray `listener_host.rs`: `ListenBus` (`joystick/keyboard/mouse` emit + `connect(Wants, sink)`, `:26-118`), `ProgramSource: ListenerSource` (`:201-245`), `install` (`:250`), `ProgramListen` (Search Listen). `Engine::listen_bus()`; engine emits joystick at `test_mode.rs:1439` (before the input-module gate) and keyboard at `:1550`. `ListenBus::mouse` exists but is `dead_code` (nobody calls it). `ProgramSource::mouse_hook_acquire` is a debug log (RUST-LISTEN-MOUSE). `ProgramListen::start` returns false for OSC (RUST-LISTEN-OSC). |
| Recorder feeds (ACT-WORLDS) | fu21-actworlds `editor_worlds/feed.rs`: `EventFeed` (subscribe/unsubscribe/publish; `follow(&engine)` hooks one subscription on `Engine::follow_module_events`, joystick events AFTER the module gate, pump thread). `macro_world.rs:46-55`: `trait RecorderHooks { listen(kind, sink)->Option<u64>; stop; mouse_hook(acquire); highlight(hold, holder) }`; the world sends "joystick" to the feed and every other kind ("keyboard", "mouse", "virtual") to `RecorderHooks`. |
| Listener UI side | `ui/src/input_listener.rs` (`ListenerRules`), `input_listener/relay.rs` (`ListenerSource` port with `connect`, `mouse_hook_acquire/release`, hold/release highlight, `is_output_device`, `install`), `ui/src/action_editor_backend/macro_tag.rs:119-130` (`MacroWorld::listener/mouse_hook/highlight/osc_recorder`). | Ports only. |
| `input_identifier` | `ui/src/input_identifier*.rs`, `.cpp` | The `InputIdentifier` QML object (device/type/id). Not a hook owner; no change needed. |
| `RecorderHooks`, `OscRecording`, `EventFeed`, `HighlightHolds`, `listener_host` | do not exist on rust-port; they live only on the two fu21 branches (J3-WIRE merges them). |

Findings that matter for the design:
1. Two parallel stream owners exist for the same Python `EventListener` signals: `ListenBus` (listentray, keyboard + joystick before the module gate, mouse unused) and `EventFeed` (actworlds, joystick after the gate). Python has ONE emitter (`EventListener`) for all four signals; Rust will have two fan-outs that must not drift.
2. Two copies of the highlight holds (`HighlightHolds` and `NoRun.held`) plus `RecorderHooks::highlight` is a third caller.
3. Nobody has a mouse path at all: no `MouseEvent` -> core `Event` conversion (Python `_mouse_handler`), no start, no stop.
4. Nobody starts the real keyboard hook either (Python: `EventListener.__init__`). The engine's `hook_rx` is a private queue fed only by the fake sender. For the real engine (J3), `KeyboardHook::start` returns its own receiver, and the hook callback only `try_send`s: nothing wakes the input thread (the fake sender wakes it itself, `test_mode.rs:485-499`).
5. "virtual" feed: Python has no consumer. The Rust `LISTENER_KINDS` list (`macro_tag.rs:85`, "joystick keyboard mouse virtual") accepts any `<kind>_event` of `EventListener` as Python's attribute access would. Nothing records virtual events in Python, so `RecorderHooks::listen("virtual", ..)` may return `None` with no behaviour loss (to confirm, Q2).

## 3. The gap and smallest design

Missing owners (one per job):
- G1. A real-hook owner: starts/stops `KeyboardHook` (always, at engine build, `no_hooks` off) and `MouseHook` (count of users), converts the two hook queues into core `Event`s and wakes the input thread. Python: `EventListener.__init__/terminate/restart` + `_keyboard_handler/_mouse_handler`.
- G2. One program event bus for the `EventListener` signals (keyboard, mouse, joystick, virtual) with `connect(kind, sink)`; today two partial ones.
- G3. One `HighlightHolds` (the listentray one) installed once, used by the listener, the recorder, Backend (`NoRun` stub) and Run.
- G4. OSC `incoming` stream `(address, args, peer)` for Search Listen (RUST-LISTEN-OSC).

### Proposed owner: `HookHost` (new file `native/crates/app/src/hook_host.rs`)
One owner, with a real and a fake backend behind a small port, exactly as Python's `enabled` flag / test fakes:

```rust
// What the hooks give the program; real = os_win KeyboardHook/MouseHook, test = the fake sender.
pub(crate) trait HookPort: Send {
    fn start_keys(&mut self, capacity: usize) -> Result<Option<Receiver<KeyEvent>>>;
    fn stop_keys(&mut self) -> bool;
    fn mouse_acquire(&mut self, capacity: usize) -> Result<Option<Receiver<MouseEvent>>>;
    fn mouse_release(&mut self) -> bool;
}
pub(crate) struct RealHooks { key: KeyboardHook, mouse: MouseHook }   // wraps os_win; installs nothing unless real_mode
pub(crate) struct NoHooks;                                             // off-screen / test mode: start_keys -> Ok(None)

pub(crate) struct HookHost { port: Mutex<Box<dyn HookPort>>, bus: Arc<ProgramBus>, ... }
impl HookHost {
    pub fn new(port: Box<dyn HookPort>, bus: Arc<ProgramBus>, run_on: Arc<dyn Fn()->bool + Send+Sync>) -> Arc<Self>;
    pub fn start(&self);                 // = EventListener.__init__ keyboard_hook.start()  (and restart())
    pub fn stop(&self);                  // = EventListener.terminate(): keys + mouse stop (quit step S3)
    pub fn mouse_acquire(&self);         // = MouseHook().acquire(): first user starts the hook + its pump
    pub fn mouse_release(&self);         // = MouseHook().release()
}
```
- Keyboard: one pump thread (`gremlin_core::threads::start`, bounded `recv_timeout`) owns the `Receiver<KeyEvent>`; each key goes through the SAME `drain_key_events` + `key_heard` code the fake path uses. To avoid a second copy, give the engine the receiver: `Engine::hook_rx` is replaced by a `HookFeed` (receiver + wake). Wake: a `gremlin_core::sync::Event` set in `Shared::push` (add `Shared::set_wake(Arc<sync::Event>)`; `push` already uses only `try_lock` so a short `set()` is acceptable but must be reviewed because it runs inside the Windows hook call (the 200 ms rule); fallback: the pump thread polls with `recv_timeout(20 ms)`).
- Mouse: pump thread started by the first `mouse_acquire`, ended by the last `mouse_release`; converts `MouseEvent` -> core `Event { InputType::Mouse, device UUID_KEYBOARD, identifier = button, is_pressed }` (same as Python `_mouse_handler`; `button == None` events dropped like Python lets the listener ignore an unknown identifier: confirm Q3) and calls `bus.mouse(&event)`. No Run gating (Python has none).
- Test mode keeps the current fake: `fake_key_send` -> `hook_queue` stays (it is the "fake hook" and already respects `own key` rule); `NoHooks` for mouse means `mouse_acquire` only counts. A test can also push `MouseEvent`s into a fake receiver through a `FakeHooks` (new, tests only) to drive the Listen/Record mouse path with no real hook.

### Proposed single bus: extend `ListenBus` into `ProgramBus` (rename in `listener_host.rs` or move to `app/src/program_bus.rs`)
- Streams = Python's four signals: `joystick`, `keyboard`, `mouse`, `virtual`, each `emit(&Event)` and `connect(Wants, sink) -> Guard`.
- `EventFeed` (actworlds) becomes a thin adapter over the same bus (its `subscribe/unsubscribe` -> `bus.connect`), or is deleted in favour of `bus.connect`. Keep the two emit points as they are but note the difference: listentray emits joystick BEFORE the module gate (`test_mode.rs:1439`), actworlds AFTER it (`Engine::follow_module_events`). Python had one point (`EventListener.joystick_event`, emitted in the driver callback path, before any gate: the actworlds note in 14-native says "after the module gate was not separate" so this is a known difference to settle, Q4).
- `virtual`: emitted by Run's virtual-button code (`code_runner.py:248` twin, J3) and Hat as Buttons; no listener (see 2.5). Reserve the stream, no consumer needed now.

### `RecorderHooks` implementation (answers ACTWORLDS-HOOKS)
`ProgramRecorderHooks { bus: Arc<ProgramBus>, hooks: Arc<HookHost>, holds: Arc<HighlightHolds> }` in `app/src/hook_host.rs` (or `editor_worlds/hooks.rs`):
- `listen(kind, sink)`: "keyboard" | "mouse" | "virtual" -> `bus.connect(kind, sink)` id (Python `connect`); unknown kind -> None.
- `stop(kind, id)`: `bus.disconnect(kind, id)`.
- `mouse_hook(acquire)`: `hooks.mouse_acquire()/mouse_release()`.
- `highlight(hold, holder)`: `holds.hold(holder)` / `holds.release(holder, 0)`.
`ProgramSource` (listener) uses the same three: `bus.connect`, `hooks.mouse_acquire/release` (replaces the debug log of `mouse_hook_acquire`/`release`), `holds`. Closes RUST-LISTEN-MOUSE and ACTWORLDS-HOOKS together.

### OSC incoming (RUST-LISTEN-OSC)
Python `incoming` = every packet `(address, args, peer)` (`osc.py:1180`), connected by Search Listen only when OSC is listening.
Smallest: add `fn incoming(&self, _address: &str, _args: &[Value], _peer: &str) {}` to `OscHost` (`os_win/osc_manager.rs:76-120`, default no-op like `learned`), call it once per packet in `OscManager::handle` before routing (the twin of `self.incoming.emit` at `osc.py:1180`, i.e. before the `handle_sync` check at `osc_manager.rs:~852`), and implement it in `AppOscHost` (`app/src/osc_host.rs:1513`) as a fan-out list (`add_incoming(Fn(&str,&[Value],&str)) -> id`, `remove_incoming(id)`, like `add_recorder`). `ProgramListen::start` then returns true when `OscManager::is_listening()` and connects to it, `stop(unhook_osc)` disconnects (Python `search_model.py:1238-1262`). No new thread.

### One highlight owner
Keep `HighlightHolds` (listentray `listener_host.rs:124`) as THE owner; delete `NoRun.held` (`main_window.rs:225-290`, TMP-83) and make `NoRun`'s three highlight methods call it (J3 replaces `NoRun` by the real Run port which holds `"run"`, `ui/backend.py:213`).

### Start/stop rules (match Python exactly)
- Keyboard hook: `HookHost::start()` at runtime build, i.e. where `Step::EventListener` is built (`runtime/mod.rs:391-402`) and not when `Options.no_hooks` (off-screen) or in test mode; `restart()` twin if the engine restarts; `stop()` in the existing `Step::EventListener` stop part (S3, `runtime/mod.rs:397-402` -> `Engine::close_listener`, `test_mode.rs:1424`).
- Mouse hook: only `mouse_acquire/release` from Listen, Record (and `stop()` at S3), counted; never started by Run.
- `Options.no_hooks` finally read here (retire TMP-37 for the hooks half).

### Files
New:
- `native/crates/app/src/hook_host.rs` (+ `hook_host/tests.rs`): `HookPort`, `RealHooks`, `NoHooks`, `FakeHooks` (cfg test), `HookHost`, `ProgramRecorderHooks`.
- `native/crates/app/src/program_bus.rs` (or keep in `listener_host.rs`): the four-stream bus (a rename/extension of `ListenBus`).
Touch (builder):
- `os_win/src/event_hook.rs`: `Shared::set_wake` (optional), a `MouseEvent -> core Event` helper may live in app.
- `os_win/src/osc_manager.rs` + `app/src/osc_host.rs`: `incoming` (G4).
- `app/src/test_mode.rs` (Engine): take the key receiver from a `HookFeed`, emit `bus.mouse`, expose `engine.hook_host()`.
- `app/src/listener_host.rs` (listentray branch): `ProgramSource::mouse_hook_*` -> `HookHost`; `ProgramListen::start/stop` -> OSC incoming; remove the two `dead_code` allows (TMP-401).
- `app/src/editor_worlds.rs` / `macro_world.rs` (actworlds branch): `RecorderHooks` impl passed by the switch (replaces `NoHooks` in `editor_worlds/tests.rs:39` for production).
- `app/src/runtime/mod.rs`: build `HookHost` at Step::EventListener, read `no_hooks`.
- `claude/program-map/02-devices-input.md`, `14-native.md`, `claude/plans/rust-port-temporary-code.md`: map, gaps (close RUST-LISTEN-MOUSE/OSC, ACTWORLDS-HOOKS, TMP-37 partly, TMP-83 highlight part, TMP-401).

### J3-OWN files (one-line installs for J3, not for the builder)
- `app/src/shell/program.rs`: where normal mode builds the Runtime (`:195-199`, TMP-82): pass `no_hooks` (already at `:181`) and `RealHooks` when `real_mode::enabled()`, else `NoHooks`: one line `HookHost::new(if real_mode::enabled() && !no_hooks {RealHooks} else {NoHooks}, bus, run_on)`.
- `app/src/shell/program_screens.rs` (if it is where the listener / recorder installs live): `relay::install(Arc::new(ProgramSource::new(bus, hooks, holds, program)), clock)` and `install_editors(src, WorldInputs { hooks: Arc::new(ProgramRecorderHooks::new(bus, hooks, holds)), .. })` (ACT-WORLDS J3 list item 9, `scratchpad/actworlds_j3_list.md:19`).
These are the only touches of J3-OWN files; the builder delivers a constructor `HookHost::for_program(...)` so J3 writes one call.

## 4. Safety (real hooks stay behind real_mode)

- `event_hook.rs:278-280` already refuses to install in `install()` when `real_mode::refused()` (off by default; `enable()` only in `main.rs:266` in normal mode; cargo/test always refuse). So even `KeyboardHook::start` in a test spawns a thread with a message loop but installs no hook (hook = None); `MouseHook::release` without acquire does nothing (test `mouse_users_count_without_hook`, `:695`).
- Existing test-mode fakes: the engine never touches `KeyboardHook`; `fake_key_send` (`outputs.rs:496`) is the injected `SendFn` of `WinKeySender` and pushes `KeyEvent`s straight into `Engine::hook_queue` (`test_mode.rs:482-520`), feeding the same `drain_key_events` / `key_heard` path as the real hook. Test mode has `no_hooks: true` (`main.rs:218`).
- The new owner must therefore: (1) have `RealHooks` constructed only where `real_mode::enabled() && !no_hooks` (J3 install), `NoHooks` otherwise; (2) never call `KeyboardHook::start` from `Engine::with` (test mode) - the test-mode `HookHost` is `NoHooks` and mouse feeds come from `FakeHooks`; (3) add a guard test like `test/unit/test_real_mode_guard.py` expects (no `RealHooks::new` outside the J3 install) and a Rust test that `RealHooks` under `cargo test` gets `is_running` true but `install` None (use the existing `real_mode::refused`); (4) tests drive `FakeHooks` which hands out `Receiver<KeyEvent>/<MouseEvent>` they can push into.

## 5. Builder split (parallel)

| Piece | Files | Needs | Parallel? |
|---|---|---|---|
| A. `ProgramBus` (4 streams, connect/disconnect/guard, mouse emit live) + merge of `ListenBus` and `EventFeed` contracts | `program_bus.rs` (or `listener_host.rs`), `editor_worlds/feed.rs` | contract: `connect(kind, Wants, sink)->Guard`, `emit_<kind>(&Event)` | first; B, D and E code to the contract |
| B. `HookPort`/`RealHooks`/`NoHooks`/`FakeHooks`/`HookHost` + mouse event conversion + key wake | `hook_host.rs`, `os_win/event_hook.rs` (`set_wake`) | A's contract (`bus.mouse`), `KeyEvent` flow | parallel with A against the contract |
| C. OSC `incoming` | `os_win/osc_manager.rs`, `app/src/osc_host.rs`, `ProgramListen` | none | fully independent |
| D. `ProgramRecorderHooks` + `ProgramSource` rewire + `HighlightHolds` single owner (delete `NoRun.held`) | `hook_host.rs` or `editor_worlds/hooks.rs`, `listener_host.rs`, `main_window.rs` (stub highlight methods) | A, B contracts; both branches merged first (J3-WIRE) | after merges; parallel with C |
| E. Engine wiring (take key receiver from `HookFeed`, emit mouse, `Step::EventListener` start/stop, read `no_hooks`) | `test_mode.rs`, `runtime/mod.rs` | B | after B |
| F. Tests/guards: fake mouse end to end, real_mode refusal, start/stop rules (keyboard always, mouse counted), carry-through Listen + Record + Search OSC | `hook_host/tests.rs`, `listener_host/tests.rs`, `editor_worlds/macro_world/tests.rs` | contracts | alongside A-E |
| G. Spec/map/tracker | `claude/program-map/02,09,14`, `claude/plans/rust-port-temporary-code.md` | none | own agent |

Must run after J3-WIRE merges both branches (the two bus designs live on separate branches). Suggested: A+B+C in parallel (3), then D+E (2), F and G throughout.

## 6. Open questions for the user

1. Two streams or one? Recommended: ONE bus (`ProgramBus`) for all four `EventListener` signals, with `EventFeed` and `ListenBus` merged into it (Python has one emitter). Alternative: keep both and accept two fan-outs.
2. "virtual" feed: Python's recorder and listener never connect `virtual_event` (only Run does). Recommended: `RecorderHooks::listen("virtual", ..)` returns `Some` from the bus but nothing emits until Run lands; or return None. Is "no recorder use of virtual buttons" correct to keep?
3. Mouse events with an unknown button (extra X button or wheel step: `MouseEvent.button == None`): Python emits them with identifier None; the listener/recorder then ignore them. Recommended: drop them in the bus conversion (no behaviour difference visible). OK?
4. Joystick emit point: listentray emits BEFORE the input module gate, actworlds AFTER it. Python emitted once (driver callback). Which is the spec? (page 02/14 section 12 decision needed; this study did not find a decision.)
5. Wake of the input thread from the hook thread: allow a `sync::Event::set()` inside the hook callback (short mutex, `try_lock`-style push already) or use a 20 ms polling pump (no work inside the hook, up to 20 ms latency)? Recommended: wake (Python ran the whole handler inside the hook callback, so this is lighter).
6. Off-screen/no_hooks: Python also makes Screen Saver Mode raw input answer "input hooks are off" (`screen_saver_mode.py:1424`). Confirm `no_hooks` should feed both (SSM already exists in `ssm.rs`).

## 7. Decisions (user, 2026-12-13 03:05, all option a, "approved as recommended")

| Q | Decision | Recorded |
|---|---|---|
| 1 | One `ProgramBus` for the four `EventListener` signals (joystick, keyboard, mouse, virtual), merging `ListenBus` and `EventFeed` | 14 s12 D-RUST-HOOKS-ONE-BUS |
| 2 | The recorder does not listen to virtual buttons; the `virtual` stream is reserved for Run | 14 s12 D-RUST-HOOKS-VIRTUAL |
| 3 | Mouse events with an unknown button (`button == None`) are dropped in the bus | 14 s12 D-RUST-HOOKS-MOUSE-UNKNOWN |
| 4 | The joystick event reaches the listener and recorder BEFORE the input-module check, as Python's driver callback did | 02 s12 and 14 s12 D-RUST-HOOKS-JOYSTICK-EMIT |
| 5 | The hook callback wakes the input thread directly (short, non-blocking set); no polling pump | 14 s12 D-RUST-HOOKS-WAKE |
| 6 | One `no_hooks` switch also drives Screen Saver Mode's "input hooks are off" answer | 14 s12 D-RUST-HOOKS-NO-HOOKS-SSM |

Build: split in section 5 (A bus, B HookHost, C OSC incoming, D recorder hooks and highlight owner, E engine wiring, F tests, G docs); gap HOOK-FEEDS on page 14 section 10. Not built yet.
