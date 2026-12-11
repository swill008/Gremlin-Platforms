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

Built 2026-12-11 (D-BUILD); the first behaviour (stage E foundations) added 2026-12-11 by E-CORE and E-WIRE; the driver ABI and loaders (R-DRIVERS), the fingerprint keys (R-FINGER) and the SID alias helper (R-SID) added 2026-12-11.
- `native/Cargo.toml` (workspace, shared `edition`, `license`, the lint table `[workspace.lints]`), `native/Cargo.lock` (committed, the only source of versions), `native/rust-toolchain.toml` (pinned toolchain 1.100.1 with rustfmt and clippy), `native/rustfmt.toml` (`max_width = 100`), `native/clippy.toml` (the banned clock calls, tests may unwrap), `native/deny.toml` (cargo-deny: licences, advisories, sources), `native/.gitignore` (`target/`).
- `native/crates/core/` (crate `gremlin_core`): wiring, profile, modes, clock, threads, errors and log; no Qt, no Windows calls. Today:
  - `src/threads.rs`: the only thread starter (named `Gremlin-Platforms: <name>`, live list in `Registry` / `global()`, stop requests, bounded `shutdown(timeout)` that waits on per-thread done events and logs who is still running, panics caught and logged, real-time `timer`), mirroring `gremlin/threads.py`.
  - `src/clock.rs`: the `Clock` trait (`now`, `monotonic`, `sleep`, `wait_timeout`, `call_after`), `SystemClock` (the only real-time reads and sleeps) and `VirtualClock` (moved only by `step`; sleepers and timers in time order, ties in creation order, same-step timers, bounded settles), mirroring `gremlin/clock.py` and the test-mode fake clock.
  - `src/log.rs`: `SystemLog` (file plus ring, Python's line format `%(asctime)s %(levelname)10s %(message)s` in local time via the `time` crate, UTC if the local offset cannot be read; chrono replaced 2026-12-11, RUSTSEC-2026-0543 unmaintained), `init`, `install_panic_hook`.
  - `src/fingerprint.rs`: the keys that identify things on disk and in the stores, the Rust twins of the Python rules: `stored_guid_key` (`modules/ids.py`), `library_device_key` (`device_library.py` `_derived_key`), `history_picture_name` (`history.py` keep_file), `profile_recovery_key` with `windows_abspath_normcase` (`profile_recovery.py` `profile_key`), `background_key` / `background_key_text` with `python_json_dumps_sorted` (`modules/store.py` `background_key`); SHA-1 through `sha1`. Not mirrored yet: `store.id_key`.
  - `src/error.rs`: `GremlinError` (one variant per `gremlin/error.py` class plus `ThreadStart`, `Io`, `LoggerInstalled`). `src/sync.rs`: `lock` (survives poisoning) and `Event`.
  - `src/wire.rs`: gremlin-pipe 1, the pure part (frames, handshake messages and checks, MACs, limits, `PipeError` / `PipeErrorCode`), the Rust twin of `gremlin/pipe_wire.py`; `serde_json` with `preserve_order` so bytes match Python's `json.dumps(..., separators=(",", ":"), ensure_ascii=False)`.
- `native/crates/os_win/` (crate `gremlin_os_win`): Windows calls (SendInput, hooks, raw input); `unsafe` allowed here. Today `src/pipe.rs`: gremlin-pipe 1 over named pipes (`Listener`, `connect`, `Connection`, `write_private_file`, `new_nonce`, `current_user_sid`, `pipe_sddl`), overlapped I/O, every wait a slice of at most 100 ms; deadlines on `GetTickCount64` (kernel waits, not the `Clock`). `Listener::dacl_sddl()` reads the waiting instance's security back from Windows. `canonical_sid(text)` turns a SID alias (`BA`, `LA`) or an `S-1-` string into the full SID string (2026-12-11, R-SID). Tests `tests/pipe_loopback.rs`, `tests/pipe_interop_python.rs`, `tests/pipe_security.rs` (the security test compares SIDs by value, so the CI runner's Administrator, shown as `LA`, matches).
- `native/crates/drivers/` (crate `gremlin_drivers`): driver wrappers over `libloading`; `unsafe` allowed here. HidHide is not started. Today (R-DRIVERS, 2026-12-11):
  - `src/abi.rs`: `#[repr(C)]` `Guid`, `JoystickInputData`, `AxisMap`, `DeviceSummary`, `XusbReport`, and `pub type Bool = i32` (4 bytes, replacing Python's `c_bool` in 13 vJoy places). Compile-time size and alignment checks.
  - `src/dll.rs`: `DllError` (load failed, missing function named, real vJoy refused), its conversion to `GremlinError`, the `open()` loader and the table macro that declares each driver's functions.
  - `src/dill.rs`, `src/vjoy.rs`, `src/vigem.rs`: `extern "C"` function-pointer types for every function and callback in `test/golden_files/driver_abi.json`, with `Dill::load`, `VJoy::load`, `ViGEm::load`. `dill` `device_exists` / `get_button` and ViGEm `vigem_target_is_attached` stay 1 byte (`u8`). `VJoy::load` refuses `vJoyInterface.dll` unless `GREMLIN_REAL_VJOY=1` is set (`vjoy.rs` `REAL_VJOY_ENV`).
  - `src/golden_tests.rs`: checks the structures, function types and callbacks against `test/golden_files/driver_abi.json`, and the loaders' error paths.
  - `src/lib.rs`: the module list and re-exports.
  - R-FAKES (2026-12-11): `src/events.rs` (275): dill's callbacks only enqueue into a bounded `sync_channel` (`DriverEvent`, `EventQueue::push`, `event_queue(capacity)`, `EventReceiver`, `install` / `uninstall`); a full queue drops and counts (`dropped`), events with no queue installed are counted (`unrouted`). `src/hat.rs` (82): `HatDirection` (`from_xy`, `xy`, `continuous`, `from_continuous`). `src/source.rs` (70): trait `JoystickSource` and `DillSource` over `Dill`. `src/vjoy_output.rs` (405): trait `VJoyOutput`, `DllVJoy` over `VJoy`, `axis_usage`, `axis_raw`, `VJoyDeviceState`. `src/xbox_output.rs` (267): trait `XboxOutput`, `DllXbox` over `ViGEm`, `check_pad_id` (pads 1 to 4). `src/fakes.rs` (774): `FakeJoystickSource` ("Test Stick"), `FakeVJoy` and `FakeXbox`, mirroring `gremlin/test_api.py`: no DLL, no thread; they remember what the program sent.
  - Dependency `libloading` (licence in `native/licenses/libloading.txt`, ISC).
  - `src/input_thread.rs` (808; R-INPUT, 2026-12-11): `InputThread<E>`, the input thread (`start`, `stop(timeout)` bounded, `set_inline`, `is_inline`, `is_running`, `is_input_thread`): one named thread with a bounded queue (`QUEUE_LIMIT` 10,000) of calls (`call`, `call_wait(f, timeout)`) and input events (`deliver`, `set_handler`, `dropped_events`) run in order; `timer(name, delay, f)` waits on the `Clock` and runs `f` on the input thread (`InputTimer` `cancel`, `is_alive`); a heartbeat every `BEAT` (`last_beat`, `silent_for`); `stop` runs what was queued before it, refuses the rest and drops queued events; a panic in a call or the handler is logged and the loop goes on. Mirrors `gremlin/input_thread.py` and spec 06 S100 and S102.
  - `src/profile_xml.rs` (1067; R-PROFILE, 2026-12-11): the profile file in Rust: an `Element` / `Node` tree (`new`, `with_text`, `attribute`, `set_attribute`, `elements`, `child`, `text`, `set_text`, `set_float`, `set_bool`), the `Profile` model (`Mode`, `Binding`, `Input`, `Device`; `action`, `mode_chain`), `read`, `write`, `to_file_bytes`, `parse_element`, and Python's number spellings (`py_bool`, `py_float`, `parse_py_float`); modes are read as Python reads them; versions 14-16 readable (`READABLE_VERSIONS`). Dependency `roxmltree` (licence in `native/licenses/roxmltree.txt`). Tested against the golden profile samples.
- `native/crates/actions/` (crate `gremlin_actions`): the built-in actions.
- `native/crates/scripting/` (crate `gremlin_scripting`): the PyO3 embedding and script bindings; the only crate that takes the GIL.
- `native/crates/ui/` (crate `gremlin_ui`): cxx-qt backend objects (later stage; no Qt code yet).
- `native/crates/app/` (crate `gremlin_app`): the binary, `src/main.rs`: `start()` installs `gremlin_core::log::install_panic_hook` and the system log (memory only, Info, 10,000 lines), then `main` exits 0 (2026-12-11, R-HOUSE); depends on `gremlin_core` and `log`.
- `native/licenses/<crate>.txt` (12 files: getrandom, hex, hmac, libloading, log, roxmltree, serde_json, sha1, sha2, thiserror, time, windows): crate, version, licence (`MIT OR Apache-2.0` mostly, used under MIT; libloading ISC) and the licence texts (AGENTS.md rule; R-HOUSE). `time` replaced chrono and `sha1` was added for the fingerprint keys (2026-12-11).
- `native/deny.toml`: `allow-wildcard-paths = true` (2026-12-11); `cargo deny` now runs locally and in CI.
- Guards and runners (each also on its own page): `test/unit/test_spec_line.py` (`native/` is a program folder), `test/unit/test_program_map_covers_files.py` (every `.rs`, `Cargo.toml`, `build.rs` and tool config under `native/` is named on a page; a `lib.rs` / `mod.rs` with only `mod` / `pub use` lines is trivial; `test_every_path_a_files_section_names_exists` fails on a Files line that names a missing file), `test/unit/test_spec_test_tags.py` (the `rs:` tag form), `test/run_tests.py` (the `rust` part), `test/changed_tests.py` (the `.rs` rule), `.github/workflows/ci.yml` (job `rust`).

- Stage F/G additions (2026-12-11, after a3d6a242):
  - `native/crates/core/src/event.rs` (R-WIRING): `InputType`, `HatDirection`, `AxisButtonDirection`, `ModeType`, `InputId`, `InputKey`, `InputValue`, `Event`, `Value`, `UUID_VIRTUAL`, `UUID_KEYBOARD`; mirrors `gremlin/types.py` and `base_classes.Value`.
  - `native/crates/core/src/wiring.rs` (R-WIRING, R-OUTCTX, R-FIX): the `Action` trait (`process(&mut self, &Event, &mut Value, &mut ActionContext) -> bool`), `ActionSequence`, `UnknownAction`, `Activation`, `ActionFactory` / `BuildContext`, `Request` (incl. `ReleaseTemporary`), `ModeStack` (port of `mode_manager.py`), `VirtualAxisButton` / `VirtualHatButton`, `Dispatch` and `Wiring` (`build`, `start`, `stop`, `process_event`); Logical Device sends run at once inside the sending action (06 S100, S94 MAX_HOPS 8). Contract: `claude/plans/rust-action-contract.md`.
  - `native/crates/core/src/output.rs` (R-OUTCTX): output traits (vJoy, Xbox, keyboard via a key sender thread, mouse), `Outputs` (held keys/buttons released at Stop, last first), `Recorder` fake, `NoOutput`.
  - `native/crates/core/src/run_scope.rs` (R-OUTCTX): `RunScope` timers on the input thread's clock, cancelled at Stop; fire-at-Stop timers (pulse release).
  - `native/crates/actions/src/math.rs` (R-MATH): deadzone, Piecewise Linear and Cubic Spline curves, `response_value`, axis sensitivity, dual-axis deadzone, merge operations, split axis; held to `test/golden_files/axis_math.json` (generator `test/golden_files/make_axis_math.py`).
  - `native/crates/actions/src/{description,change_mode,pause_resume}.rs` and `register_all` in `lib.rs` (R-ACT-MODES): the first action ports.
  - `native/crates/scripting/` (G-EMBED): `ScriptHost` (PyO3 0.30.1; `load`, `callbacks`, `call` with the GIL held only for the call), the `gremlin` package seen by scripts (`src/stubs/types.py`, `src/stubs/user_script.py`), `sys.path` reset to the standard library plus host folders; tests `tests/host.rs`, `tests/pythonpath.rs`. Builds against `PYO3_PYTHON` (CI rust job sets up Python 3.13).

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
| The SID alias rule (`BA`, `LA` to the full SID string) | `os_win::pipe::canonical_sid` | the lead | `tests/pipe_security.rs` |
| The driver structure layouts and function signatures (R-DRIVERS) | `drivers::abi`, `drivers::dill`, `drivers::vjoy`, `drivers::vigem` (reference `test/golden_files/driver_abi.json`) | the lead | `drivers::dll` loaders, `golden_tests` |
| The input thread's queue, timers and heartbeat (R-INPUT) | `core::input_thread::InputThread` (mirrors `gremlin/input_thread.py`) | `call`, `call_wait`, `deliver`, `timer`, `set_handler` | the input thread's loop |
| The profile file model and its Python-form writing (R-PROFILE) | `core::profile_xml` (reference: golden profile samples, Python `profile.py`) | `read`, `write`, `to_file_bytes` | the profile, modes and actions once they move |
| The driver event queue (bounded, drops counted, unrouted counted) (R-FAKES) | `drivers::events` | the dill callbacks (enqueue only) | the input thread's source reader |
| The driver edges as traits and their test-mode fakes (R-FAKES) | `drivers::source`, `vjoy_output`, `xbox_output` (DLL side), `drivers::fakes` (fake side; mirrors `gremlin/test_api.py`) | the output code (later) | tests, the wiring |
| The identity keys of stored items (R-FINGER) | `core::fingerprint` (reference: Python's `modules/ids.py`, `device_library.py`, `history.py`, `profile_recovery.py`, `modules/store.py`) | the lead | the library, history, recovery and background stores once they move |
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
| Python reference code (`gremlin/input_thread.py`, `gremlin/test_api.py`, `gremlin/profile.py`) | read as the behaviour to match | `input_thread.rs`, `fakes.rs` and `profile_xml.rs` copy it; `profile_xml` is checked against the golden profile files under `test/golden_files/` |
| Driver DLLs (`dill`, `vJoyInterface.dll`, ViGEm) | `libloading`, C calling convention (`extern "C"`) | `gremlin_drivers`: loaded by name at run time; `GREMLIN_REAL_VJOY=1` is the only way to open the real vJoy DLL (R-DRIVERS) |

## 6. Threads and timers

`core::threads` is the only thread starter (2026-12-11); every thread is named `Gremlin-Platforms: <name>`; `VirtualClock` timers run on their own named threads. `core::input_thread` starts its one thread through `core::threads` (named `Gremlin-Platforms: input thread`) and its timers wait on the `Clock`; `os_win::pipe`, `drivers` (the dill callback only enqueues) and `core::fingerprint` start no threads.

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

- RUST-LD-REENTRY (note, 2026-12-11, R-FIX): a binding re-entered by its own Logical Device loop (A to A, A to B to A) runs right after it returns; Python runs it again inside itself. Same outputs and hop count; only the order within that binding differs, in a loop 06 S94 already reports as a fault. Open question to the user (keep, or `process(&self)` with interior mutability).
- RUST-CYCLE-PER-ACTION (2026-12-11, R-ACT-MODES): Python's Change Mode Cycle keeps its position per action (ModeSequence); the Rust `cycle` request works from the current mode; same results in the ported tests.
- RUST-BEZIER (2026-12-11, R-MATH): the Cubic Bezier Spline curve of Response Curve is not ported.
- RUST-SCRIPT-HOST-PARTIAL (2026-12-11, G-EMBED): variable classes are Python stubs (the study recommends Rust classes); callbacks get only the event (no vjoy/joy/keyboard/osc); keyboard()/periodic(), the macro/clock modules, the 5 s limit on a script's top-level code, the per-Run script-folder `sys.path` and the `python313._pth` packaging are not built; development builds still run `.pth` files.
- RUST-ACTIONS-TODO (2026-12-11): 25 of 28 actions are not ported to Rust yet (Description, Change Mode, Pause/Resume are).

- RUST-NO-QT-CI: the CI job installs no Qt (no cxx-qt code yet); add the Qt setup step when the first cxx-qt code lands.
- RUST-DENY-UNTRIED: `cargo deny` now runs locally and in CI (job `rust`, `taiki-e/install-action`); keep this open until CI passes with it.
- RUST-DRV-NO-DLL-TEST: the DLL implementations (`DillSource`, `DllVJoy`, `DllXbox`) are compiled but never run in tests (no real driver); only the fakes are tested.
- RUST-DRV-XBOX-OWN-PADS: `DllXbox` lacks Python's `own_pads.before_plug`; and Python's `FakeViGEm` reuses a pad slot after an unplug (the Rust fake may differ).
- RUST-PROFILE-PRUNE: `profile_xml` does not prune unused library actions on write (Python does).
- RUST-PROFILE-VERSION: `profile_xml` writes the version back as it read it (Python writes 16).
- RUST-PROFILE-SECTIONS: unknown top-level sections of a profile file are dropped, and a namespaced attribute keeps only its local name.
- RUST-PROFILE-LOAD-WARNINGS: the mode load warnings Python logs are not produced by `profile_xml`.
- RUST-DRV-NO-HIDHIDE: no HidHide wrapper yet (the crate description names it).
- RUST-DRV-DILL-BOOL: the bool width of dill's `device_exists` / `get_button` is unverified (dill is closed source); both stay 1 byte (`u8`).
- RUST-DRV-VJOY-NAME: the vJoy refusal checks only the file name of the DLL (a renamed copy of the real DLL would load).
- RUST-FP-CASE: case folding in `windows_abspath_normcase` uses Rust `to_lowercase`, which may differ from Windows' folding for rare characters.
- RUST-FP-IDKEY: `store.id_key` is not mirrored in `core::fingerprint` yet.
- RUST-PARITY-JOB: the parity corpus step in the `check` job (needs the test seam and the built exe) is not built (proposal section 4, "left for the stage that builds the seam").
- RUST-WIRE-NAN: Python's `pipe_wire` writes NaN / Infinity (not valid JSON); the Rust side refuses such a body as `bad_frame` and writes NaN as `null`. Python `1e16` is `1e+16`, serde_json differs; nothing in the golden file is affected.
- RUST-NO-TIMING: no timing rows for Rust work in `claude/timings.md` yet; add them from the first CI runs.

## 11. Size and test coverage

R-DRIVERS (2026-12-11): `rs:drivers::golden_tests::structures_match_driver_abi_json`, `::functions_and_callbacks_match_driver_abi_json`, `::declared_names_are_the_table_fields`, `::loaders_name_the_dll_when_the_file_is_absent`, `::vjoy_loader_refuses_the_real_dll_without_the_variable`, `::resolve_names_the_missing_function` (6). R-FINGER (2026-12-11): `rs:core::fingerprint::*` 11 tests in the module (`stored_guid_forms`, `library_key_golden`, `library_key_computed_by_python`, `history_name_golden`, `history_name_suffix_rules`, `recovery_key_golden`, `recovery_key_computed_by_python`, `recovery_key_relative_paths_use_cwd`, `background_key_golden`, `json_dumps_matches_python`, `background_key_with_python_values`). R-SID (2026-12-11): `rs:os_win::pipe_security::canonical_sid_aliases` (1).

R-INPUT (2026-12-11): `rs:core::input_thread::tests::*` 15 tests (`calls_and_events_run_in_order_on_the_named_thread`, `call_wait_returns_the_result_or_the_panic`, `call_wait_times_out_instead_of_hanging`, `calls_without_the_thread_or_inline_mode_are_refused`, `inline_mode_runs_on_the_callers_thread`, `timers_fire_on_the_input_thread_in_time_order_under_virtual_steps`, `a_timer_cancelled_on_the_input_thread_never_runs`, `a_timer_on_the_system_clock_runs_on_the_input_thread`, `stop_runs_what_was_queued_before_it_and_refuses_the_rest`, `stop_is_bounded_with_a_stuck_call`, `a_run_stop_drops_the_events_queued_behind_it`, `a_handler_can_clear_itself`, `a_panicking_call_is_logged_and_the_loop_goes_on`, `the_heartbeat_follows_the_clock_and_stops_while_a_call_is_stuck`, `the_input_thread_cannot_stop_itself`). R-PROFILE (2026-12-11): `rs:core::profile_xml::tests::*` 15 tests (`every_golden_sample_keeps_its_meaning`, `read_write_read_gives_an_equal_model`, `repeated_saves_do_not_grow` (the Rust writer avoids to-do 168), `layout_of_plain_samples_matches_python`, `unknown_action_survives_with_the_same_meaning`, `python_number_spellings_are_kept`, `py_float_matches_python_str`, `a_changed_value_is_written_in_python_form`, `modes_keep_their_parents`, `modes_are_read_as_python_reads_them`, `versions_outside_the_readable_ones_are_refused`, `a_binding_to_a_missing_action_is_refused`, `new_profile_is_python_empty_profile`, `awkward_text_and_attributes_round_trip`, `compare_helper_sees_differences`). R-FAKES (2026-12-11): 20 tests in the driver modules: `rs:drivers::events::tests::*` 5 (`callback_delivers_every_event_in_order_per_thread`, `full_queue_drops_and_counts_without_blocking`, `device_change_callback_enqueues_the_summary`, `without_a_queue_events_are_counted_as_unrouted`, `receiver_times_out_when_empty`), `rs:drivers::hat::tests::*` 2 (`every_direction_round_trips`, `unknown_values`), `rs:drivers::vjoy_output::tests::*` 2 (`axis_raw_matches_python`, `axis_usages`), `rs:drivers::xbox_output::tests::pad_ids_run_one_to_four`, `rs:drivers::fakes::tests::*` 10 (`stick_matches_test_api`, `vjoy_devices_follow_the_stick`, `sent_input_arrives_in_order_only_while_started`, `stick_axis_raw_matches_python_rounding`, `vjoy_rest_state_and_counts`, `vjoy_writes_need_ownership`, `vjoy_acquire_set_read_relinquish`, `vjoy_busy_and_reset`, `fakes_work_behind_the_traits`, `xbox_pads_plug_in_keep_reports_and_unplug`). RUST-DRV-NO-IO and RUST-DRV-NO-DILL-QUEUE are closed by R-FAKES (traits, fakes and the bounded dill queue exist); what is left is RUST-DRV-NO-DLL-TEST.

Rust: `gremlin_core::tests::crate_name`; E-CORE 28 tests (`rs:core::clock::*` 11, `rs:core::threads::*` 7 incl. `only_this_module_starts_threads`, `rs:core::log::*` 5, `rs:core::error::*` 3, `rs:core::sync::*` 2); E-WIRE 15 in `rs:core::wire::*` (golden MACs and frame bytes from `test/golden_files/pipe_wire_handshake.json`), 16 in `rs:os_win::pipe_loopback::*`, 2 in `rs:os_win::pipe_interop_python::*` (Rust client to Python listener, Python client to Rust listener); R-HOUSE: `rs:os_win::pipe_loopback::partial_frame_times_out_and_closes` (5 s), `rs:os_win::pipe_security::dacl_current_user_only`, `::dacl_allow_admins`, `rs:app::tests::main_installs_hook_and_log_then_returns`. Python guards: `test_spec_line.py::test_the_rule_reads_spec_lines`, `test_program_map_covers_files.py::test_every_program_file_is_on_a_map_page`, `::test_every_path_a_files_section_names_exists`, `::test_a_trivial_module_file_is_recognised`, `test_spec_test_tags.py::test_a_rust_tag_is_checked`, `::test_the_rust_scan_finds_cargo_test_paths`.

## 12. Review

| Decision | Summary |
|---|---|
| D-RUST-PROCESS (2026-12-11, user: "approved as recommended") | `claude/plans/rust-port-process.md`, every option a): Rust section in `AGENTS.md`; map pages and guards cover `.rs` files and stale Files lines; `rs:` test tags; a `rust` part in `run_tests.py` and the `.rs` rule in `changed_tests.py`; a second CI job `rust`; one workspace in `native/` and `native/` under the `Spec:` rule |
