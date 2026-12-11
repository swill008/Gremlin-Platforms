# Native code (the Rust workspace, native/)

**Approved 2026-12-11 (user: "approved as recommended", every option a) to
`claude/plans/rust-port-process.md`; skeleton built 2026-12-11 (D-BUILD).**
This page owns the Rust workspace as a whole: its layout, its tooling and the
guards that keep it on the program map. What each Rust module does moves to
the page of the subsystem it replaces, one slice at a time (the Python line is
replaced by the Rust path in the same commit, never both). Code stage: skeleton
only, no behaviour yet; the Rust port plan is `claude/plans/rust-port.md`.

## 1. Purpose

The Rust port replaces the Python program one slice at a time. This page keeps
the part that is not any one slice: one Cargo workspace in `native/`, the same
checks on every Rust change that Python code gets (format, lint, tests, the
`Spec:` commit line, the program map), and the continuous integration (CI) job
that runs them.

## 2. Files

Built 2026-12-11 (D-BUILD); the first behaviour (stage E foundations) added 2026-12-11 by E-CORE and E-WIRE.
- `native/Cargo.toml` (workspace, shared `edition`, `license`, the lint table `[workspace.lints]`), `native/Cargo.lock` (committed, the only source of versions), `native/rust-toolchain.toml` (pinned toolchain 1.100.1 with rustfmt and clippy), `native/rustfmt.toml` (`max_width = 100`), `native/clippy.toml` (the banned clock calls, tests may unwrap), `native/deny.toml` (cargo-deny: licences, advisories, sources), `native/.gitignore` (`target/`).
- `native/crates/core/` (crate `gremlin_core`): wiring, profile, modes, clock, threads, errors and log; no Qt, no Windows calls. Today:
  - `src/threads.rs`: the only thread starter (named `Gremlin-Platforms: <name>`, live list in `Registry` / `global()`, stop requests, bounded `shutdown(timeout)` that waits on per-thread done events and logs who is still running, panics caught and logged, real-time `timer`), mirroring `gremlin/threads.py`.
  - `src/clock.rs`: the `Clock` trait (`now`, `monotonic`, `sleep`, `wait_timeout`, `call_after`), `SystemClock` (the only real-time reads and sleeps) and `VirtualClock` (moved only by `step`; sleepers and timers in time order, ties in creation order, same-step timers, bounded settles), mirroring `gremlin/clock.py` and the test-mode fake clock.
  - `src/log.rs`: `SystemLog` (file plus ring, Python's line format `%(asctime)s %(levelname)10s %(message)s` in local time via `chrono`), `init`, `install_panic_hook`.
  - `src/error.rs`: `GremlinError` (one variant per `gremlin/error.py` class plus `ThreadStart`, `Io`, `LoggerInstalled`). `src/sync.rs`: `lock` (survives poisoning) and `Event`.
  - `src/wire.rs`: gremlin-pipe 1, the pure part (frames, handshake messages and checks, MACs, limits, `PipeError` / `PipeErrorCode`), the Rust twin of `gremlin/pipe_wire.py`; `serde_json` with `preserve_order` so bytes match Python's `json.dumps(..., separators=(",", ":"), ensure_ascii=False)`.
- `native/crates/os_win/` (crate `gremlin_os_win`): Windows calls (SendInput, hooks, raw input); `unsafe` allowed here. Today `src/pipe.rs`: gremlin-pipe 1 over named pipes (`Listener`, `connect`, `Connection`, `write_private_file`, `new_nonce`, `current_user_sid`, `pipe_sddl`), overlapped I/O, every wait a slice of at most 100 ms; deadlines on `GetTickCount64` (kernel waits, not the `Clock`). Tests `tests/pipe_loopback.rs`, `tests/pipe_interop_python.rs`.
- `native/crates/drivers/` (crate `gremlin_drivers`): dill, vJoy, ViGEm and HidHide wrappers over `libloading`; `unsafe` allowed here.
- `native/crates/actions/` (crate `gremlin_actions`): the built-in actions.
- `native/crates/scripting/` (crate `gremlin_scripting`): the PyO3 embedding and script bindings; the only crate that takes the GIL.
- `native/crates/ui/` (crate `gremlin_ui`): cxx-qt backend objects (later stage; no Qt code yet).
- `native/crates/app/` (crate `gremlin_app`): the binary, `src/main.rs` (empty `main` today).
- Guards and runners (each also on its own page): `test/unit/test_spec_line.py` (`native/` is a program folder), `test/unit/test_program_map_covers_files.py` (every `.rs`, `Cargo.toml`, `build.rs` and tool config under `native/` is named on a page; a `lib.rs` / `mod.rs` with only `mod` / `pub use` lines is trivial; `test_every_path_a_files_section_names_exists` fails on a Files line that names a missing file), `test/unit/test_spec_test_tags.py` (the `rs:` tag form), `test/run_tests.py` (the `rust` part), `test/changed_tests.py` (the `.rs` rule), `.github/workflows/ci.yml` (job `rust`).

## 3. What it owns

| Data | Owner | Written by | Read by |
|---|---|---|---|
| Dependency versions (S5) | `native/Cargo.lock` | `cargo` when a dependency is added | CI (`--locked`) |
| The lint table and Rust edition (S3) | `native/Cargo.toml` `[workspace.lints]`, `native/rustfmt.toml`, `native/clippy.toml` | the lead | `cargo clippy`, `cargo fmt` |
| The live-thread list and pending test-clock timers | `core::threads::Registry` (`threads::global()`) | `threads::start`, `timer`, `VirtualClock::call_after` | `running()`, `shutdown()` |
| Real time | `core::clock::SystemClock` | the OS | every `Clock` user |
| The system log lines and the panic hook | `core::log::SystemLog`, `log::install_panic_hook` | the `log` facade | the log file, the ring |
| The Rust wire format and handshake | `core::wire` (reference `test/golden_files/pipe_wire_handshake.json`) | the lead | `os_win::pipe` |
| The pipe security settings (SDDL, first-instance, remote-reject, identification-only, private-file DACL) | `os_win::pipe` | the lead | Windows |
| The toolchain version (S4) | `native/rust-toolchain.toml` | the lead | `rustup`, CI |
| The licence rules (S5) | `native/deny.toml` | the lead | `cargo deny` in CI |
| Which folders need a `Spec:` line (S6) | `test/unit/test_spec_line.py` `_PROGRAM` | the lead | the guard |
| The Rust test tag form (S7) | `test/unit/test_spec_test_tags.py` | the lead | the guard |

## 4. Entry points

| Entry | Where | What runs |
|---|---|---|
| `python test/run_tests.py` (the `rust` part) | `test/run_tests.py` | `cargo test --workspace --locked` in `native/`; skipped with a clear line when cargo is missing |
| `python test/run_tests.py --changed` | `test/changed_tests.py` | for a changed `.rs` or `Cargo.toml` under `native/`, `cargo test -p <crate>` |
| CI job `rust` | `.github/workflows/ci.yml` | toolchain, cache, `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo deny check` |
| The program binary | `native/crates/app/src/main.rs` | nothing yet |

## 5. Talks to

| Who | How | What |
|---|---|---|
| Python program map and guards | file reads in `test/unit/` | the guards read `native/` as text; no Rust parser |
| `test/run_tests.py`, `test/changed_tests.py` | subprocess `cargo` | tests |
| CI | `.github/workflows/ci.yml` | the `rust` job runs beside the `check` job |
| Crate boundaries (layer rule) | `Cargo.toml` dependencies | planned: only the output code depends on `drivers`; `core` depends on no other crate; `ui` and `app` come last. Today `os_win` depends on `core` (2026-12-11, E-WIRE) |
| Python peers (`gremlin/pipe_wire.py`: gremlin-ctl, the MCP server, the Device Helper) | named pipes, gremlin-pipe 1 | `os_win::pipe`; interop tested both ways |

## 6. Threads and timers

`core::threads` is the only thread starter (2026-12-11); every thread is named `Gremlin-Platforms: <name>`; `VirtualClock` timers run on their own named threads. `os_win::pipe` starts no threads.

## 7. Rule breaks

None.

## 8. Behaviour spec

- **S1** **One workspace.** All Rust code is one Cargo workspace in `native/` with the crates `core`, `os_win`, `drivers`, `actions`, `scripting`, `ui` and `app` under `native/crates/`; the repository root has no Cargo files. A new crate is added to the workspace `members` and named on this page.
- **S2** **Layering by crate.** `core` depends on no other crate and knows no Qt, driver or Windows calls; `unsafe` code is allowed only in `os_win` and `drivers` (the workspace sets `unsafe_code = "deny"`, those two crates allow it).
- **S3** **Format and lint.** `cargo fmt --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass with no baseline file. The workspace lint table sets `clippy::all` deny and `unwrap_used`, `expect_used`, `print_stdout`, `print_stderr`, `disallowed_methods` warn (errors under `-D warnings`); tests may unwrap. `Instant::now`, `SystemTime::now` and `thread::sleep` are banned by `clippy.toml` outside the future clock module. A lint that cannot be met gets a local `#[allow(...)]` with a reason.
- **S4** **Pinned toolchain.** `native/rust-toolchain.toml` pins the Rust version (1.100.1, msvc target, with rustfmt and clippy); CI uses the same.
- **S5** **Locked dependencies.** `native/Cargo.lock` is committed and the only source of versions; CI builds with `--locked`; `cargo deny check` enforces GPL-3.0-compatible licences, no known advisories and crates.io as the only registry.
- **S6** **Spec line.** A commit that touches `native/` carries `Spec: <page> <refs>` or `Spec: none (no behaviour change)`, like any program commit; a Python-to-Rust move with no behaviour change uses `Spec: none (no behaviour change)`.
- **S7** **Map and tags.** Every `.rs` file, `Cargo.toml`, `build.rs` and tool config under `native/` is named in a page's Files section (a folder named there covers its files; a trivial `lib.rs` / `mod.rs` is exempt); a Files line that names a file that does not exist fails the guard. A spec test tag for a Rust test is `test: rs:<crate>::<module>::<test_name>` in square brackets (crate = folder name under `native/crates/`), checked against a text scan for `#[test]` functions.
- **S8** **Tests run where Python tests run.** `test/run_tests.py` has a `rust` part that runs the workspace's cargo tests (skipped with a clear line when cargo is not installed); `--changed` runs the changed crate's tests; CI runs the same plus fmt, clippy and deny in the separate job `rust`, beside the Python job `check`.

## 9. Questions for the user

None open.

## 10. Known gaps

- RUST-NO-QT-CI: the CI job installs no Qt (no cxx-qt code yet); add the Qt setup step when the first cxx-qt code lands.
- RUST-DENY-UNTRIED: `cargo deny` is not installed on the PC and `deny.toml` was written without running it; the first CI run is the first check of it.
- RUST-PARITY-JOB: the parity corpus step in the `check` job (needs the test seam and the built exe) is not built (proposal section 4, "left for the stage that builds the seam").
- RUST-LICENSES: AGENTS.md asks for a `licenses/` entry per crate; none yet for `log`, `thiserror`, `chrono`, `hex`, `hmac`, `sha2`, `serde_json`, `getrandom`, `windows`.
- RUST-PANIC-HOOK-UNUSED: nothing calls `log::install_panic_hook` yet; `main` should install it first once `app` depends on `core`.
- RUST-WIRE-NAN: Python's `pipe_wire` writes NaN / Infinity (not valid JSON); the Rust side refuses such a body as `bad_frame` and writes NaN as `null`. Python `1e16` is `1e+16`, serde_json differs; nothing in the golden file is affected.
- RUST-PIPE-DACL-READBACK: no Rust test reads the pipe's security settings back from the OS (only the SDDL text); Python's partial-frame timeout test has no Rust twin.
- RUST-NO-TIMING: no timing rows for Rust work in `claude/timings.md` yet; add them from the first CI runs.

## 11. Size and test coverage

Rust: `gremlin_core::tests::crate_name`; E-CORE 28 tests (`rs:core::clock::*` 11, `rs:core::threads::*` 7 incl. `only_this_module_starts_threads`, `rs:core::log::*` 5, `rs:core::error::*` 3, `rs:core::sync::*` 2); E-WIRE 15 in `rs:core::wire::*` (golden MACs and frame bytes from `test/golden_files/pipe_wire_handshake.json`), 16 in `rs:os_win::pipe_loopback::*`, 2 in `rs:os_win::pipe_interop_python::*` (Rust client to Python listener, Python client to Rust listener). Python guards: `test_spec_line.py::test_the_rule_reads_spec_lines`, `test_program_map_covers_files.py::test_every_program_file_is_on_a_map_page`, `::test_every_path_a_files_section_names_exists`, `::test_a_trivial_module_file_is_recognised`, `test_spec_test_tags.py::test_a_rust_tag_is_checked`, `::test_the_rust_scan_finds_cargo_test_paths`.

## 12. Review

| Decision | Summary |
|---|---|
| D-RUST-PROCESS (2026-12-11, user: "approved as recommended") | `claude/plans/rust-port-process.md`, every option a): Rust section in `AGENTS.md`; map pages and guards cover `.rs` files and stale Files lines; `rs:` test tags; a `rust` part in `run_tests.py` and the `.rs` rule in `changed_tests.py`; a second CI job `rust`; one workspace in `native/` and `native/` under the `Spec:` rule |
