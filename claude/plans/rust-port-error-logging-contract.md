# Contract: errors log when made (D-14-ERRORS-LOG-WHEN-MADE), 2026-12-13

Written by ERR-CONTRACT (read-only design helper). Implements the user decision
`claude/decisions.md` D-14-ERRORS-LOG-WHEN-MADE. Background: `claude/audits/2026-12-13-error-logging-study.md`.
Rust read from branch `fu21-j3` (head 3e8710bb5) with `git show` / `git grep`; Python from the
`rust-port` checkout. Nothing was built or run. Anything not read is marked **unverified**.

Spec line for the commits: `Spec: none (no behaviour change)` is wrong here (new ERROR lines appear);
use the decision ref: `Spec: decisions D-14-ERRORS-LOG-WHEN-MADE` (the lead confirms the page/ref).

## 0. Order of work

1. **Step 0, owner + mechanical compile fix (one agent, all crates).** The payload type change breaks
   every crate at once, and `ui`/`app` depend on `actions`, `drivers`, `scripting` (Cargo.toml read),
   so no group can compile until every crate compiles. Step 0 therefore: writes the owner (section 1),
   moves `Quiet`, and converts **every** site mechanically to the logging constructor (`GremlinError::Profile(x)`
   -> `GremlinError::profile(x)`; patterns `GremlinError::Profile(m)` keep their shape, `m` is now
   `ErrorText`: add `.as_str()` / `.into_string()` where it is used as a `String`). No per-site judgement,
   no deletions except `RowError::new`'s own log (it can no longer read `QUIET`). Step 0 waits for
   `fu21-tracegaps` to be merged (section 4). Model: Sonnet (contract work).
2. **Groups G1-G5 in parallel** (section 2), each from the step-0 commit: per-site Python-counterpart
   check (switch Rust-only plumbing to `ErrorText::unlogged`), delete the group's hand-written log copies,
   add the group's one double-log test (section 3).

Between step 0 and the groups, sites whose hand-written copy is still there log twice; this exists only
on the batch branch, never in a commit on its own (one batch commit after G1-G5 merge).

## 1. The owner API (`native/crates/core/src/error.rs`)

```rust
/// The text of a GremlinError that Python logs when it is made (`GremlinError.__init__`).
/// The field is private: the only ways to get one are `made` (logs unless quiet) and
/// `unlogged` (Rust-only plumbing; needs an `// UNLOGGED:` comment, see the guard).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorText(String);

impl ErrorText {
    /// Python `GremlinError.__init__`: writes `value` at ERROR on the "system" log unless
    /// this thread is `Quiet`.
    pub fn made(value: impl Into<String>) -> Self;
    /// A text Python never logs at this point (a Rust-only wrapper with no Python
    /// GremlinError). The call line or the line above carries `// UNLOGGED: <why or Python ref>`.
    pub fn unlogged(value: impl Into<String>) -> Self;
    pub fn as_str(&self) -> &str;
    pub fn into_string(self) -> String;
}
impl std::fmt::Display for ErrorText { /* the raw text */ }
// No From<String>, From<&str>, Default, Deserialize: they would make an ErrorText without logging.

#[derive(Debug, thiserror::Error)]
pub enum GremlinError {
    #[error("{0}")] Gremlin(ErrorText),               // GremlinError
    #[error("{0}")] Profile(ErrorText),               // ProfileError
    #[error("{0}")] Keyboard(ErrorText),              // KeyboardError
    #[error("{0}")] Mouse(ErrorText),                 // MouseError
    #[error("{0}")] MissingImplementation(ErrorText), // MissingImplementationError
    #[error("{0}")] VJoy(ErrorText),                  // VJoyError
    #[error("{0}")] VJoyConcurrency(ErrorText),       // VJoyConcurrencyError
    #[error("{0}")] Plugin(ErrorText),                // PluginError
    // Silent, unchanged (String payloads, built directly):
    #[error("{0}")] VJoyBusy(String),    // Python VJoyBusyError calls Exception.__init__: never logged
    #[error("{0}")] Timeout(String),     // Rust-only
    #[error("{0}")] NotRunning(String),  // Rust-only
    #[error("can't start new thread")] ThreadStart { name: String, #[source] source: io::Error }, // Rust-only (logged as RuntimeError by ui python.rs log_start_failed)
    #[error("{context}: {source}")] Io { context: String, #[source] source: io::Error },      // Rust-only
    #[error("A logger is already installed")] LoggerInstalled, // Rust-only; must never log (no logger yet)
}

impl GremlinError {
    pub fn gremlin(value: impl Into<String>) -> Self;               // Self::Gremlin(ErrorText::made(value))
    pub fn profile(value: impl Into<String>) -> Self;
    pub fn keyboard(value: impl Into<String>) -> Self;
    pub fn mouse(value: impl Into<String>) -> Self;
    pub fn missing_implementation(value: impl Into<String>) -> Self;
    pub fn vjoy(value: impl Into<String>) -> Self;
    pub fn vjoy_concurrency(value: impl Into<String>) -> Self;
    pub fn plugin(value: impl Into<String>) -> Self;
    pub fn is_vjoy(&self) -> bool; // unchanged
}

/// `gremlin.error.quiet()`: GremlinErrors made on this thread while it lives are not logged.
/// Moved from osc_rows.rs. `!Send` so it is dropped on the thread that entered it.
#[must_use]
pub struct Quiet { _thread_bound: std::marker::PhantomData<*const ()> }
impl Quiet { pub fn enter() -> Self; }   // QUIET depth + 1
impl Drop for Quiet { fn drop(&mut self); } // depth - 1 (saturating)

thread_local! { static QUIET: Cell<u32> = const { Cell::new(0) }; } // private to error.rs
```

The one log call (private fn in error.rs, used only by `ErrorText::made`):
`if QUIET.with(Cell::get) == 0 { ::log::error!(target: "system", "{value}"); }`

- **Logger/target (read):** the Rust system log is the `log` facade with the process logger
  `core::log::SystemLog` installed by `core::log::init` (log.rs:191 `set_logger`); "system" is the
  target every system line uses (log.rs:213 panic hook, osc_rows.rs:95 `RowError::new`,
  vjoy_output.rs:108); `core::log_feed.rs:39` maps target "system" to "System" in the Live feed.
- **Text:** the raw value, as Python's `logging.getLogger("system").exception(value)` (read in
  gremlin/error.py). Level ERROR. No traceback tail (study option a; Python's extra `NoneType: None`
  line is **unverified** and stays an open point, section 5).
- **Display unchanged:** `GremlinError`'s `to_string()` stays the raw text (today's behaviour).
  Python's `GremlinError.__str__` is `repr(value)` (read); `RowError`/`SlotError` already show `repr`.
  Not changed by this contract (open point 2).
- **Rust-only variants:** keep their direct form and `String` payload; no constructor function,
  never log when made. `VJoyBusy` likewise (Python `VJoyBusyError` skips `GremlinError.__init__`).
- **Other Rust types that stand for a Python GremlinError** are made from an `ErrorText::made(..)`
  and lose their own log call: `osc_rows::RowError` (step 0), `module_file_io::ModuleFileDamaged`,
  `ui::action_editors::SlotError::gremlin`, `ui::action_editor_backend::macro_tag::gremlin_error`,
  `core::dest_text::DestFacts::gremlin_error` (the fact method goes; the text is made where it
  is raised). `scripting/src/macros.rs gremlin_error` builds a real Python object from the scripting
  stub `stubs/error.py` (its `__init__` does not log, read): out of scope, Python-side.

### Guard tests (in error.rs `#[cfg(test)]`)

1. **Type guard:** direct construction of a Python-counterpart variant is impossible outside error.rs
   (the `ErrorText` field is private). Plus a source scan, in the style of
   `core threads::tests::only_this_module_starts_threads` (threads.rs:508), walking
   `CARGO_MANIFEST_DIR/../` (every crate's `src`), that fails on:
   - `ErrorText(` outside `core/src/error.rs`;
   - `impl From<...> for ErrorText` or `impl Default for ErrorText` anywhere;
   - an `ErrorText::unlogged(` line without `// UNLOGGED:` on the same or the previous line.
2. **Behaviour:** with `core::log::tests::test_log()`, a made `GremlinError::profile("<unique>")` gives
   exactly one `ERROR <unique>` line; inside `Quiet::enter()` none; nested `Quiet` restores; a
   `VJoyBusy`, `Timeout`, `LoggerInstalled` give none; `ErrorText::unlogged` gives none.
3. `osc_rows::LOGGED` (cfg(test) thread-local) moves to error.rs (same shape) so existing OSC tests
   keep their per-thread count; it is pushed by the private log fn.

## 2. Site sweep split

Counts: `git grep -n -E "GremlinError::[A-Za-z]+" fu21-j3 -- native/` = 274 lines in 85 files.
Without error.rs and error/parity_tests.rs: 160 Python-variant constructions, 47 Python-variant
pattern/match lines, 47 Rust-only-variant lines (no change). Plus aliases `use ... GremlinError as E`
in app/history_host.rs:211 and ui/profile_qml.rs:107 (patterns only). Counts are per line from a
heuristic split (match arms vs constructions); the compiler is the real list after step 0.

"cons" = Python-variant constructions, "pat" = pattern lines.

### G1 core: profile, model, wiring, stores (~34 cons, 18 pat)

Files: core/src/profile_xml.rs (6 cons, 2 pat), profile_model/mod.rs (3, 3), profile_model/library_ops.rs (2, 1),
profile_model/modes.rs (1), profile_model/scripts.rs (4), profile_model/settings.rs (1), profile_model/tests.rs (1, 2),
wiring.rs (8, 2), stores.rs (6, 1), action_tree.rs (1), library_profiles.rs (0, 2), script_list/variable.rs (0, 2),
script_list/tests.rs (1), device_pack.rs (0, 1), library_copy.rs (Rust-only only).
Hand-written logs to delete: wiring.rs:828 `log::error!(target:"system","{text}")` for `LoadRefusal::Gremlin`
(make the refusal hold an `ErrorText::made`, or build it with `GremlinError::gremlin`).
Likely Rust-only plumbing (check against Python, mark `UNLOGGED` if no Python GremlinError there):
- profile_xml.rs:399 "The profile's XML can't be read: {e}" (Python's parser raises its own error, **uncertain**);
- profile_xml.rs:120 "<{tag}> has no <{tag}> entry" (no such Python text found: **uncertain**);
- wiring.rs:1847/1852/1859/1867 virtual-button parse wrappers (`e.to_string()`; no Python text "has no <" found: **uncertain**);
- stores.rs:1158 strips "pack: " from another error's text (**uncertain**).
Waits for: fu21-tracegaps (wiring.rs). Note D-14 swallowed errors: Python logs errors made then caught
(`profile.py:219` `except GremlinError: return fallback`); keep that (no Quiet) unless Python uses `quiet()`.

### G2 core: devices, input, keys, OSC/logical rows, module files, dest_text (~23 cons + 4 error types)

Files: core/src/event.rs (3, 1), keys.rs (4, 1), input_thread.rs (3 cons; 11 Rust-only lines unchanged),
config.rs (1), pairing.rs (2), pairing/tests.rs (1), module_pairing.rs (1), logical_rows.rs (1),
osc_rows.rs (after step 0), osc_device.rs, osc_device_model.rs, osc_files.rs, osc_files/tests.rs (2),
module_file_io.rs, module_store.rs, dest_text.rs, burst/tests.rs (1), device_aliases/tests.rs (1),
device_forget/tests.rs (2), held_layouts/tests.rs (1); and the `DestFacts::gremlin_error` implementors
app/src/monitor_tap.rs, app/src/viewer_owners.rs (also 1 cons), app/src/hardware_world.rs, and
app/src/library_store.rs (calls `ModuleFileDamaged::new`).
Hand-written logs to delete: `ModuleFileDamaged::new`'s log (module_file_io.rs:49; hold an `ErrorText::made`);
`dest_text.rs:300` fact call and the `gremlin_error` fact method (made where raised instead);
check `osc_device.rs:238` Quiet use maps to Python's `osc_device_file.py:305`.
Keep (Python has them too, read): keys.rs:272/306 `log::warn!` lines (Python keyboard.py:398/430 warns then
raises `KeyboardError`, which also logs ERROR) and keys.rs:322 "No translation for key" (Python logs it separately, **unverified** line match).
Likely Rust-only plumbing: event.rs:173 "Invalid input id '{text}'" (no Python text found: **uncertain**);
event.rs:55/115 "Invalid type/HatDirection in lookup" are Python (`gremlin/types.py`, read): log.
Waits for: fu21-tracegaps (event.rs, core/lib.rs, modules.rs). G2 needs `RowError` from step 0.

### G3 actions crate (~41 cons, 7 pat)

Files: actions/src/axis_common.rs (2, 1), change_mode.rs (2), condition.rs (6, 2), description.rs (1),
double_tap.rs (1), hat_buttons.rs (1), macro_action.rs (3, 2), map_to_logical_device.rs (3),
map_to_mouse.rs (1, 1), map_to_vjoy.rs (1, 1), merge_axis.rs (2), pause_resume.rs (1), props.rs (6),
response_curve.rs (6), split_axis.rs (1), tempo.rs (4), map_to_xbox.rs (its `quiet()` helper),
run_command.rs (its private log `Capture` becomes the crate's one capture, section 3).
Hand-written logs to delete: none found at construction. Keep condition.rs:528 caller line
("ConditionAction: Error executing condition - {e}"): Python logs it too, in addition (study, read).
Likely Rust-only plumbing (check):
- condition.rs:68, :389 `map_err(|e| Profile(e.to_string()))`, :393 "Bad {name} {n}" (not in Python: **uncertain**);
- macro_action.rs:360/365 "'{name}' is out of range" (Python text only in user_script.py: **uncertain**);
- map_to_logical_device.rs:278 `e.to_string()`, :284 "Bad logical-input-id" (not in Python: **uncertain**);
- merge_axis.rs:63 "Missing 'actions' node" (not in Python: **uncertain**);
- response_curve.rs:141 `map_err(GremlinError::Profile)` (**uncertain**); :93/:102 are Python (response_curve/__init__.py): log;
- props.rs:30 "Invalid PropertyType in lookup" is Python types.py: log;
- map_to_xbox.rs:169 `quiet(read, default)` swallows lookups: Python logs those unless inside `quiet()`; check the Python
  counterpart and wrap in `Quiet` only where Python does (**uncertain**).
Waits for: nothing (fu21-unknownact touches actions/src/action_feedback.rs only, which has no sites).

### G4 drivers, scripting, app (~42 cons)

Files: drivers/src/dll.rs (2: `From<DllError>`), fakes.rs (7, 1 pat), vjoy_output.rs (7), xbox_output.rs (6),
golden_tests.rs (uses `GremlinError::from`, patterns), scripting/src/lib.rs (12),
app/src/profile_host.rs (1), runtime/devices.rs (1), runtime/mod.rs (2, 1), runtime/tests.rs (1),
shell/ctl_calls/tests.rs (2), outputs.rs (pattern), editor_worlds/macro_world.rs (pattern).
Hand-written logs to delete: `vjoy_output.rs:107 fail()` log line (keep the function only if it still
does something, else replace with `GremlinError::vjoy`).
Likely Rust-only plumbing (check):
- dll.rs:56/58 `From<DllError>`: is a DLL load refusal a Python `VJoyError`/`GremlinError` made at that point (vjoy/vjoy_interface.py)? (**uncertain**);
- scripting/src/lib.rs:424 `{context}: {err}`, :428 "NUL in Python source", :762, :825, :922 "Script: ...",
  :988/:998/:1008 "no script/key/periodic callback {id}" (none of these texts in Python: **uncertain**, likely UNLOGGED);
- app/runtime/mod.rs:363/401 `map_err(GremlinError::Gremlin)` (**uncertain**).
Test fakes (drivers/fakes.rs, *_tests): use the logging constructors unless the fake stands for a
Python place that does not log.
Waits for: fu21-tracegaps (app runtime/mod.rs, runtime/tests.rs, editor_worlds/macro_world.rs, main_run, test_mode.rs).
Avoid app/src/logs.rs (fu21-logsdup, uncommitted; has no sites).

### G5 ui crate (~20 cons, 16 pat, SlotError and Effect::Log)

Files: ui/src/facade.rs (2, 8 pat; 9 Rust-only), facade/config.rs (pattern), facade/hooks.rs (1),
facade/py_bridge.rs (2), python.rs (5), backends/options_window.rs (2), backends/test_support.rs (4),
backends/layout_profile.rs (7 pat), backends/calibration/tests.rs (2), backends/scripts/tests.rs (1),
backends/xbox_setup/tests.rs (1), action_editor_backend/map_to_keyboard.rs (pattern),
action_editor_backend/macro_tag.rs (`gremlin_error`), action_editor_backend/macro_tag/tests.rs (pattern),
action_editors.rs (`SlotError::gremlin`, 37 call sites unchanged), action_editors/base.rs,
condition.rs, macro.rs, reference.rs, simple.rs, response_curve.rs, action_editor_host.rs,
action_editor_models/macro_editor.rs, device_library_ops.rs, profile_qml.rs (pattern).
Hand-written logs to delete: `SlotError::gremlin` keeps `logged: Some(value)` today and the slot pushes
`Effect::Log("ERROR", value)` (action_editors.rs:96-104; base.rs:130, macro.rs:919, reference.rs:173/233/256
look like that push, **check each**); after the change `SlotError::gremlin` makes an `ErrorText::made` and those
pushes go. `Effect::Log` lines that are Python's own explicit `logging` calls (WARNING lines in macro.rs:1340/1843,
`guid_missing` in condition.rs:729/756 if Python logs it explicitly) stay. Tests that compare effect lists
(`log:ERROR:text`, action_editors.rs:70) read the captured log instead (`ui/src/test_log.rs`).
`device_library_ops::Failure::with_logger` is used once, from python.rs:1851 (hybrid Python bridge): check
whether it stands for a Python GremlinError; if it is bridge code (TMP), leave it to the bridge removal.
python.rs:1086/1091/5452 `map_err(|e| Gremlin(e.to_string()))` wrap PyErr: **uncertain**, likely UNLOGGED.
backends/test_support.rs:141 / calibration/tests.rs:156 fakes "no such key/entry": test fakes, UNLOGGED if Python's place is a `KeyError`.
Waits for: fu21-unknownact (uncommitted edits in ui action_editor_backend.rs, action_editor_backend/tests.rs,
action_editor_models.rs, action_editors.cpp, action_tree_editors/tests.rs, sensitivity_world/qt.rs; none is a G5
file, but the action-editor tests sit next to them): start G5 after unknownact merges to avoid test conflicts.

### Summary

| Group | Files | Cons sites (approx) | Hand-written copies to delete | Waits for |
|---|---|---|---|---|
| Step 0 owner + mechanical | error.rs, osc_rows.rs (+ every site file, mechanical) | all 160 | RowError::new log | fu21-tracegaps merge |
| G1 core profile/wiring/stores | 15 | 34 | wiring.rs:828 | step 0 (tracegaps already in) |
| G2 core devices/keys/OSC/module files/dest_text | 25 (incl. 4 app fact files) | 23 + 4 types | ModuleFileDamaged::new, dest_text fact | step 0 |
| G3 actions | 18 | 41 | none (keep condition.rs:528) | step 0 |
| G4 drivers, scripting, app | 13 | 42 | vjoy_output::fail log | step 0 |
| G5 ui | 25 | 20 + SlotError/Effect::Log | SlotError Effect::Log pushes, macro_tag | step 0 + fu21-unknownact |

No file is in two groups. Shared files: `core/src/error.rs` belongs to step 0 only; a group that needs an API
change asks the lead.

## 3. Double-log risk and proof per group

Risk: a hand-written copy left in place, or a caller that logs the same text again after the made line.
Python itself writes a second, caller-written line in places (`condition.rs:528` style): keep those; only the
construction line is owned by error.rs. Each group adds **one test on the real path** that triggers one failure
with a unique text and asserts the captured log has exactly one `ERROR <text>` line:

| Group | Test failure | Capture |
|---|---|---|
| G1 | load a profile XML with a broken mode/refusal row (wiring.rs LoadRefusal::Gremlin path) | `core::log::tests::test_log()` lines |
| G2 | damaged module file (`module_file_io` read) and one OSC row under/without `Quiet` | `test_log()` + error.rs `LOGGED` |
| G3 | an action `from_xml` missing a property ("A property named '<x>' is missing.") | one crate capture (hoist run_command.rs `Capture` into `actions/src/test_log.rs`, the ui pattern; `set_logger` works once per process) |
| G4 | vJoy `verify` failure through `DllVJoy` with a fake (vjoy_output.rs) | a `drivers` test capture (new `test_log.rs`, ui pattern) |
| G5 | a `SlotError::gremlin` slot (e.g. macro repeat mode) | `ui/src/test_log.rs` `lines()` count == 1 |

Each test must fail on the step-0 code (where the copy still logs twice) and pass after the group's deletion.

## 4. Files held by other agents

- `fu21-tracegaps` (850b8f1b8, 6 commits ahead of dc359ea99, worktree clean): core event.rs, lib.rs, modules.rs,
  trace.rs, trace_timing*, trace_watch*, wiring.rs; app editor_install*, editor_worlds* (curve, feed, macro),
  hook_host*, listener_host*, main.rs, main_run*, program_bus*, runtime/mod.rs, runtime/tests.rs, test_mode.rs;
  os_win event_hook.rs. Step 0 touches wiring.rs, event.rs, runtime/mod.rs, runtime/tests.rs, macro_world.rs, so
  **step 0 waits for the tracegaps merge**; G1, G2, G4 inherit it.
- `fu21-unknownact` (at dc359ea99, uncommitted): actions/src/action_feedback.rs, app/src/editor_world.rs,
  ui action_editor_backend.rs (+tests), action_editor_models.rs, action_editors.cpp, action_tree_editors/tests.rs,
  sensitivity_world/qt.rs, two new unknown_tests.rs. None has a site; **G5 waits** (neighbouring action-editor tests).
- `fu21-logsdup` (at dc359ea99, uncommitted): app/src/logs.rs (and a golden json). No site; G4 avoids logs.rs.
- test_mode.rs area: free now except via tracegaps (above).

## 5. Open points

1. Python's `.exception()` outside `except` adds a `NoneType: None` line (CPython behaviour, **unverified**):
   this contract logs the text only (D-14 says "its text"). Check one real Python system log before deciding.
2. Display: Python `str(GremlinError)` is `repr(value)`; Rust `GremlinError` shows the raw text. Not changed here.
3. The **uncertain** Rust-only plumbing sites above: each sweep agent checks the Python counterpart and marks
   `// UNLOGGED: <reason>` or keeps `made`; disputed ones go to the lead, not decided alone.
4. Effect-list tests in ui action editors (G5) change from `log:ERROR:` effects to captured lines; if these are
   golden comparisons against Python recordings, the golden expectation may need the lead's ruling.
5. Errors made before the logger is installed go nowhere (same as Python before logging is set up); `LoggerInstalled`
   never logs.
