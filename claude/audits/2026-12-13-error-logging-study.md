# GremlinError logging: Python vs Rust (ERROR-LOG study, 2026-12-13)

Read-only study. Python from the `rust-port` checkout, Rust from branch `fu21-j3` (`git show` / `git grep`).
Nothing was built or run; every statement below was read in source. Items not read are marked **unverified**.

## What Python does (gremlin/error.py, read)

- `GremlinError.__init__` calls `logging.getLogger("system").exception(value)` when the thread-local `_quiet.depth` is 0. Subclasses call `super().__init__`, so every subclass logs too, **except `VJoyBusyError`** (calls `Exception.__init__`; "logged once by the output module").
- Level: ERROR. Text: the raw `value` (not `repr`). The line is written when the error is *made*, not when raised or caught: an error made and then swallowed (`except GremlinError: return fallback`, e.g. profile.py:219) is still logged.
- Subclasses outside error.py, all via the same constructor: `MissingOscInput` (condition.py:555), `ModuleFileDamaged` (modules/module_file.py:27), `ToscRefused` (osc_tosc.py:57), `DraftOutdated` (profile.py:447), `SameDevice` (swap_devices.py:29).
- `error.quiet()` is used at only 4 places: `osc_device_file.py:305` (load of OSC rows), `ui/osc_device_model.py:315` (row create), `action_plugins/condition/model.py:238` and `:316` (Joystick lookup in `joystick_present` / state restore). (`hidhide_driver.quiet` is a different class for trace lines; ignore it.)
- Traceback part: `.exception` outside an `except` block has no active exception, so CPython's `logging` appends `NoneType: None` after the message (CPython behaviour from memory, **unverified here**: no Python was run; no log sample in the repo shows it). Inside an `except` handler (constructed while handling another exception) the handled exception's traceback is appended. The new error's own stack is never shown (it is not raised yet). `log_feed.py:62` appends `formatException(record.exc_info)` to the Live text, so the extra line(s) reach the Live log; the file handler does the same through `Formatter` (log_file.py, **not read in detail**).

## Python raise sites (raise-statement counts, `git grep`, rough: some helpers return errors, e.g. osc_rows.py:204)

| Subsystem | Files (count) | Sites | Inside `quiet()` |
|---|---|---|---|
| Profile, library, tree, UI models | profile.py 27, base_classes 6, tree 5, ui/action_models 5, ui/option 4, ui/profile 3, profile_switch 2, ui/action_model 2, ui/input_identifier 1, swap_devices 1 (SameDevice) | 56 | none |
| Utilities, config, input cache | util.py 27, input_cache 6, config 1, spline 1, device_initialization 1 | 36 | none |
| Keyboard, macro, mouse | keyboard 3, macro 3 (MouseError at macro.py:1092) | 6 | none |
| Logical devices | logical_device.py 12 | 12 | none directly (rows are made by OSC-style paths, **unverified**) |
| OSC rows | osc_rows 24 (+1 helper), osc_pattern 1 | 25 | yes, from `osc_device_file.py:305` and `osc_device_model.py:315` callers only |
| User scripts, plugins, runner | user_script 9, plugin_manager 9, code_runner 2 | 20 | none |
| Action plugins | condition.py 15, change_mode 3, hat_buttons 3, merge_axis 3, response_curve 3, and 20 more files at 1-2 each (53 in 25 files) | 53 | `condition/model.py` 238 and 316 catch around a lookup (the raise sits in `ca.Joystick()[...]`) |
| vJoy (outside the named folders, counted for completeness) | vjoy/vjoy.py 26, vjoy_interface.py 1 | 27 | none; `VJoyBusyError` is never logged |

Total in `gremlin/` + `action_plugins/`: about 208 raise sites; the 56 files that mention these classes also hold `except` sites (26 `except ...GremlinError/ProfileError/PluginError` lines).

## Rust today (fu21-j3)

`GremlinError` (core/src/error.rs) is a plain `thiserror` enum with 14 variants; variants are built directly at roughly 300 sites (about 50 files; biggest: ui/facade 19, core/input_thread 14, scripting 12, wiring 10, drivers/fakes 10). It logs nothing when made. Logging is done by hand, in four different shapes:

1. **Own quiet-aware type, OSC only.** `core/src/osc_rows.rs` has `Quiet` (= Python `quiet()`) and `RowError::new`, which logs `log::error!(target:"system","{value}")` unless quiet. `osc_device_model.rs:333` enters `Quiet`, and osc_rows.rs:1105 does too. `logical_rows.rs:15` states it relies on `RowError`. Same text, ERROR, no traceback line.
2. **Log in the constructor of one type.** `module_file_io.rs` `ModuleFileDamaged::new` logs `value()` at ERROR (comment names `GremlinError.__init__`). Same text and level; no quiet guard.
3. **Log next to the construction.** `drivers/vjoy_output.rs:108` `fail()` logs then returns `GremlinError::VJoy`; `core/src/wiring.rs:828` logs `{text}` ERROR for `LoadRefusal::Gremlin` ("logs itself where it is raised"); `ui/src/action_editors.rs` `SlotError::gremlin` carries the ERROR line as `Effect::Log`; `ui/src/device_library_ops.rs` `Failure::with_logger`; `core/src/dest_text.rs` `gremlin_error` fact. In `ui/src/python.rs`, `log_start_failed` and `log_exception` (TMP-651) log `message` then `Type: message` at ERROR, the one place that imitates the traceback tail.
4. **Not logged at all** in the sites sampled: `profile_xml.rs`, most of `wiring.rs` (`Profile` errors), `actions/condition.rs`, `response_curve.rs`, `macro_action.rs`, `tempo.rs`, `change_mode.rs`, `map_to_mouse.rs`, `input_thread.rs` (its `NotRunning`/`Timeout` are Rust-only; some are logged at warn by the caller), `scripting/lib.rs` (callers log other texts, e.g. `script callback: {e}`). `condition.rs:528` logs a different, caller-written line ("ConditionAction: Error executing condition - {e}"), as Python's catch-site does in addition to its construction line.
- `keys.rs:272/306` log the message at **WARN**, then return `Keyboard(msg)`. Python's construction would log at ERROR. Whether Python also logs a warning at that site was **not checked**; level may differ.
- The Python bridge (`gremlin/ui/rust_install.py:8592`, `GremlinError(text)  # logs it as Python's XboxError did`, and :6802) builds a Python error only to log. Hybrid code; goes away with the bridge.

Not every Rust site was read; the sampled ten files (profile_xml, wiring, input_thread, condition, response_curve, macro_action, vjoy_output, keys, scripting/lib, stores) are the basis for "most sites log nothing".

## Table: subsystem x Rust

| Subsystem | Python sites | quiet? | Rust logs? where | Same text / level? |
|---|---|---|---|---|
| Profile, library, tree, UI models | 56 | no | Mostly no. Load failures return `py_failure` text to the caller; mode-parent warnings are logged (WARN, same as Python's explicit warning). | Construction line missing (ERROR, raw value) |
| Utilities, config, input cache | 36 | no | Not sampled (config.rs logs its own lines, e.g. "Settings could not be saved") | **unverified** |
| Keyboard, macro, mouse | 6 | no | keys.rs logs WARN + returns error; macro_action logs a different caller line | Level differs (WARN vs ERROR), **unverified** for Python's own warning |
| Logical devices | 12 | no | Yes via `RowError` (osc_rows.rs) and wiring.rs:828 | Same text, ERROR; check no double line |
| OSC rows | 25 | yes (2 callers) | Yes, `RowError` + `Quiet`, guarded as Python | Same text and level; no traceback line |
| User scripts, plugins, runner | 20 | no | scripting/lib.rs: mostly no at construction; callers log other texts | Missing / different |
| Action plugins | 53 | 2 lookups | condition/response_curve/tempo/...: no at construction; condition.rs:528 caller line | Missing |
| vJoy | 27 | no (Busy never logged) | vjoy_output `fail()` yes; some `VJoy(...)` at 292, 307, 361+ no | Partly same; `VJoyBusy` not logged = matches Python |
| Rust-only (Timeout, NotRunning, ThreadStart, Io, LoggerInstalled) | 0 | n/a | per caller | no Python counterpart; must not log at construction (ThreadStart already logged as `RuntimeError` by `log_start_failed`) |

## Recommendation: one owner in `core/src/error.rs`

Python's rule is "making the error logs it, unless quiet". The only owner that can match that for every site is the constructor, not the callers.

1. Move `Quiet` (and its `QUIET` thread-local) out of `osc_rows.rs` into `error.rs`; `RowError::new` then calls the same function (keeps one guard, test hook `LOGGED` can move with it).
2. Make the Python-counterpart variants constructible only through functions (`GremlinError::gremlin(msg)`, `::profile`, `::keyboard`, `::mouse`, `::missing_implementation`, `::vjoy`, `::vjoy_concurrency`, `::plugin`) that call `log::error!(target: "system", "{msg}")` unless `Quiet` is active. Enforce it by making the payload an opaque newtype with a private constructor, so a direct `GremlinError::Profile(...)` fails to compile; the ~300 existing sites change mechanically. `VJoyBusy`, `Timeout`, `NotRunning`, `ThreadStart`, `Io`, `LoggerInstalled` keep their direct form and never log at construction (as Python for `VJoyBusyError`; the others have no Python counterpart).
3. Delete the hand-written copies in the same change: `ModuleFileDamaged::new` log, `vjoy_output::fail` log, `wiring.rs:828`, `SlotError::gremlin`'s `Effect::Log`, `RowError`'s own log, and `keys.rs` WARN lines if Python has none (check first).
4. Add a guard test (design-for-change): a source scan that fails on `GremlinError::<Variant>(` outside `error.rs`, and a test that a made error produces one ERROR line, none under `Quiet`, none for `VJoyBusy`.

Risks:
- **Double logging**: every site listed in 3 logs at construction already; if one is left, the user sees two lines. Python itself double-logs where callers also log (e.g. a catch-site line after the construction line), so Rust should keep those caller lines, only the construction line is new.
- **Rust-only errors**: sites that build a Profile/Gremlin error purely as Result plumbing (e.g. `map_err(|e| GremlinError::Profile(e.to_string()))` wrappers around a parse error) would log where Python wraps a plain `ValueError` without logging. Each site needs a Python counterpart check; otherwise move them to a non-logging internal error that converts at the boundary. This is the main work and risk.
- **Swallowed errors**: Python logs errors that are made and discarded (`except GremlinError: return fallback`). Matching this adds ERROR lines wherever Rust ports that pattern (e.g. `map_to_xbox.rs` `quiet()` helper, `joystick_present`); wrap with `Quiet` only where Python does.
- **Logger not installed / hot paths / recursion**: errors made before `log::init` or in tests go to nowhere or a different logger; `LoggerInstalled` must never log. Per-event error construction on the input thread logs per event, same as Python.
- Thread-local `Quiet` only covers the making thread, same as Python.
- Tests that capture the log (`osc_rows::LOGGED`, wiring/vjoy tests) change counts.

## Traceback part

Python writes the message and, per CPython, a second part: `NoneType: None` when made outside an `except`, or the handled exception's traceback when made inside one (**unverified here**). Python frames of the construction are never printed. Rust cannot reproduce Python frames; options:
- a) log the message only (what `RowError`, `fail()`, `wiring` do now): the one-line difference is invisible except the extra line;
- b) add the tail line: `NoneType: None` for the common case, and `Type: message` of the caught cause when constructed inside a handler (precedent: `python.rs log_exception` / `log_start_failed` write `RuntimeError: <why>` as the traceback tail);
- c) a spec decision on whether the extra line is wanted. Recommendation: check one real Python system log first to confirm what is written, then do (a) or (b) in the same owner. No spec change is proposed; this is a gap against Python's behaviour.

Effort: no timing row for "single-owner constructor change across ~300 sites"; rough guess, not from timings.md: the owner plus guard test is small, the per-site Python-counterpart review is the bulk and splits by crate.
