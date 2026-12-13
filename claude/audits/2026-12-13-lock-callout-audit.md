# Lock call-out audit (LOCK-AUDIT, 2026-12-13)

Read-only audit of branch `fu21-b6` (bf4eec4db), `native/crates` (core, app, ui, ui_shim,
drivers, os_win, actions, scripting, input_tester). Question: where is a Mutex/RwLock guard
(or a lock held by a `with*`/`state()` helper) alive while the code calls out: a callback,
hook or closure, a notice hub send, a Tracer method, `log::*`, a main-thread wait, another
owner's locking method, a Python call (GIL), or a blocking driver/OS call.

Why: two freezes today were lock-order bugs: the Screen Saver Mode `tick` calling
`Tracer::snapshot_changed` under its lock, the Tracer calling the Screen Saver Mode snapshot
provider under its own lock, which locked Screen Saver Mode again on the same thread
(`2026-12-13-hang-0733.md`); and Config making and logging errors under its mutex
(HANG-FIX). SSM-DEADLOCK is fixing the `tick` spot (core/src/screen_saver.rs) and the
Tracer snapshot spot (core/src/trace.rs `write_snapshot`/`snapshot_changed`/`snapshot_text`
calling providers under `state()`); those two are not repeated here.

## Method

- A source scan (scripts kept in the session scratchpad, not in the repo) over every non-test
  `.rs` file: (a) guards bound with `let g = <lock>` and the call-outs before the guard's
  block ends or `drop(g)`; (b) `if let` / `match` / `for` heads holding a lock temporary
  (edition 2021 keeps that guard alive for the whole body, else branch included); (c)
  closure-under-lock helpers (`with`, `with_open`, `with_profile`, `edit`, `st`, ...) and the
  closures passed to them. Then each hit was read by hand; false positives dropped (plain
  `if cond(lock(..))` drops its guard before the body, `let x = lock(..).clone();` drops at
  the statement end).
- Every path below was traced in the code; nothing was run. "Proven path" means every step
  is in the code and the same mechanism hung the program today; it was not reproduced live.

## Ranked table

Ranks: **proven path** (code path verified end to end, same mechanism as a real hang),
**plausible** (a real call-out under the lock with a reachable way back or a long stall, one
step not verified), **theoretical** (the shape is wrong but no way back was found).

| # | file:line (fu21-b6) | lock held | call-out | path to deadlock / threads | rank | fix hint |
|---|---|---|---|---|---|---|
| 1 | core/src/screen_saver.rs:1258 (`stop`), reached from `apply` 1199-1200 and `shutdown` 1217-1222 | SSM `inner` (via `with`, 946) | `(self.trace.snapshot_changed)()` when a hold was active | Same thread (main): `with` holds `inner` -> `Tracer::snapshot_changed` (trace.rs:983) locks Tracer state -> provider `snapshot_text` (ui/src/backends/screen_saver.rs:537) -> `manager.hold_now()` (screen_saver.rs:2208) -> `with` -> `inner` again: self-deadlock. Needs tracing on, the Screen Saver Mode section registered, and a hold active (full screen / controller) when Screen Saver Mode is switched off or the program shuts down. Not the `tick` spot SSM-DEADLOCK names (1505) | proven path | Push it to `i.deferred` (the `with` helper already runs deferred calls after unlock, 946-956), as 1505 should; or the trace.rs fix (providers outside the Tracer lock) removes it too. SSM-DEADLOCK: please confirm 1258 is in scope |
| 2 | core/src/trace.rs:1873-1881 (`set_keep_on`) | Tracer `state()` | `register_keep_on` + `config.set(...)` -> `Config::after_change` -> `on_change` hook; `log::error!` | `if let Some(config) = self.state().config.clone() {` keeps the Tracer guard for the whole body (edition 2021). `on_change` is the watchdog's `main.post` in the Rust program (non-blocking), but in the hybrid it is the facade's Python callback under `with_gil` (ui/src/facade/config.rs:256-263): Tracer lock -> GIL, while any Python thread holding the GIL that writes a trace line takes GIL -> Tracer lock (lock-order deadlock, Python thread vs main), and a Python `on_change` that traces deadlocks the same thread. Separate from the snapshot spot | plausible (hybrid); theoretical in the Rust-only program | `let config = self.state().config.clone(); if let Some(config) = config { ... }` (`keep_on` 1862 already uses let-else, which is fine) |
| 3 | core/src/screen_saver.rs: `with` bodies, e.g. `apply` 1153-1213 (`self.listener.start()` 1177, `self.input.restart()` 1176, `apply_controller` 1197), `stop` 1245 (`self.listener.stop()`), `tick_inner` 1450 and `fire_power_off` 1647 (`call_hook` -> `after_input` / `before_power_off` device hooks), trace lines throughout | SSM `inner` | OS hook start/stop (listener thread), device hooks that switch devices off, `Tracer` line methods | Main thread. Hooks' contract is only a comment (960-961: "must return fast and never call the mode"); a hook that blocks (driver/pnputil) freezes the window with the lock held, and a hook that reads the mode deadlocks. Trace lines under `inner` are SSM -> Tracer order; once item 1 and the trace.rs fix land there is no Tracer -> SSM edge left, so the order is safe | plausible (stall); theoretical (deadlock) | Same `deferred` route for hooks and listener start/stop, or collect "what to do" under the lock and do it after; enforce the hook contract with a test hook that calls back into the mode |
| 4 | ui/src/health_python.rs:68-74, ui/src/search_python.rs:107-112 | `self.cache` Mutex | `self.call(..)` -> `with_gil` -> Python `rows_json` | Hybrid: thread A holds `cache`, waits for the GIL; thread B holds the GIL in Python and its code reaches `rows()` -> waits for `cache`: GIL / lock inversion. Same thread if `rows_json` calls back into `rows()` | plausible (hybrid only) | Read `known` under the lock, drop it, call Python, then lock again to store |
| 5 | core/src/trace.rs:1381-1384 (`wiring`), 1391-1433 (`output`), `input_add` | Tracer `state()` | `label()` closure | The label is the ModuleSources labeler (app/src/test_mode.rs:686-690 -> app/src/module_sources.rs:248 `control_label` -> `gate_sources` 125-146: `devices`, `as_input` locks, Config `inner`). Those owners never call the Tracer under their locks today, so no cycle; same "Tracer calls out under its state" shape as the hang | theoretical | Make the label before taking `state()` (only when the input is ticked: check, drop, label, lock again), as part of the trace.rs provider fix |
| 6 | core/src/trace.rs:1771-1776, 1797-1812 (`attach_config`) | Tracer `state()` | `config.value(...)` via the `text`/`number` closures | Tracer -> Config order. Config never calls the Tracer under its lock (HANG-FIX), so no cycle | theoretical | Read the values first, then lock and store |
| 7 | app/src/test_mode.rs:1449-1458 (`handle_event`), 1460-1470 (`on_timers`), 1502-1520 (`stop_run`), 1655-1658; app/src/test_mode/main_run.rs:208-222 | engine `wiring` Mutex (whole event dispatch) | `process_event` (actions, outputs -> vJoy/ViGEm writes, Tracer lines), `after()` -> `feedback.mode_changed()`, `note_last_mode` -> `WindowEvents::note_last_mode` (app/src/main_run.rs:255) -> `ProfileHost::profile_path` (slots lock) + `modes.note_mode` | Input thread holds `wiring` -> engine `state` -> ProfileHost `slots`. Reverse edge not found: `OpenProfile::with` closures under `slots` reach `editing_locked` -> `run_active` (engine state, not `wiring`). Hub sends from the input thread are queued (Auto off-main). The quit path uses a bounded `call_wait` | theoretical (long-held lock; any future Direct notice subscriber or slots->wiring call closes the cycle) | Return mode changes / last-mode notes from the locked block and do them after unlock, as `load_requested` already does for loads |
| 8 | app/src/profile_host.rs:411-413 (`with_open`), 904-913 (`OpenProfile::with`), 924-926 (`ScriptProfile::with_profile`); callers in core/src/library_profiles.rs (474 `change(profile, true)`, 612-617 `ProfilePort::read` runs the caller's `f`) | ProfileHost `slots` | caller closures; model callbacks `other_unsaved` (held layouts lock), `edit_lock` (engine state) | A scan of every closure passed to these helpers found no hub send, Tracer call, `call_wait` or GIL inside; sends happen after (e.g. app/src/modules_world/store_calls.rs:166). `OpenProfile::with` subscribes a Direct `ProfileChanged` handler around `f` expecting a send inside `f`; none exists today, and a send there would run every Direct/Auto-on-main subscriber under `slots` | theoretical (design hazard) | Keep sends out of the closures; a guard test (below) on these helpers |
| 9 | app/src/listener_host.rs:386-388 (`stop`), 346-358 (`listener`) | `listener` slot | `InputListener::set_enabled(false)` (if-let temporary keeps the slot); `relay::make` | set_enabled runs the relay effects (next row) with the slot held; `done` is not called on disable (rules effects CancelAbort, Disconnect, Release). No way back to the slot | theoretical | `let l = lock(&self.listener).clone(); if let Some(l) = l { .. }` |
| 10 | ui/src/input_listener/relay.rs:210-237 (`set_enabled`/`run`), 286-296 (`abort`), 299-313 (`send`) | relay `state` | `source.connect` / dropping the bus guard (ProgramBus `connections`), `mouse_hook_acquire/release` (HookHost `state` -> hook thread start/stop, bounded wait), `hold/release_highlight` (holds state + `clock.call_after`) | `send` runs on the input thread from the bus. ProgramBus `emit` (app/src/program_bus.rs:126-137) and HookHost `drain_mouse` (app/src/hook_host.rs:297-312) call with no lock held, so no cycle; the last listener's mouse release can stall the input thread up to the hook stop limit | theoretical (bounded stall) | Collect the effects under the lock, run them after (`finish` already does this for `done`) |
| 11 | app/src/hook_host.rs:220-227, 249-257 | HookHost `state` | `port.mouse_release()` / key stop: waits (bounded) for the hook thread | The hook thread only calls `wake` (posts); a hook that needed `state` would stall the release to its limit | theoretical | Take the port action out of the lock (swap the receiver out, then stop) |
| 12 | core/src/history.rs:1125-1129 | `written` | every written listener | Listener is `history_model::written` (queues to live models); a listener that adds a listener self-deadlocks | theoretical | Clone the listeners out (store `Arc<dyn Fn>`), call after |
| 13 | ui/src/device_library_ops.rs:594-597 (`Steps::clear`) | `on_cleared` | `tell()` | Only tests set the listener (`set_on_cleared` has no program caller) | theoretical | Clone the `Arc` out first |
| 14 | ui/src/action_editor_backend/condition.rs:782-791 | condition `state` | `backend.record(handle)` (RustEditorBackend `records` lock) | Order condition state -> records; no reverse edge found | theoretical | Collect handles first, ask the backend after |
| 15 | core/src/log_feed.rs:236-243 (`stop`) | `control` | `(self.saved_level)()` -> app/src/logs.rs:153-167 -> Config `exists`/`value` | Order control -> Config; Config does not call `apply_level` under its lock | theoretical | Read the saved level before taking `control` |
| 16 | core/src/config.rs:892-905 (`register`), 986-997 (`purge_unused`), 743-763 (`after_change`: `timer.cancel()`, `clock.call_after`, which logs on failure, clock.rs:96) | Config `inner` | `log::warn!/info!/error!` | The program logger (core/src/log_feed.rs `FeedLog`, app/src/logs.rs `ProgramLogs`) never reads Config per line, so no cycle; but this breaks the HANG-FIX rule "no log line while the Config mutex is held" (D-14) | theoretical (rule breach) | Collect the messages, log after unlock, as `set_changed` 1024-1050 does |
| 17 | app/src/watchdog.rs:288-290 (`stop`); app/src/shell/qt_log.rs:198-201 (`uninstall`) | `thread` slot; `ACTIVE` | `handle.wait(STOP_LIMIT)`; `reader.wait(STOP_WAIT)` | if-let temporaries hold the slot during a bounded wait; the threads do not take those slots | theoretical (bounded) | Take the handle out in its own statement, then wait |
| 18 | ui/src/input_identifier_python.rs:88-94, 107-116; ui/src/facade/py_bridge.rs:163-171 | `BACKEND`/slot RwLock read; change-slot Mutex | Python `call_method1`; the change closure inside a Python callback | Hybrid only; writers are set-once installs | theoretical | Clone the `Py` handle out, drop the guard, call |
| 19 | core/src/trace.rs:440-455 (`open_file`), 1901-1914 (rotation) | Tracer `state()` | `log::error!`, file create/remove | Logger never touches the Tracer: no cycle; disk I/O under the Tracer lock slows every tracing thread | theoretical (stall) | Fine to leave; note for the trace.rs rework |
| 20 | os_win/src/sendinput.rs:385-387 | key-queue `shared` | `log::warn!` | Logger is a leaf lock | theoretical | Log after unlock |

Counts: proven path 1, plausible 3 (items 2, 3, 4), theoretical 16. Excluded as being fixed
by SSM-DEADLOCK: screen_saver.rs `tick` (1505) and trace.rs `write_snapshot` /
`snapshot_changed` / `snapshot_text` calling providers under `state()`.

Checked and clear: `NoticeHub` (`MainThread` has only `post`, no main-thread wait exists in the
program); `call_wait` callers (test_mode.rs 1383, 1700, 2319: no lock held, all bounded);
`ProgramBus`; driver event callbacks; the ui `LIVE` model lists (`handle.queue` only posts);
`HeldLayouts::tell`; `hub.send` under a bound guard: none found.

## Patterns to copy (already right)

- core/src/notices/hub.rs:164-200 `Hub::send`: copies the subscriber list under the lock,
  calls each with no lock held (`may_call` re-checks).
- core/src/screen_saver.rs:946-956 `with`: anything pushed to `inner.deferred` runs after the
  lock is let go (the tool for items 1 and 3).
- core/src/modules.rs:1550-1561 `TraceTap::with`: copies the tracer and labeler out, then calls.
- core/src/config.rs:1016-1050 `set_changed` (error made and logged after unlock),
  738-742 (`on_change` cloned out), 1190-1240 `save_file` (sink called after `drop(inner)`).
- core/src/held_layouts.rs:246-256 `tell`, core/src/log_feed.rs `changed`, core/src/trace.rs
  902-907 `run_hooks`: listeners cloned out, called after.
- app/src/program_bus.rs:126-137 `emit`; app/src/hook_host.rs:278-312 `drain_keys` /
  `drain_mouse`: take under the lock, handle after.
- drivers/src/events.rs:125-131: the driver's callback thread uses `try_read` and never waits.

## Guard recommendation

1. **Source scan test** (like `test/unit/test_temporary_code.py`, or a Rust test in core over
   `include_str!` of the sources): fail on
   - an `if let` / `match` / `for` / `while let` head that holds a lock temporary
     (`lock(&..)`, `.lock()`, `.read()`, `.write()`, `self.state()`) and has a call-out in its
     body (items 2, 9, 17 are this edition-2021 trap);
   - a bound guard (`let g = lock(..)` and the crate's guard helpers) whose scope, before
     `drop(g)` or the block end, has a call-out token: `snapshot_changed`, `write_snapshot`,
     `tracer.`, `.trace(`, `(self.trace.`, `hub.send` / `notices.send` / `send_notice`,
     `call_wait`, `with_gil`, `(self.<field>)(`, `hook(`, `listener(`, `tell(`;
     and `log::` inside Config's guards (D-14);
   - the same tokens inside a closure passed to a known closure-under-lock helper (`with`,
     `with_open`, `with_profile`, `OpenProfile::with`, `edit`).
   An explicit `// LOCK-OK: <reason>` on the line allows a reviewed exception. The scan used
   for this audit found these items with few false positives; it can seed the test.
   Also turn on clippy's `significant_drop_in_scrutinee` and `significant_drop_tightening`
   (nursery lints) in `[workspace.lints.clippy]`; moving to edition 2024 shortens `if let`
   temporaries and removes item 2's class.
2. **Debug lock-order checker** in `core::sync::lock` (the helper most code already uses): in
   test and debug builds each lock gets a name, a thread-local stack records what the thread
   holds, and it panics with both names and a backtrace on (a) taking a lock the thread
   already holds (today's hang becomes a test failure instead of a frozen window), and (b) an
   order edge that closes a cycle with edges seen before (lockdep style). A guard test then
   requires `sync::lock` instead of raw `.lock().unwrap*` (about 1,000 raw sites today).
3. **Regression tests on the real path**: tracing on with the Screen Saver Mode section
   registered, a hold active, then Screen Saver Mode switched off and the program shut down
   (item 1); `set_keep_on` with an `on_change` hook that writes a trace line (item 2).
