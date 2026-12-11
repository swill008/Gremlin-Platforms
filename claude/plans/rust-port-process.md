# Rust port, stage D: process for Rust code (proposal, 2026-12-11)

Status: proposal for the user to approve. Nothing here is decided or built.
Written by agent D-PROCESS (read-only study, 12:40 start). Sources read:
`claude/plans/rust-port.md`, `claude/audits/2026-12-11-rust-port-study/` (README,
RP-PROCESS, RP-BUILD, RP-TESTS), `AGENTS.md`, `.github/workflows/ci.yml`,
`test/unit/test_program_map_covers_files.py`, `test_spec_line.py`,
`test_spec_test_tags.py`, `test/run_tests.py`, `test/changed_tests.py`,
`gremlin/threads.py`, `gremlin/clock.py`.

Every item below has a recommended option a) and alternatives. Efforts are rough
guesses: `claude/timings.md` has no Rust rows yet ("no timing data").

## 1. Rust coding standards for AGENTS.md (new section "Rust code")

AGENTS.md today is Python-only (ruff, pyright, type annotations, `gremlin.threads`).
The new section mirrors each Python rule where it applies:

| Topic | Python rule today | Proposed Rust rule |
|---|---|---|
| Header | `# SPDX-License-Identifier: GPL-3.0-only` in every file | `// SPDX-License-Identifier: GPL-3.0-only` as the first line of every `.rs` file; each `Cargo.toml` has `license = "GPL-3.0-only"` |
| Threads | only through `gremlin.threads` (`start`, `timer`, `shutdown`, `running`) | only through one module, `threads` in the core crate: `threads::start(name, f, stop)`, `threads::timer(name, secs, f)`, `threads::shutdown()`, `threads::running()`. No `std::thread::spawn`, `thread::Builder` or `tokio::spawn` anywhere else (a guard test greps for them). Every thread has a name; the stop request only asks (set a flag or wake a channel) and returns at once |
| Running flag | set before starting the thread | same: an `AtomicBool` set before `start` |
| Waits | no unbounded `join`, `wait`, `acquire` | no `join()`, `recv()`, `lock()` held across a wait, `Condvar::wait` or `park()` without a timeout: use `recv_timeout`, `wait_timeout`, `try_lock` plus the stop flag; log once (`log_once`) when a bound runs out. The main thread never waits on a worker that may not end |
| Clock | `gremlin.clock.now/monotonic/sleep`, tests replace them | a `Clock` trait in the core crate (`now`, `monotonic`, `sleep`, `wait_timeout`); production uses `SystemClock`; a `VirtualClock` that tests step fires timers in due order on the test thread (RP-TESTS #4). Direct `Instant::now()`, `SystemTime::now()` and `thread::sleep` are banned outside the clock module (clippy `disallowed_methods`) |
| Errors | `GremlinError` subclasses, caught and logged at the top | library crates return `Result<T, GremlinError>`, with `GremlinError` a `thiserror` enum (one variant per old subclass: `Profile`, `VJoy`, ...); `anyhow` only in binaries and tests. No `unwrap()` or `expect()` in program code except for a proven invariant with a message; clippy `unwrap_used` and `expect_used` set to warn (tests exempt) |
| Panics | uncaught exception is logged with the thread name; native crash writes `crash.log` | a panic hook (installed first in `main`) logs the thread name, message and backtrace to `system.log` and `crash.log`; `panic = "unwind"` so a worker panic is caught at the thread boundary in `threads::start`, logged, and does not take the program down unless it is the input thread (the input thread's panic is fatal and reported). Native crashes: keep the crash-log writer (a Windows structured-exception handler) |
| Logging | `logging.getLogger("system")` | the `log` crate with one target `system`; messages use the same wording style; `println!`/`eprintln!` banned in program code (clippy `print_stdout`, `print_stderr`) |
| `unsafe` | n/a (ctypes is the nearest) | `unsafe` only in the modules that call Windows or driver DLLs (`os_win`, `drivers`, `dill`); each `unsafe` block has a `// SAFETY:` line saying why it holds; `#![deny(unsafe_code)]` at the top of every other crate and module (`#![forbid]` is too strict to re-allow per module) |
| DLL loading | `ctypes.CDLL` in `vjoy/`, `dill/`, `vigem/` | `libloading` only, in one `dll` module per driver; the vJoy loader refuses `vJoyInterface.dll` unless `GREMLIN_REAL_VJOY=1` (RP-TESTS #5). A driver edge is a trait (`JoystickSource`, `VJoyOutput`, `ViGEmOutput`, ...) with a fake that tests and the test seam choose at start-up. The layer rule becomes crate boundaries: only the output crate depends on the vJoy/ViGEm wrappers (`pub(crate)`, and `cargo tree` checked by a guard test) |
| dill callback | callback runs on dill's thread | the callback only enqueues (a bounded channel `try_send`, never blocks, never allocates beyond the event, never takes the GIL, never calls Qt, never logs at info level; a full queue drops and counts). The input thread, started through `threads::start`, drains it. A comment names the rule at the callback |
| Python (PyO3) | n/a | the GIL is taken only for inputs that have script callbacks (decision 4a); `Python::with_gil` appears only in the `scripting` module; never held across a wait |
| Formatting | none enforced | `rustfmt` with a checked-in `rustfmt.toml` (`edition = "2021"` or the crate's edition, `max_width = 100`); `cargo fmt --check` in CI |
| Lints | ruff (ANN) plus pyright baseline | `cargo clippy --all-targets -- -D warnings`, with the lint table in the workspace `Cargo.toml` (`[workspace.lints]`): `clippy::all` deny, `unwrap_used`, `expect_used`, `print_stdout`, `print_stderr`, `disallowed_methods` warn-then-deny. No baseline file (Rust starts clean, since the code is new); a lint that cannot be satisfied gets a local `#[allow(...)]` with a reason |
| Naming | PascalCase classes, snake_case functions | Rust standard (RFC 430): `PascalCase` types and traits, `snake_case` functions, modules and files, `SCREAMING_SNAKE_CASE` constants. Keep the Python name where a Rust item replaces a Python one, so the spec's file and function references can be renamed mechanically (RP-PROCESS #17). Qt-facing names (properties, slots, QML ids) keep the QML conventions in AGENTS.md |
| Comments | terse, docstrings concise, no unnecessary inline comments | same: a `//!` module header saying what the module owns, one short `///` line per public item that is not obvious, `// SAFETY:` on every `unsafe`, no comments that restate the code |
| Types | all signatures annotated | automatic in Rust; public items in library crates carry `///`; `#![warn(missing_docs)]` is left off (it forces noise) |
| Dependencies | `poetry.lock` is the only source of versions | `Cargo.lock` is committed and the only source; CI runs `cargo build --locked`; `cargo deny check licenses` and a generated `licenses/` entry per crate (GPL-3.0 compatibility, RP-PROCESS #14) |

Alternatives for the whole section:
- a) (recommended) The table above, written into AGENTS.md as one new "Rust code" section, in the same order as the Python sections.
- b) A separate `AGENTS-RUST.md` linked from AGENTS.md. Keeps AGENTS.md short but splits the standard in two places.
- c) Adopt the Rust API Guidelines as they are and only write the project-specific rules (threads, clock, unsafe, DLL, errors). Less to maintain, less checked.

Also in a): AGENTS.md "Mandatory: change control" and its folder list gain the new Rust folders (section 5 below), and its Project Overview and Code Structure lines say which folders are Rust. Effort: about 1 h for the lead plus a review (no timing data; rough guess).

## 2. Program map for Rust files, and the two guard tests

### 2a. Map pages (claude/program-map/)

| Map section | Rule for Rust files |
|---|---|
| 2 Files | Each `.rs` file, or its folder (`native/crates/core/src/wiring/`), is named in the Files section of the page that owns its subsystem, the same way Python files are. A moved module keeps its page; the Python line is replaced by the Rust path in the same commit (never both). `Cargo.toml` files, `build.rs` and `Cargo.lock` are named once on page 01 (app shell), `rustfmt.toml` too |
| 3 Owns | Written in behaviour terms. A moved module's "owns" line changes the name only (`threads.start` becomes `threads::start`); the statement stays |
| 4 Entry points | The Rust `main`, the PyO3 module's entry (`#[pymodule]`), cxx-qt bridge objects exposed to QML, the dill callback and each thread's `threads::start` call |
| 5 Talks to | Crate-to-crate and Rust-to-Python edges, written as crate paths; the layer rule's crate boundaries are listed here |
| 11 Tests | Cargo tests are listed as `crate::module::test_name`, same list as for Python tests |
| Counts | README totals (S, Q, gaps, file counts) are updated per batch, as CLAUDE.md rule 6 says. Per-file line counts in section 2 stay only if the user wants them (RP-PROCESS #20): proposal is to drop line counts for Rust files (they cost an update on every edit and no spec statement depends on them) |

A moved slice is updated by a mechanical rename pass over `claude/program-map/` (module and function names, test tags), listed as its own step in the slice's batch.

### 2b. `test/unit/test_program_map_covers_files.py` changes

Today `_program_units()` globs `*.qml`, `*.js` under `qml/` and `theme/`, `*.py` under `gremlin/`, `action_plugins/`, `vjoy/`, `gremlin_ctl/`, plus the fixed units `joystick_gremlin.py`, `input_tester.py`, `dill/`, `vigem/`. Nothing matches Rust, so a `.rs` file is not required to be on any page.

Exact change (recommended a):
1. Add a `_RUST_ROOT = _ROOT / "native"` (name per section 5) and, in `_program_units()`, one unit per `*.rs` file under `native/` (skipping `target/`), plus one unit per `Cargo.toml`, `build.rs` and `rustfmt.toml`. A unit is covered by its own path, by any folder above it inside `native/` named on a page (`native/crates/core/src/wiring/`), or by a backticked name that ends the path or matches a pattern, which is how `_covered` already works. `_PATHLIKE` already accepts `.rs` and `.toml` names.
2. Trivial files: skip a `lib.rs` or `mod.rs` that holds only `mod` and `pub use` lines, like the existing trivial `__init__.py` rule (`_is_trivial_init`). A small `_is_trivial_mod` reads the file with a regex, no Rust parser.
3. Python units that moved are deleted from disk, so they leave the check by themselves. Stale map lines for deleted files are not caught by this test; a second small test is proposed: every backticked path in a Files section that ends in `.py`, `.rs`, `.qml` or `.js` must exist on disk (new `test_program_map_paths_exist`). That closes the "stale lines" hole RP-PROCESS #3 names.
4. `vjoy/`, `vigem/`, `dill/` stay as units until their Rust replacements exist; each slice's commit removes the Python unit and adds the Rust ones.

Alternatives: b) one unit per Rust crate folder only (less to maintain, weaker: a new file inside a covered folder needs no entry). c) leave the test Python-only and rely on review (not recommended: it is the "silent hole" RP-PROCESS #3 warns of).

### 2c. `test/unit/test_spec_line.py` changes

Today `_PROGRAM` is `gremlin/ qml/ action_plugins/ dill/ vigem/ vjoy/ theme/ gremlin_ctl/` and `_PROGRAM_FILES` is `joystick_gremlin.py input_tester.py`; a commit touching them needs a `Spec:` line. A commit touching only `native/` would pass with no `Spec:` line.

Exact change (recommended a): add `"native/"` (the crate workspace folder) to `_PROGRAM`, and extend `test_the_rule_reads_spec_lines` with `assert _touches_program(["native/crates/core/src/lib.rs"])` and the matching `assert not` for a non-program path. Nothing else in the test changes. `Cargo.lock` inside `native/` is then covered by the folder. The lockfile at the repo root, if chosen (section 5 option b), would need adding to `_PROGRAM_FILES`.

The same list appears in three more places that move together in one commit with the user's approval, since this changes decision 01 S156: `.claude/CLAUDE.md` change control rule 5, the change control list at the top of `AGENTS.md`, and the spec page `01-app-shell.md` S156. (S156 is not changed by this proposal; the batch writes the wording after the user agrees.)

Alternative b): replace the hard-coded tuple with a list read from one data file (`claude/program-folders.txt`) that all three tests and the docs read. More work now, less drift later (matches "design for change"). Effort: guess 1-2 h (no timing data).

## 3. Test tags, and running cargo tests

### 3a. Tag format in spec statements

`test_spec_test_tags.py` reads every `[test: ...]` tag on the map pages. It builds a map of Python file stems to function names (`_tests()` globs `test/**/*.py` and `tools/*.py`) and its tag pattern `_REF` accepts `file[.py|.qml][::name]`. A Rust tag such as `[test: wiring::merge::two_axes]` would parse as file `wiring` plus a name part only if `::` is single, so a two-level path is not matched correctly, and the file `wiring` would be reported as "no file".

Recommended a): Rust tags use a `rs:` prefix and the cargo test path: `[test: rs:core::wiring::merge_two_axes]` (crate `core`, module path, test name). The guard learns it:
1. `_tests()` also scans `native/**/*.rs` and `native/**/tests/*.rs` for `#[test]` and `#[tokio::test]` functions and records full paths (crate name from the nearest `Cargo.toml`, module path from the file path and inline `mod tests`). A regex scan is enough (no Rust parser): `#\[test\]\s*(?:#\[[^\]]*\]\s*)*fn (\w+)`.
2. A tag part starting with `rs:` is checked against that table (exact path, `*` wildcards allowed as in the Python tags); other parts go through the existing `_REF` path unchanged.
3. `test_a_bad_tag_is_found` gains a Rust case.

Python tests that survive (behaviour tests through the script bindings or the control API) keep `[test: file.py::name]`. A moved test changes its tag in the same batch; the rename pass in section 2a covers this.

Alternatives: b) file-style tags, `[test: wiring.rs::merge_two_axes]` (closest to today's look; ambiguous when two crates have a `wiring.rs`). c) tag only the Python parity test and never a cargo test (tags stay as they are, but unit-level Rust tests are not traceable from the spec).

### 3b. Running cargo tests from `test/run_tests.py` and in CI

Recommended a): `run_tests.py` stays the one entry point and gains a `rust` part beside the existing folders (`test/unit` split into 6 parts, `action_interaction`, `integration`, `journeys`).
- New part "rust": runs `cargo test --workspace --locked` (or `cargo nextest run` if the user later wants it) with `cwd = native/`, through the same part runner, so its output is prefixed by part name, goes to `agent_log` and the test run log, and is subject to the same hang rule: a quiet test is named after 15 s, the part is stopped at its limit, and exit hangs are reported. Tests get `RUST_TEST_THREADS` and a `--test-threads` limit so they do not fight the Python parts for the 4 CI cores.
- The vJoy guard has a Rust form (the loader refusal in section 1), and the part sets `GREMLIN_REAL_VJOY` unset. `--real-vjoy` keeps meaning "test/integration only".
- `--changed`: `test/changed_tests.py` gets one rule: a changed `.rs` or `Cargo.toml` under `native/` runs `cargo test -p <crate>` for that crate (found from the nearest `Cargo.toml`) plus the parity suites (the behaviour tests that go through the real path). It has no `.rs` rule today (RP-TESTS #11). `--failed` remembers failing cargo test names the same way.
- `--quick PATH` accepts a `native/...` path and runs that crate's tests.
- Lint step before commit: `tools/pyright_baseline.py` stays for the Python left; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` are added to the pre-commit quick set in CLAUDE.md rule 5 (working standard) and to AGENTS.md "Pre-commit Checks".
- Rust tests run through a fake clock and fake drivers, so they never load real vJoy and never send input to the PC.

Alternatives: b) CI runs `cargo test` as its own job and `run_tests.py` stays Python-only (simplest to build, but the local "quick tests before commit" then have two commands and the agent log gets two formats). c) `cargo nextest` as the runner from the start (better per-test timeouts and output, one more tool to install on the user's PC and in CI).

Effort guess for 3a plus 3b: 1 day of agent work (no timing data).

## 4. CI job for the crate

Today `ci.yml` has one job `check` on `windows-latest`: Python 3.13, Poetry 2.4.3, pyright/ruff baseline, then `test/run_tests.py --random-order --parts 3`; it runs on pushes to `Gremlin-Platforms` and `rust-port` and on pull requests to `Gremlin-Platforms`; limit 60 min; the study records 23-25 min per run.

Recommended a): a second job `rust`, running at the same time as `check` (the Python parts and the Rust build do not wait for each other), on `windows-latest`:

| Step | What | Note |
|---|---|---|
| Checkout | `actions/checkout@v6` | same as `check` |
| Toolchain | `dtolnay/rust-toolchain` pinned to the version in `rust-toolchain.toml` (stable, MSVC target `x86_64-pc-windows-msvc`), with `rustfmt` and `clippy` components | the runner already has Visual Studio Build Tools; unverified that the installed MSVC version matches the Qt build (RP-BUILD) |
| Qt | `jurplel/install-qt-action` (installs Qt through aqtinstall) pinned to the same Qt version the QML is tested on today (PySide6 6.11.2 per RP-BUILD), `win64_msvc2022_64` arch; its own cache enabled | only needed once cxx-qt code exists (stage after the plain crate); before that the job skips this step |
| Cache | `Swatinem/rust-cache` keyed on `Cargo.lock` and the toolchain file | the cache is the main time saver; first run uncached |
| Checks | `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo test --workspace --locked`; `cargo deny check licenses advisories` | `cargo deny` pinned, its config in `native/deny.toml` |
| Env | `GREMLIN_OFFLINE=1`, `QT_QPA_PLATFORM=offscreen`, `QT_QPA_FONTDIR=C:/Windows/Fonts`, temp `USERPROFILE`, same as `check` | so no real user folder is touched |

Parity (when the test seam exists, RP-TESTS): the `check` job also gets a step that builds the Rust exe (reusing the rust job's cache, or `needs: rust` for the parity step only) and runs the parity corpus against both programs. Left for the stage that builds the seam.

Rough added time, labelled no timing data; rough guess: first run 15-30 min for Rust plus Qt compile uncached (cxx-qt generated C++ is the slow part), 4-8 min with a warm cache; because the job runs beside `check` (23-25 min), the total wall time is probably unchanged until the Rust build exceeds that. Add timing rows to `claude/timings.md` from the first three runs. `GREMLIN_TEST_PART_LIMIT` and the Rust part's own limit are tuned from those rows.

Alternatives: b) Add the Rust steps to the existing `check` job (one job, simpler `needs`, but the run gets longer by the whole Rust time and one Rust failure hides the Python results). c) Split into `rust-lint` (fmt, clippy, deny: fast, no Qt) and `rust-test` (build with Qt) so a style error fails in about 2 min; slightly more YAML, faster feedback (worth it once the Qt build is slow).

Not in this stage: the release workflow (`release-exe.yml`: replace PyInstaller, deploy Qt, bundle Python) is the packaging stage (RP-BUILD #1); it is named here only so it is not forgotten.

## 5. Where the crate lives, and how `Spec:` lines cover it

### 5a. Layout (recommended a): one Cargo workspace in `native/`

```
native/
  Cargo.toml          workspace, [workspace.lints], shared dependency versions
  Cargo.lock          committed
  rust-toolchain.toml pinned toolchain and components
  rustfmt.toml
  deny.toml
  crates/
    core/             wiring, profile, modes, clock, threads, errors, log (no Qt, no Windows)
    os_win/           `windows`-crate calls: SendInput, hooks, raw input (unsafe lives here)
    drivers/          dill, vJoy, ViGEm, HidHide wrappers over libloading (unsafe lives here)
    actions/          the 28 built-in actions
    scripting/        PyO3 embedding and the script bindings (the only crate that uses the GIL)
    ui/               cxx-qt backend objects (later stage)
    app/              the binary: main, start-up, thread wiring
```

Why this shape: it matches the layer rule (hardware, input module, wiring, output module, driver) as crate boundaries (`core` knows no drivers; only `output` code reaches `drivers`), keeps `unsafe` in two crates, and lets `cargo test -p core` run with no Qt installed. The crate list is a starting point; stage D only needs the workspace file and `core` (threads, clock, errors, log) so the first slice has a home. The study's `native/` name (rust-middle-path-study) is reused.

Alternatives:
- b) Cargo workspace at the repository root (`Cargo.toml` next to `pyproject.toml`, crates in `crates/`). Shortest commands (`cargo test` from the root) but it mixes Rust files into the top level, and `_PROGRAM` would list `crates/` and `Cargo.lock`/`Cargo.toml` as program files.
- c) A single crate, split into modules, until a second crate is clearly needed. Least setup; crate boundaries then cannot enforce the layer rule, and everything rebuilds on any edit.

### 5b. Spec: lines

- Every commit that touches `native/` carries `Spec: <page> <S/Q refs>` or `Spec: none (no behaviour change)`, as every program commit does today. A pure move of Python to Rust with no behaviour change uses `Spec: none (no behaviour change)` plus a line `Port: <module> Python to Rust`; the spec reference form stays as it is. This needs `native/` in `test_spec_line.py` (section 2c) and the three documents named there.
- A slice that changes behaviour follows the usual rule first (user approves the spec change, then code).
- Mixed commits (a Python file deleted and its Rust replacement added) are one commit, one `Spec:` line, so the program is never without either half.
- The commit batches stay as the CLAUDE.md rules say: one batch per slice, quick tests (`run_tests.py --changed` plus cargo fmt, clippy and the crate's tests), CI after the push.

Alternative for the commit line: b) a `Port:` line is required on every Rust-moving commit and checked by `test_spec_line.py` (more traceability; one more rule to remember; the map's section 2 already records where each module went).

## 6. Order and what needs the user

| # | Step | Needs the user's approval first? | Rough effort (no timing data) |
|---|---|---|---|
| 1 | Approve this proposal, option by option (1a, 2b a, 2c a, 3a a, 3b a, 4a, 5a a) | yes | the user's time |
| 2 | Spec change to 01 S156 (program folders now include `native/`), rule 5 in CLAUDE.md, AGENTS.md folder list | yes (changes a spec decision) | 15-30 min |
| 3 | Workspace skeleton `native/` with `core` (threads, clock, errors, log), `rustfmt.toml`, lint table, `rust-toolchain.toml`; the user installs rustup and VS Build Tools first (plan "Before stage 3") | no after step 1 | 1-2 h |
| 4 | Guard tests: map coverage for `.rs`, path-exists check, spec line, Rust tag check; `run_tests.py` rust part; `changed_tests.py` rule | no after step 1 | 2-4 h |
| 5 | CI `rust` job with fmt, clippy, test, deny (no Qt yet) | no after step 1 | 1-2 h, plus 2-3 CI runs |
| 6 | AGENTS.md "Rust code" section | no after step 1 | about 1 h |

Steps 3 to 6 touch different files (crate, tests, workflow, AGENTS.md) and can run in parallel agents; step 2 first, since the guard and document edits share its wording.

## 7. Unverified

- That `windows-latest` has a Rust and Qt-compatible MSVC setup as assumed (RP-BUILD, not checked here).
- Cargo-deny, rust-cache and install-qt-action behaviour on this runner: from general knowledge, not tested.
- The regex scan for `#[test]` finds every test (macros that generate tests, `#[rstest]`, would be missed).
- That `panic = "unwind"` plus catching at the thread boundary is compatible with the cxx-qt and PyO3 boundaries (panics must not cross FFI; each `extern "C"` and callback needs its own catch, `catch_unwind`): to be settled in the first slice that has an FFI boundary.
- All time figures: no timing data.
