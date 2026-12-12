# Rust port gap study (2026-12-11, read-only)

User: "do another study to make sure we havent missed somthing before we begin thr port.
come back to me with a report." Ten read-only agents, 09:52-09:57 (shell clock). Nothing
was built or run. Plan under study: `claude/plans/rust-port.md` ("Scope decided").

| Report | Area |
|---|---|
| `RP-CORE.md` | Runtime core: threads, Qt signals and timers, clock, global state |
| `RP-UIBRIDGE.md` | How QML reaches Python today; what cxx-qt can and can't do |
| `RP-SCRIPTS.md` | User scripts: the API surface, embedded Python, binding list |
| `RP-ACTIONS.md` | The 29 actions: registration, editor models, per-action table |
| `RP-WINAPI.md` | Every Windows call and its Rust equivalent |
| `RP-DEPS.md` | Python libraries and Qt modules, and their Rust equivalents |
| `RP-DATA.md` | Every saved file format and what must match |
| `RP-BUILD.md` | Packaging, installer, CI and tools |
| `RP-TESTS.md` | The test suite: what survives, and a test strategy |
| `RP-PROCESS.md` | Change control, docs, licences, upstream |
| `LIVE-CHECK.md` | Live checks on the real PC with no button press (D-RUST-LIVE-SELF): real dill/vJoy/ViGEm DLLs, HidHide hide/unhide, Device Helper elevated, Screen Saver Mode Windows layer, qt.conf; findings and what still needs a press |
| `I-SPIKE.md` | Stage I packaging spike: embedded Python `._pth` answer, stdlib allow-list, sizes, start time, Qt deploy, `tools/package_native.py` draft |

## Verdict
Nothing makes the port impossible. But the plan as written was missing three decisions
that block it, about ten major pieces of work, and its size was too small.

## Blockers (need the user before stage 3)
1. **User action plugins.** The spec keeps Python action plugins loaded from the user's
   plugin folder and registered as QML types at run time (01 S13, 05 S2/S3, 04 Q7;
   `gremlin/plugin_manager.py:156-225`). Five agents flagged this. Without PySide6 they
   can't load, and cxx-qt registers QML types only at build time.
2. **Upstream sync.** Every upstream sync so far has been Python into Python. After the
   port, upstream changes can only be read and rewritten in Rust (RP-PROCESS).
3. **Test seam.** The control API can't send input, read outputs or step time, and the
   behaviour suites (`test/action_interaction`, `test/journeys`) run inside the Python
   program. Without a test-only interface built first in Python, no behaviour test can
   prove the Rust program matches (RP-TESTS).

## Major (the plan must add these)
1. **Stage 5 had the wrong premise.** Input, wiring and output already have their own
   thread (06 S100-S105, built 2026-11-19, `code_runner.adopt_runtime_objects`). Stage 5
   becomes "rebuild S100-S105 in Rust", with no spec change (RP-CORE).
2. **Qt is the core's message system.** There are 167 signals outside `gremlin/ui/`, and
   the code relies on Qt's queued-vs-direct delivery; Map to Logical Device depends on it.
   The Run's timers use real time and ignore the fake clock. Rust needs one event loop per
   thread (commands, events, timers) on one steppable clock, plus a Qt bridge to the
   window (RP-CORE).
3. **The UI bridge is bigger than planned.** It has about 751 properties, 921 slots and
   423 signals, not about 580, many of them typed as Python list, dict or object. About a
   dozen Qt classes have no cxx-qt binding and need a hand-written C++ layer: QJSValue,
   ModelFactory (116 QML calls, a PySide6 leak workaround, better removed), the live QML
   item access used by the control API window tools, QtCharts, PDF, text-to-speech,
   Widgets and the tray event filter. There are 8 QML module names used by 111 QML files.
   Whether PySide6 and cxx-qt can share one process is unverified; a one-session spike
   settles it, and if it works the screens can move one at a time (RP-UIBRIDGE).
4. **Scripts: less stays Python than planned.** `user_script.py` (2,021 lines) imports
   about 20 core modules and uses PySide6, so it is port work. Only the scripts and their
   interface stay Python. Script variables (11 types) become Rust classes. A `gremlin`
   package must exist inside the embedded Python. The GIL is taken only for scripted
   inputs. Python must be shipped isolated, and Python logs must be bridged into the Rust
   logs. There is no sandbox; that should be recorded in the spec (RP-SCRIPTS).
5. **Saved-file compatibility policy.** Profiles are written by `minidom.toprettyxml`,
   numbers in Python's `str()` forms (`True`, `1e-05`, `inf`), and JSON files each with
   their own settings. Hash recipes must match exactly: Device Library keys (or devices
   duplicate), recovery-copy names and History picture names. Paths need a rule
   (`\\?\` prefixes). Unknown actions are kept as raw XML. Golden-file tests are needed
   (RP-DATA, RP-DEPS).
6. **Pipe protocols.** The control API, the Device Helper and `gremlin_ctl` use Python's
   `multiprocessing.connection` (key handshake; the helper also uses pickle). Every peer
   needs a new, language-neutral protocol (RP-DEPS, RP-WINAPI, RP-TESTS).
7. **Build and packaging.** No Qt SDK, Rust or MSVC compiler is on this PC. PyInstaller
   goes, along with the four programs it builds (main, Device Helper as administrator,
   Input Tester, gremlin-ctl). There are 331 `sys.frozen`/`sys.executable` uses, and CI
   time grows. Stage 3's "2-4 h" is invalid (RP-BUILD).
8. **Tests.** `test/` is about 274k lines (not 226k). About 70% must be rewritten, not
   half. Rust needs its own fakes (hardware, clock, a vJoy guard in its DLL loader). The
   hang and leak checks see only Python threads. 222 test files read `.py` source text
   (RP-TESTS, RP-CORE).
9. **Windows integration.** The dill.dll callback thread and struct layout need a layout
   test and an enqueue-only rule. Today the GIL makes several callback paths safe by
   accident, so Rust needs an explicit threading contract. Keys must stay on a separate
   sender thread (keybd_event failed on the input thread live). Hook callbacks must stay
   fast. Rust needs a panic hook and minidumps in place of Python stack dumps (RP-WINAPI).
10. **Process.** Guard tests, `Spec:` lines, map sections 2-4 and 11 and test tags are
    Python-only. AGENTS.md needs Rust standards. `gremlin.threads` and `gremlin.clock`
    need Rust equivalents first. Every map page's file lists go stale (RP-PROCESS).

## Minor
- One-time code OT-2, OT-2b, OT-6 and OT-7 is still open; decide before porting it.
- Crate licences: add cargo-deny or cargo-about. GPL-3.0 and Qt under GPLv3 are fine.
- `feature/profile-sharing` can't be merged as-is after the port.
- Help barely changes (only the scripts topic mentions Python, and that stays true).
- `difflib` has no exact Rust match; there is one regex with lookaround.
- The 95 rig-editor screenshot goldens may all change under a different Qt build (unverified).
- `run_command` (QProcess), `play_sound` (miniaudio) and `text_to_speech` need named crates.

## Revised stage order (proposal for the user)
| Stage | What |
|---|---|
| A | Decisions: blockers 1-2, saved-file policy, scripts' thread, one-time code |
| B | Python-side prep (port work, not features): test-only interface and control API test commands; behaviour suites moved onto it; golden-file corpus of saved files |
| C | Spike: PySide6 + cxx-qt in one process (one session) |
| D | Toolchain (the user installs Qt SDK, Rust, MSVC), crate, CI, guard tests, map structure, Rust standards in AGENTS.md |
| E | Rust foundations: threads, clock, event loop, logging, panic and minidump handling, fakes, new pipe protocol |
| F | Core: driver wrappers, input thread (S100-S105), wiring, action run-time logic |
| G | Script host: embedded Python, bindings, `gremlin` package |
| H | UI backend (cxx-qt plus the C++ layer), cut-over or screen by screen per C |
| I | Packaging: programs, installer, updater, Device Helper |
| J | Parity: both programs pass the same behaviour suite in CI, then switch |

Size: the earlier rough guess of 2-4 months is low. With tests at about 70% and the C++
layer, a rough guess is 4-6 months of daily sessions (no timing data for a port).
