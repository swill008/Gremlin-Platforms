# AGENTS.md - Gremlin-Platforms Developer Guide

Code style, architecture and working rules for AI agents and contributors. All program
documents are listed in `claude/README.md`. History: until December 2026 the program was a
Python/PySide6 application; it is now a native Rust and QML program, and the Python program
is gone.

## Mandatory: change control (user, 2026-10-06)

The program's intended behaviour is the approved spec in `claude/program-map/`
(section 8 statements plus the section 12 decisions on each page; the
decision wins where they disagree). The plan and working rules are in
`claude/system-maps.md`.

- Read the spec page(s) before changing behaviour.
- A change that would add, change, remove or contradict a spec statement or
  decision goes to the user first; the spec is updated with their answer
  before any code.
- Code that differs from the spec is a gap to fix (failing test first), not a
  spec change.
- Every commit touching `qml/`, `action_plugins/`, `dill/`, `vigem/`, `vjoy/`,
  `theme/`, `native/` or `plugins/` carries `Spec: <page> <S/Q refs>` or
  `Spec: none (no behaviour change)`; `test/unit/test_spec_line.py` checks it.
- Map entries (sections 2, 3, 4, 5, 10, 11) go in a fragment file on your branch,
  `claude/program-map/fragments/<branch>.md` (format in its README), not straight on the
  pages; one map owner applies them after the merge with `tools/apply_map_fragments.py`
  (user, 2026-12-24).

## Layout

- `native/` - the Cargo workspace: all program code (Rust). See "Rust code" below.
- `qml/` - the program's windows and controls (QML and JS). `qml/Main.qml` is the main window.
- `theme/` - `GremlinStyle/` (the Qt Quick Controls style the program uses) and `Gremlin/`
  (custom controls: `Base`, `Compact`, `Menus`, `Shared`). QML, JS and SVG only.
- `action_plugins/` - one folder per action with its editor QML. The action code itself is in
  `native/crates/actions`.
- `plugins/` - program plugins (`elite-dangerous`, `example`): data and QML; their code is the
  `plugin_*` crates.
- `dill/`, `vjoy/`, `vigem/` - driver DLLs and their licences, shipped as they are.
- `test/` - Python tests (pytest) that drive the built program: `unit/`, `behaviour/`,
  `parity_ui/`, `qml/`. `tools/` - Python helper scripts (packaging, CI, the MCP server).
  Python in this repository is only for tests, tools and users' own scripts (the program embeds
  Python for those, in the `scripting` crate).

## Build

Needs Rust (pinned in `native/rust-toolchain.toml`), Qt 6.11.2 msvc2022_64 (`python
tools/qt_fetch.py --version 6.11.2 --out C:/Qt`; set `QMAKE` to its `qmake.exe` for Qt
builds), Visual Studio Build Tools and Python 3.13 (PyO3 builds against it: set `PYO3_PYTHON`).
Run cargo from `native/`; CI (`.github/workflows/ci.yml`) is the reference:

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
# the program with its Qt side, and the Input Tester:
cargo clippy -p gremlin_app -p gremlin_input_tester --features gremlin_app/qt,gremlin_input_tester/qt --all-targets --locked -- -D warnings
# the Qt UI crates (the Qt UI code and the C++ shim):
cargo clippy -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base --all-targets --locked -- -D warnings
# their tests, with Qt's bin folder on PATH (Git Bash form; in PowerShell prepend C:\Qt\6.11.2\msvc2022_64\bin to $env:PATH):
PATH="/c/Qt/6.11.2/msvc2022_64/bin:$PATH" cargo test -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base --locked
# licences, advisories, banned crates and sources:
cargo deny --all-features check licenses advisories bans sources
# the program folder (all four programs, Qt, data, drivers):
python tools/package_native.py --out dist/gremlin_platforms --pdb-dir dist/pdb
```

A change must pass all three clippy lines (workspace, the program with Qt, the Qt UI crates), the tests and `cargo deny`: CI runs every one of them.

`README.md` has the setup steps and `RELEASING.md` the release steps.

## Test

`python test/run_tests.py` runs `test/unit`, `test/behaviour`, `test/parity_ui` and `test/qml`
in parallel parts and prints which test each part is in when it is quiet. The folders can't
share one pytest process, so don't run plain `pytest` over `test/`.

- `python test/run_tests.py --changed` - only the tests that touch what changed since the last commit.
- `python test/run_tests.py --failed` - what failed in the last run.
- `python test/run_tests.py test/unit/test_x.py` - chosen files or folders.
- `--random-order` / `--seed N` / `--parts N` - the CI order; `--quick` stops at the first failure.
- `cargo test --workspace --locked` in `native/` for the Rust tests.

Tests run off-screen (`QT_QPA_PLATFORM=offscreen`, `QT_QPA_FONTDIR=C:/Windows/Fonts`), use a
throwaway user folder and never touch real vJoy, ViGEm or hardware (the vJoy loader refuses
`vJoyInterface.dll` unless `GREMLIN_REAL_VJOY=1`). Run the Rust tests only through `cargo test`,
never a test `.exe` directly. Lint the Python with `ruff check .` and `python
tools/pyright_baseline.py`. Before a commit run `--changed`, the tests for the files you
changed, and the lint; CI runs everything after the push.

## QML code

- Qt 6 syntax only. `Connections` use `function onSignalName(args) { ... }`; handlers with
  parameters use the arrow form `onActivated: (i) => ...`.
- QML variables and properties follow Qt convention (`someVariable`). Element ids always start
  with `_` (`_label`, `_actionModel`).
- No business logic in QML: it belongs to the Rust backend objects. Presentation logic
  (wiring, selection) is fine. Use `Connections` when a binding can't do it. Context
  properties only in exceptional cases.
- Values shared between looks live in one place (`qml/Style.qml`), never hard-coded. Sizes use `Style.dp`.
- New controls: follow `theme/Gremlin/AGENTS.md`; one component per file, named like the
  type, listed in the folder's `qmldir`.
- Every window and control change is checked off-screen at the user's scale before it is
  called done; `test/qml` holds the stand-alone piece tests.
- Words people read follow the glossary. A checkbox is "selected" and "cleared", and the
  running profile is "the profile is running"; `test/unit/test_checkbox_words.py`
  scans the QML text, Help, the glossary and the spec statements.
- A list with more to scroll always shows its scroll bar, and a button or drop-down whose text holds a user's name
  or a list has a width limit with "..." and a tool tip; `test/unit/test_scroll_bars_and_growing_text_qml.py` checks both.
- Every Help "Show me" link must name a real option, menu item, toolbar button or page, read from its owner
  (`test/unit/test_help_show_links.py`).
- Windows made by the 2026-12-23 tour build (merged on `mem/tools`, not built yet): the Log Files window
  (`qml/WindowLogFiles.qml`, Debug › Log Files…), the Options › Logs page, the reworked Trace tab
  (`qml/LiveLogTrace.qml`: the folding list, State as one folded line) and Save Diagnostics with its file tree,
  Suggested, the Running now file and Show Zip File (`qml/DialogSaveDiagnostics.qml`, `qml/DiagnosticsFileTree.qml`).

### Splitting a big window's QML

- Visible parts go into their own `Name*.qml` files next to the window.
- Window logic moves into `QtObject` helper parts, the one method for every window: a `Name*.qml` file
  whose root is a `QtObject` holding the functions, declared in the window with an id and called by it
  (`DeviceMapPool { id: _dmPool }`, `_dmPool.refreshReservoir()` in `qml/DialogDeviceMappingEditor.qml`;
  `MainDevices { id: _mainDevices }` in `qml/Main.qml`). The part uses the window's ids, properties and
  functions through the window's context. Don't hand a part's function to a caller that compares it
  with `===` (it may not be the same object each time); keep the object you handed out.
- Functions that other code calls by name from outside the window stay on the window itself;
  don't leave forwarders behind.

## Action plugins

An action is native code in `native/crates/actions` (one file per action) plus its editor in
`action_plugins/<name>/`; see `action_plugins/AGENTS.md`.

## Rust code

The program lives in the Cargo workspace `native/`. A pure move uses `Spec: none (no behaviour change)`.

- A window, page, card or list build asks the device facts through one per-build snapshot (`AskOnce` / `build_facts()`), never per row; live values ask directly. Guard tests enforce it.
- A reusable measuring or diagnosis tool you build (counts or timings per build or stage) goes into Debug › Live Log › Trace as named Response Times steps under its own sub-row (or its own trace row), not selected by default, and is documented in 01-app-shell S205; see the project CLAUDE.md, "Reusable measuring tools go into the trace".

### Workspace

- `native/Cargo.toml` (workspace, `[workspace.lints]`, shared dependency versions),
  `Cargo.lock` (committed, the only source of versions; CI builds with `--locked`),
  `rust-toolchain.toml`, `rustfmt.toml`, `deny.toml`.
- Crates in `native/crates/`:
  - `core/` - wiring, profile, modes, clock, threads, errors, log. No Qt, no Windows calls. Large owners are folders of subject files (`config/`, `search_index/`, `settings_registry/table/`, `os_errors/`), beside the small owners `import_undo.rs` and `binding_text.rs`.
  - `os_win/` - `windows`-crate calls: SendInput, hooks, raw input, the screen saver calls (`screen_saver_win/`). `unsafe` lives here.
  - `drivers/` - dill, vJoy, ViGEm, HidHide wrappers over `libloading`. `unsafe` lives here.
  - `actions/` - the built-in actions.
  - `plugin_elite/`, `plugin_example/` - program plugins (`cdylib`s, not linked into the program): Elite Dangerous: Commands and the example plugin. The program loads them only through `drivers`. Their C exports are the only `unsafe` they need, each with a `// SAFETY:` line.
  - `scripting/` - PyO3 embedding and the script bindings. The only crate that takes the GIL.
  - `ui/` - cxx-qt backend objects. A window or backend with more than one job is a folder of subject files (for example `action_editor_models/`, `search_window/`, `module_window/`, `main_window/backend/`, `device_library_window/`, `device_library_ops/`, `device_library_model/`, `sensitivity_window/`, `sensitivity_model/`, `profile_qml_model/`, `input_viewer_model/`, `backends/modules/`), each with its tests in `tests.rs`.
  - `app/` - the binary `gremlin_app`: `main`, start-up, thread wiring (`shell/program/`, `shell/diag_calls/`, `osc_host/`).
  - `ui_shim/` - C++ helpers for the Qt calls cxx-qt does not bind; the Qt FFI lives here.
  - `helper/` - the Device Helper (administrator part: disables and enables devices, runs driver jobs).
  - `ctl/` - `gremlin-ctl`, the command line for the control pipe.
  - `input_tester/` - the Input Tester program.
  - `native/plugin_abi/` (the plugin C header and its JSON) and `native/build_support/` are not crates.
- The layer rule (hardware, input module, wiring, output module, driver) is the crate
  boundary: `core` knows no drivers, only the output code reaches `drivers`.

### Style

- Files stay small and split by subject (`.claude/CLAUDE.md`, user 2026-12-21): no program file (`.rs`, `.qml`, `.js`, `.cpp`) and no Python file under `tools/` over 1,500 lines, test files over 2,000; a new owner or feature gets its own small module, never appended to a big file; a split is a pure move with the same public paths.
- Every `.rs` file starts with `// SPDX-License-Identifier: GPL-3.0-only`; every
  `Cargo.toml` has `license = "GPL-3.0-only"`.
- `cargo fmt --check` with the checked-in `rustfmt.toml`.
- `cargo clippy --all-targets -- -D warnings`. No baseline file. A lint that cannot be
  met gets a local `#[allow(...)]` with a reason.
- Naming is standard Rust: `PascalCase` types and traits, `snake_case` functions, modules
  and files, `SCREAMING_SNAKE_CASE` constants. Qt-facing names (properties, slots, QML ids)
  keep the QML rules above.
- Comments are terse: a `//!` header saying what the module owns, one short `///` line per
  public item that is not obvious, `// SAFETY:` on every `unsafe`. No comments that
  restate the code.
- `println!` and `eprintln!` are banned in program code; log through the `log` crate, target `system`.

### One owner per question

Ask the owner; don't answer the question a second time somewhere else.

- Which controls a device has, plugged in or not: `app/src/known_controls.rs` (03 S151).
- What an action names outside itself (sticks, outputs, modes, files): `core/src/pack_refs.rs`.
  A new action that names something is added there.
- How an action names a file: `core/src/file_refs.rs`. A file that belongs to a device is
  kept in that device's folder (03 S152); a program or profile is linked (05 S184). The guard
  test in `actions/tests/pack_refs_types.rs` fails for a file that is neither.
- What may leave the PC in a device file: `core/src/share_file.rs`, the last step of every
  export (08 S138).
- Finding a row by what the user sees (its key or its shown name; a name that fits several rows is
  refused): `qml/row_lookup.js` (01 S146). No window compares row names its own way;
  `test/unit/test_row_lookup.py` fails on one that does.
- A device name that is shown or written: `core/src/naming.rs` `clean` (02 S151: trimmed, white space
  squeezed, case kept). `test/unit/test_naming_rule.py` fails on another copy of the squeeze in a file that owns a name.
- How much each log keeps, and which files are older copies or crash dumps: `core/src/log_file/limits.rs` and
  `copies.rs`, read through `app/src/log_settings.rs` (the four Options › Logs settings, 01 S248, S249). Which group a
  file is in for the Log Files window: `ui/src/log_files_window.rs` (01 S250).
- The install checks: `core/src/doctor.rs`. Each part registers its own read-only checks and names its program-map
  page; `test/unit/test_doctor_pages.py` fails for a page with neither a check nor a written reason (01 S236, S237).

### Threads, waits and time

- Start every thread through the one `threads` module in `core`: `threads::start(name, f, stop)`,
  `threads::timer(name, secs, f)`, `threads::shutdown()`, `threads::running()`. No
  `std::thread::spawn`, `thread::Builder` or `tokio::spawn` anywhere else. Every thread has a
  name. The stop request only asks (set a flag, wake a channel) and returns at once.
- Set an `AtomicBool` running flag before `start`, never inside the thread.
- Every wait is bounded: no `join()`, `recv()`, `Condvar::wait`, `park()` or lock held across
  a wait without a timeout. Use `recv_timeout`, `wait_timeout`, `try_lock` plus the stop
  flag, and log once when a bound runs out. The main thread never waits on a worker that
  may not end.
- Time goes through one `Clock` trait in `core` (`now`, `monotonic`, `sleep`, `wait_timeout`).
  Production uses `SystemClock`; tests use a `VirtualClock` they step. `Instant::now()`,
  `SystemTime::now()` and `thread::sleep` are banned outside the clock module (clippy
  `disallowed_methods`).

### Errors and panics

- Library crates return `Result<T, GremlinError>`; `GremlinError` is a `thiserror` enum, one
  variant per kind of error. `anyhow` only in binaries and tests.
- No `unwrap()` or `expect()` in program code except for a proven invariant, with a message
  (clippy `unwrap_used` and `expect_used`; tests exempt).
- A panic hook, installed first in `main`, logs thread name, message and backtrace to
  `system.log` and `crash.log`. A worker panic is caught at the thread boundary in
  `threads::start` and logged; a panic in a call or event handler on the input thread is
  caught and logged and the loop goes on.

### unsafe, DLLs and drivers

- `unsafe` only in `os_win`, `drivers` and the C++ shim crate `ui_shim`. Every other crate
  has `#![deny(unsafe_code)]`; a cxx-qt bridge file in `ui` may carry a file-level
  `#![allow(unsafe_code)]` for the generated code only, with no hand-written `unsafe`.
  Every `unsafe` block has a `// SAFETY:` line saying why it holds.
- Load DLLs with `libloading` only, in one `dll` module per driver. The vJoy loader
  refuses `vJoyInterface.dll` unless `GREMLIN_REAL_VJOY=1`.
- Program plugins (`claude/program-map/15-plugins.md`): the loader is `drivers/src/plugin_dll.rs`, the one place that loads a plugin DLL (`libloading`, `unsafe`, `// SAFETY:`); everything else about plugins is in `core::plugins` (no Qt) and the app host. A plugin is called from its own thread through `core::threads`, with a time limit, never from the Qt thread. Tests and test mode never load a plugin from the real plugins folder (`real_mode::refused()`); a test plugin loads only with `GREMLIN_TEST_PLUGINS=1` from the folder named by `GREMLIN_TEST_PLUGINS_DIR`.
- A plugin never touches the profile, vJoy, ViGEm or hardware. It hands the program a request (a binding to add) and the profile's normal owner makes it. Plugin windows use only the `plugin` bridge object and the pieces in `import Gremlin.Shared`; the "?" is the one `HelpMark`.
- A driver edge is a trait with a fake (`JoystickSource`, `VJoyOutput`, `XboxOutput`);
  tests and the test seam pick the fake at start-up.
- The dill callback only enqueues: a bounded `try_send`, no blocking, no GIL, no Qt, no
  info-level logging. A full queue drops the event and counts it. The input thread drains it.
  Name this rule in a comment at the callback.
- Driver ABI facts (`test/golden_files/driver_abi.json` is the reference):
  - vJoy `BOOL` is 4 bytes (a C `long`), not Rust `bool`.
  - Declare `SendInput` fully (argument and return types).
  - dill callbacks take their structures by value and run on dill's own thread.
- `Python::with_gil` appears only in the `scripting` crate and is never held across a wait.

### Qt bridge (cxx-qt)

- JS values arrive as `QVariantMap` / `QVariantList` parameters. A plain `QVariant`
  parameter gets an opaque `QJSValue` that Rust cannot read.
- Every worker-thread hop to the UI is `queue(...).ok()`, so a deleted target does not panic.
- One process, one set of Qt DLLs: never put a second Qt (for example `C:\Qt`) on the path
  of a test or a run of the program.

### Dependencies

- `cargo deny check licenses`, plus a `licenses/` entry per crate (GPL-3.0 compatible).
