# RP-TESTS: the test suite and the Rust port

Agent RP-TESTS, read-only study. Started 09:54, ended 09:56 (2026-12-11).
Scope: `test/` against the plan `claude/plans/rust-port.md` ("Scope decided").

## Verdict

The plan's test line ("behaviour tests may stay Python through the script bindings or
the control API; unit tests of moved code are rewritten in Rust"; "test rewrite about
half") is not ready yet. Three things are missing.

1. Today almost no test is a black-box test. About 1,000 of the 1,126 Python test files
   import program modules and patch internals in the same process. The control API
   (the only black-box way in today) cannot inject joystick input, read output, or step
   time.
2. The harness itself is Python-internal. That covers the fakes, the vJoy guard, the
   hang watch, the thread, signal and timer leak checks, and the qapp fixture. Each one
   needs a Rust counterpart.
3. The rewrite share is closer to **65-75 % of the Python test lines** than half.

The port is still testable. It needs one step first: before any program code moves,
add a test seam (input injection, output capture, a virtual clock and fake drivers,
switched on by a test-only flag) and move the behaviour suites onto it, in the Python
program. The same suites can then run against both programs during the cut-over.

## Measurement (Python script over `test/`, file-level regex buckets; overlaps noted)

Total: 1,318 files and 423k lines in `test/`. Of these, 1,126 `.py` files hold 274k
lines (newline count). That is more than the plan's "~226k". The difference is
unverified; it is probably a different counting method. The data files are separate:
96k lines of JSON, 8.7k of XML profiles, 96 PNG goldens and 4 QML/JS harness files.

| Category (exclusive buckets) | Files | Lines | Fate |
|---|---|---|---|
| A. No program import: doc/process guards, QML-text scans, tools | 238 | 35.4k | **Survives** mostly. Guards that list `gremlin/*.py` need retargeting (see 4-6) |
| of which read `.qml` text only | 75 | 15.1k | Survives (QML stays) |
| B1. Imports program, heavy internals (5 or more private attributes or patches) | 368 | 113.4k | **Rewrite in Rust** (or drop) |
| B2. Imports program, light internals | 376 | 69.4k | **Needs seam**: about half can become black-box tests on the new seam, half rewritten |
| C. Loads QML in-process with PySide6 (QQmlApplicationEngine and similar) | 138 | 53.3k | **Needs seam and harness rewrite**: the backend becomes cxx-qt, and PySide6 cannot host it |
| D. Uses the control API (`gremlin_ctl`) | 6 | 2.6k | **Survives** if the wire protocol is kept byte-for-byte |
| Harness `test/*.py` (conftest 988, run_tests 699, vjoy_guard 267, and others) | 11 | 2.7k | Rework: the parts runner survives; the fixtures and guards are rewritten |

Overlapping counts (any file):

| Trait | Files | Lines |
|---|---|---|
| Imports `gremlin`/`action_plugins`/`vjoy`/`vigem`/`dill`/`gremlin_ctl` | 882 | 238k |
| Uses PySide6 | 517 | 170k |
| Reads `._private` attributes | 662 | 203k |
| `monkeypatch.` | 422 | 126k |
| `mock.patch`/`patch(` | 77 | 19k |
| Reads program `.py` source text (open/read_text/ast/glob together with a program path) | 222 | 84k |
| Reads `.qml` source text | 192 | 71k |
| Uses the fake joystick/vJoy/input modules | 176 | 64k |
| Clock/timer control (`gremlin.clock`, VirtualTimers, monotonic) | 230 | 93k |
| Threads, sleeps or polling waits | 339 | 116k |
| Spec/`Spec:` markers | 265 | n/a |
| `user_script` | 50 | 13k |
| Golden/screenshot | 53 | 22k (95 PNGs in `test/unit/rig_editor_golden/`) |

**Rough rewrite share:** B1 (113k) + half of B2 (~35k) + C (53k), about 200k of 274k,
which is **~70 %**. A further 10-15k of guards and harness need rework. Only A, D and
the data files (XML profiles, JSON expectations, goldens) survive as they are. The
plan's "about half" is low.

## Findings

| # | Finding | Evidence | Impact | Severity | What the plan must add |
|---|---|---|---|---|---|
| 1 | The control API has no way to inject input, read outputs or step time, so "behaviour tests through the control API" is not possible today | `gremlin/control_api.py` (1,430 lines): the handlers are state, devices, run start/stop, profile load/save, options, windows and log. A grep for inject/simulate/input/output finds nothing | Black-box parity tests cannot exist yet | **blocker** | A test-only API surface (for example `test.inject_input`, `test.outputs`, `test.clock_advance`, `test.fake_devices`), off unless a test flag is set. Build it in Python first |
| 2 | Behaviour suites are in-process Python. `action_interaction` builds `JoystickGremlinApp` and the logical devices directly, and journeys call QML functions and the Python models' slots in a child process | `test/action_interaction/conftest.py` imports `gremlin.ui.backend`, `joystick_gremlin`, `dill`; `test/journeys/_harness.py` docstring | None of them run against a Rust program unchanged | **blocker** | Convert `action_interaction` (24 py files plus 20 XML profiles) and journeys (16) to the seam from #1 **before** the port. They become the parity corpus |
| 3 | Fake hardware is Python monkeypatching of ctypes structures and functions | `test/fake_hardware.py` builds `dill._DeviceSummary` and replaces the dill/vjoy functions; `test/fake_input.py` replaces `win32api.keybd_event` and `sendinput._send_input` | A Rust core cannot be patched this way | **major** | Rust traits for each driver edge (joystick input, vJoy, ViGEm, HidHide, SendInput/keybd, hooks) with fake implementations chosen at start-up by a flag. Usable both from `cargo test` and from the test seam |
| 4 | Fake time is a patched Python module | `gremlin/clock.py` (`now`/`monotonic`/`sleep` "so a test can run them on a clock it steps"); `test/action_interaction/virtual_timers.py` patches `threads.main_timer` through `mock` | Timing actions (Double Tap, Tempo, Smart Toggle, macros) lose deterministic tests | **major** | One `Clock` trait in Rust behind every timer and sleep, plus a virtual clock that tests step. It is exposed to `cargo test` and to the test seam (`clock_advance`). Port `virtual_timers` semantics: fire in due order, on the test thread |
| 5 | The vJoy guard works at the Python import level | `test/vjoy_guard.py`: intercepts the `vjoy.vjoy_interface` load and ctypes `CDLL`/`WinDLL` of `vjoyinterface.dll`, and is also installed in child programs through `test/hang_trace/sitecustomize.py` | The Rust program loads the DLL itself, so the guard sees nothing. Tests could load real vJoy, which is a safety risk on this PC | **major** | A guard in the Rust loader: refuse `vJoyInterface.dll` unless `GREMLIN_REAL_VJOY=1`, plus a test that checks the process's loaded modules after each test, in both cargo and pytest |
| 6 | Hang and leak detection reads Python state only | `test/hang_trace/stall_watch.py` uses `faulthandler.dump_traceback`; `conftest.py:742` `threading.enumerate()` (threads left running); signal-receiver leak check (`_signal_receivers`), cross-thread timer check, deferred-delete flush | Rust threads and cxx-qt objects are invisible: hangs give no stacks and leaks pass | **major** | A Rust watchdog that dumps all thread stacks (or a minidump) on a stall. A debug counter of live threads, timers and connections, readable through the seam. Port the EXIT HANG check to the new process |
| 7 | 138 files load QML in-process through PySide6, and 271 use off-screen harnesses | bucket C; `qapp` fixture builds `JoystickGremlinApp` (`conftest.py:267`) | The backend becomes cxx-qt, so these harnesses must be rebuilt (a Rust QML test host, or driving through the control API's window commands) | **major** | Decide the QML-test host for cxx-qt (QtQuickTest in a Rust binary, or a test build of the app with the seam). Budget it as its own stage |
| 8 | Screenshot goldens assume today's Qt build | 95 PNGs in `rig_editor_golden/`, `test_rig_editor_golden.py` | cxx-qt links against an installed Qt, while PySide6 ships its own. Fonts and rendering can differ, so every golden may change (unverified) | minor | Pin the Qt version to PySide6's. Regenerate and review the goldens once at the cut-over, as a recorded step |
| 9 | The control API transport is Python's `multiprocessing.connection` (AF_PIPE, HMAC challenge) | `control_api.py:456-510` uses `Listener`, `answer_challenge`, `deliver_challenge` | If `gremlin_ctl` stays Python, the Rust server must reproduce that framing and handshake exactly. Otherwise D-bucket tests and the gremlin MCP tools break | **major** | Pin the wire protocol in a spec page and add a protocol conformance test that runs against both servers |
| 10 | The process guard tests list Python paths | `test/unit/test_spec_line.py:22-26` `_PROGRAM` and `_PROGRAM_FILES`; `test_program_map_covers_files.py:84-108` globs `gremlin/*.py`, `action_plugins`, `vjoy`, `gremlin_ctl` | Rust files would escape the `Spec:` line rule and the map coverage, and the map test may pass on an emptied `gremlin/` | **major** | Extend both guards to the Rust crate paths and `*.rs` (and the cxx-qt bridge files) in the first port commit |
| 11 | Changed-test selection and type checks are Python-only | `test/changed_tests.py`; `tools/pyright_baseline.py` in the commit rules | `--changed` misses Rust edits, and there is no lint baseline for Rust | minor | Map `.rs` to `cargo test` plus the parity suites; use `cargo clippy -D warnings` in place of pyright for Rust |
| 12 | 222 test files read program `.py` source text (source-pinning tests) | measurement above | These break silently or become vacuous when the `.py` files go | major | Sweep them: rewrite the useful ones as behaviour tests or Rust tests, and delete the rest under change control |
| 13 | Spec traceability lives in Python test files | 265 files with spec markers; map section 11 "tests" | Rust tests carry no S/Q refs, so map section 11 goes stale | minor | A spec-tag convention for Rust tests (for example `// Spec: <page> S..`) and a guard that reads it |
| 14 | Test isolation resets Python module globals | `test/isolation.py` `forget_controller_tracker` sets `module._TRACKER = None` | In Rust, the global state needs an explicit reset | minor | A rule that Rust singletons are created per run or session, with a `reset_for_test` reached through the seam |
| 15 | `test/integration` uses real vJoy as a loopback on purpose | `test/fake_hardware.py` docstring; `run_tests.py --real-vjoy` | The opt-in real-driver path must survive in Rust | minor | Keep the `--real-vjoy` opt-in through the Rust guard (#5) |

## Proposed test strategy

1. **Stage 0, before any program code moves (in Python):**
   - Build the test seam (#1): input injection, output capture, virtual clock and fake
     drivers, enabled only by a test flag or environment variable.
   - Move `action_interaction` (XML profile + input sequence → expected output events)
     and the journeys onto it, run out-of-process.
   - Write a protocol conformance test for the control API (#9).

   This becomes the **parity corpus**. It must pass on the Python program first.
2. **Rust side:** a `Clock` trait and driver traits with fakes (#3, #4), and the vJoy
   guard in the loader (#5). Unit tests of moved logic are written in `cargo test`, as
   each module moves, using the same fakes.
3. **"Drive the real path" for Rust:** the real path is QML → cxx-qt backend → profile
   save → reload → Run → output module → fake driver. A Rust unit test of a helper does
   not satisfy it. Every behaviour change needs a parity-corpus test (out-of-process,
   through the seam) or a Rust integration test that starts the real core. "Fails on
   the old code" during the port means: it fails against the pre-change build of
   whichever program is current.
4. **Parity during the cut-over:** run the parity corpus against both programs in CI
   (one job per program) and compare the output event sequences, which have virtual
   timestamps. A Python-only pass and a Rust failure is a port bug. The Python program
   is retired only when the corpus is green on Rust.
5. **Scripts:** user-script tests (`test_e2e_user_script.py`, 50 files that mention
   `user_script`) become tests of the PyO3 bindings, run inside the Rust host. They are
   the best "survives in Python" candidates.
6. **Harness:** keep `run_tests.py` as the runner for the Python suites. Add `cargo test`
   (and nextest, if wanted) as more parts. Port the stall watch, EXIT HANG check and leak
   checks (#6) before the first Rust module ships.
7. **Process guards** (#10, #11, #13) are updated in the first port commit.

## Not in the plan yet

- A test seam and parity corpus as stage 0, built before the port (#1, #2).
- Rust fakes, the virtual clock trait and the vJoy guard (#3-#5).
- Rust hang, stack and leak tooling (#6).
- The QML test host for cxx-qt, and the Qt version pin for the goldens (#7, #8).
- The control API wire-protocol spec and a conformance test (#9).
- Guard tests, `--changed` and lint extended to Rust (#10, #11, #13).
- A sweep of the 222 source-reading tests (#12).
- A rewrite share of ~70 %, not "about half".

## Unverified

- Why the plan says ~226k lines when this count found 274k Python lines (different
  counting method assumed).
- Bucket edges are regex-based, file-level guesses. The B1/B2 split (5 or more private
  attributes or patches) and "half of B2 can become black-box" are estimates.
- Whether PySide6 and cxx-qt can share one process for QML tests (the plan already
  marks this "probably impractical").
- Whether cxx-qt rendering would change the PNG goldens.
- No tests were run. Only one regex measurement script was run over `test/`, saved in
  the session scratchpad.
