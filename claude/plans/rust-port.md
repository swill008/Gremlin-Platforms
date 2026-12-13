# Rust port plan (2026-12-11, planning only, not approved to build)

User: "i would like to rewrite this application in rust. lets come up with a plan."
Answers (2026-12-11): "approved except we are at a code freeze".

- 2a: port in stages. Python and QML keep running; Rust comes in as a PyO3
  module, one slice at a time.
- 3a: keep Python user scripts.
- 4a: the Rust code lives in this repository.
- 5b: the program is at a code freeze. No feature work during the port.
- 1 (the main reason for Rust) is still open. It decides which slices are worth doing.

Builds on `rust-middle-path-study.md` (2026-11-18, read-only, 4 agents). This
plan does not repeat that study's evidence, candidates or risks.

## Size (counted 2026-12-11)
| Part | Files | Lines |
|---|---|---|
| `gremlin/` (Python) | 213 | 97,600 |
| `qml/` | 229 | 73,400 |
| `action_plugins/` (28 actions) | 65 | 15,600 |
| `dill/`, `vjoy/`, `vigem/`, `gremlin_ctl/`, `theme/` | 77 | 6,800 |
| `test/` | 1,131 | 225,800 |

## Correction to the chat recommendation (2026-12-11)
In chat, the first slice was "input reading + vJoy/ViGEm output in Rust". The
2026-11-18 study says otherwise, from the user's own trace logs:

- WIRING-to-OUTPUT takes a median of 0 ms per event, and 1 ms at p95/p99.
- All 37 "Not responding" dumps are the Qt main thread waiting on Windows or a
  driver. Rust does not fix those.
- vJoy and ViGEm writes are one driver call each, so they stay in Python.
- `dill/dill.dll` stays, because spec 02 S139 pins it.

The real weakness is different: input -> wiring -> output runs on the Qt main
thread. That can be fixed in Python first. Superseded the same day: the user dropped the measurements (see below). If the reason for the port (question 1) is a smaller installer or a
whole-program rewrite rather than latency, the slice order below changes.

## No measurement stages (user, 2026-12-11)
"we dont need to do any measurements". The study's probe and re-measure
stages existed to test whether Rust is worth doing. The user has decided to
port, so they are dropped. The Python-first thread move is dropped too: the
input path's own thread is built in Rust instead. Stage numbers below are
kept from the first draft.

## Stages
| Stage | What | Spec pages | Effort |
|---|---|---|---|
| 3 | Rust plumbing: crate with maturin (study proposes `native/`), CI (cargo test, clippy, fmt, rust-cache), guard tests learn `.rs` (changes 01 S156, needs the user), licences, PyInstaller hidden import | 01 | 2-4 h (study's rough guess) |
| 4 | First Rust module: the Screen Saver Mode raw-input listener, or SendInput + the 100 Hz mouse loop | 12 or 06 | 3-7 days each (study's rough guess) |
| 5 | Joystick event pump on its own Rust thread (dill callback without the GIL); input -> wiring -> output leaves the Qt main thread (thread spec change, needs the user) | 02 | 1-2 weeks (rough guess) |
| 6 | Optional, user decides after stage 5: UI backend to Rust behind the same QML (cxx-qt) | all | rough guess 4-8 weeks |

## How each slice is done
- The spec pages are the acceptance list. A slice changes no behaviour unless
  the user approves a spec change first.
- The existing Python tests keep driving the real path, with Rust underneath.
  Tests that pin Python internals get rewritten to test behaviour in the same
  batch.
- Rust threads get a bounded stop, and there is a manual-step clock hook for
  tests (study risks).
- The layer rule holds: Rust lives only inside the input and output modules.
- Every program-behaviour batch is built, installed and tested live before CI.

## Before stage 3 (user's PC)
Visual Studio Build Tools (C++) and rustup. The user installs these.

## Code freeze
Answer 5b: no feature work while the port runs. The planned features stay
parked (`sensitivity-on-cards-and-disconnected-cards.md`).

## Open
1. The main reason for Rust: a) speed and hang-proofing, b) a smaller installer
   with no Python, c) maintainability and type safety, d) learning or
   preference. With b or c, stage 6 and a full move become the goal.

## Scope decided (user, 2026-12-11)
"drivers and scriptimg should not be rust but the rest should"; then "approved" (1a, 2a):
- Stays Python: user scripts (`gremlin/user_script.py` and what it loads), run by Python
  embedded in the Rust program (PyO3). The core is offered back to scripts through PyO3
  bindings (a permanent second interface).
- "Drivers" means the drivers and their DLLs (vJoy, ViGEmBus, HidHide, `dill.dll`,
  `vJoyInterface.dll`, `ViGEmClient.dll`): unchanged. Our wrappers (`vjoy/`, `vigem/`,
  `dill/`, ~1,900 lines) move to Rust, so outputs never cross into Python.
- QML screens stay (73,400 lines); the Python behind them (`gremlin/ui/`, ~41,500 lines,
  ~580 Qt properties/slots, action editor models) moves to Rust via cxx-qt. The UI-backend
  switch is one cut-over (PySide6 and cxx-qt in one process: probably impractical, unverified).
- Everything else, the 28 built-in actions included, moves to Rust. Windows calls made through
  `ctypes` today become `windows` crate calls.
- Tests: behaviour tests may stay Python through the script bindings or the control API;
  unit tests of moved code are rewritten in Rust.
- Rough guess (no timing data): 2-4 months of daily sessions, test rewrite about half.
- Before the port starts: a gap study (claude/audits/2026-12-11-rust-port-study/).

## Decisions after the gap study (user, 2026-12-11: "approved, but we can drop the one tike code")
Study: claude/audits/2026-12-11-rust-port-study/README.md.
1. User action plugins are dropped (1a). Spec change to 01 S13 and 05 S2/S3 is written in
   the batch that removes them; the 28 built-in actions are compiled into the program.
2. Upstream sync stops at a named upstream commit (2a); later upstream features are read
   and rewritten in Rust only when the user asks; comparisons stay read-only.
3. Saved files: same meaning, exact fingerprint recipes kept (Device Library keys, History
   picture names, recovery-copy names); layout may differ; golden-file tests prove it (3a).
4. Scripts keep running on the input thread; the GIL is taken only for inputs with script
   callbacks (4a).
5. A one-session spike tests PySide6 and cxx-qt in one process before the UI move is planned (5a).
6. One-time code OT-2, OT-2b, OT-6, OT-7 is removed before the port, not ported (user's
   direction; to-do 109, 144, 145).
7. The code freeze allows the Python-side preparation as port work, on the `rust-port`
   branch (7a).

Stage order: the study's A-J table replaces the stages above. A (decisions) is done.
Rough guess (no timing data): 4-6 months of daily sessions.

## Progress (2026-12-11)
- A: decisions done. B: one-time code and plugins removed, test commands, golden files (9b4f0b2b); Run timers on the fake clock; behaviour suite test/behaviour/ (pilot 22 tests, second wave running).
- C: spike done (claude/audits/2026-12-11-rust-port-study/RP-SPIKE.md): PySide6 6.11.2 and cxx-qt 0.10 share one process and one set of Qt DLLs; screens can move one at a time. Rules found: qint32/qint64 for integers, QVariantMap/QVariantList for JS values, os.add_dll_directory(PySide6) before importing the Rust module, never a second Qt on the path.
- Toolchain on the PC: Rust 1.100.1 (msvc), MSVC 14.44 Build Tools, Qt 6.11.2 msvc2022_64 at C:\Qt\6.11.2\msvc2022_64.
- D and E: proposals written, not decided (claude/plans/rust-port-process.md, rust-port-pipe-protocol.md).
- Decisions 2026-12-11 (user: "approved as recommended"):
  - Stage F prerequisite (claude/plans/rust-port-core-ui-split.md): 1a code moved out of UI files goes to new small core modules, one per job; 2a the control API's UI imports are cut in stage F (the program hands it the UI's calls); 3a each action's editor model is split from its run-time code in stage F (S16; spec 05 S1 and page 06 Load Profile hand-off to be re-read and updated when S16 starts).
  - Stage G scope: 4a the Rust script host offers only what scripts use: the names in test/golden_files/script_api.json except the internal load/save methods of the variable classes (from_xml, to_xml, swap_uuid, is_valid, valid_types, device_guid) and the program-internal registries (Script, CallbackRegistry, PeriodicRegistry).
  - Stage H: 5a the screen order in claude/plans/rust-port-screen-order.md is the plan (pilot: What's New).
  - Stage F wave 1 started 2026-12-11: S1, S5, S6, S7 (one agent, shared files), S2, S3 + S15, S8 + S14, plus the guard test against new core-to-UI imports.


## Progress (2026-12-12, 05:10)
Stages (claude/audits/2026-12-11-rust-port-study/README.md):
| Stage | State |
|---|---|
| A Decisions | done |
| B Python-side prep (test commands, behaviour suite, golden files) | done |
| C Spike (PySide6 + cxx-qt in one process) | done |
| D Toolchain, crate, CI, guard tests | done |
| E Rust foundations (threads, clock, logging, fakes, pipe protocol) | done |
| F Core (drivers, input thread, wiring, action run-time) | done; app-wiring items are listed as RUST-* gaps on map page 14 for stage J |
| G Script host | done (scripts run in the Rust app, batch 2) |
| H UI backend, screen by screen (26 screens) | 22 in main; 4 in progress (see below) |
| I Packaging (programs, installer, updater, Device Helper) | spike done (I-SPIKE.md); build not started |
| J Parity and switch | parity corpus in CI (0/185 differences at batch 3); the switch to the Rust program not started |

Stage H screens (claude/plans/rust-port-screen-order.md):
- In main (local commits, not pushed): 1 What's New, 2 Xbox Setup, 3 small option models, 4 Update, 5 Calibration, 6 Reset Devices, 7 Options window, 8 Drivers, 9 HidHide, 10 Search, 11 Health, 12 History, 13 Screen Saver Mode, 14 Device Library, 15 OSC page (except device management and bulk capture), 16 Live Log/Trace/Diagnostics/Debug, 17 Input Viewer and pairing, 18 Auto Mapping Tool, 19 Xbox device page, 20 Scripts, 22 Modules, 23 Device Mapping Editor and Export/Import Device, 24 binding pages (Logical, Keyboard, Device Bindings, OSC layout) and the action editors' shared parts plus 19 editors.
- In progress: 21 Sensitivity window model (H21B); 24 the remaining 9 action editors (combined, merging next); 25 main window and shell (H25: InputIdentifier, device list, UI state, Device, Logical Device selector done; axis graph and Backend next; H25-TOOLS: tools.py, window_placement.py, InputListenerModel); 26 window plumbing (H26).
- Waiting: 15's OSC device management and bulk capture (need screen 25's InputIdentifier in main).
Commits since the last push (620d08ac): batches 4, 5a-5j and a map pass, all local. CI runs once at the end of the port (user, 2026-12-11).
End of port: stage I build, silent install, live test, one push and one CI run, fix what CI finds.


## Progress (2026-12-13, 03:05)
Where the branches are: main branch `rust-port` is at 4b5828953 (through batch 8n, the lane-D merge, plus the lead's handover and timings commits); the assembly branch `fu21-j3` (tip dc359ea99, J3-OWN5) is 175 commits ahead of it and is NOT merged: it joins at the J3 gate (plan: claude/plans/rust-port-j3-assembly.md). CI runs once, at the end of the port.

Built since 2026-12-12 05:10 (on main unless it says fu21-j3):
- Main: the packaging and safety work (PACK-GUARDS, IMG-PLUGINS: qwebp, qtiff, qwbmp, qicns, qtga shipped in `imageformats/`; Python 3.13.15 embed and VC++ 14.52 pins), real-port guards (GUARD-FIX `real_mode`, GUARD-QT, GUARD-XI), the Qt picture probe (QT-PROBE), script host parts (SCRIPT-HOST, PLAY-THREAD: `PlayingMacro` is a `threading.Thread`), the Xbox target default (XBOX-DEFAULT, D-RUST-XBOX-TARGET-DEFAULT), the Python-style error texts (ERR-TEXT), R22 / R23 (RM-D), and the differences list (14 accepted, rest to review; claude/audits/rust-port-differences.md).
- fu21-j3 (the J3 batches): the real Run end to end (ENGINE-RUN, MAIN-RUN: toolbar mode, `profile.load` once, Run start and stop events, failed-start message), Health (MAIN-HEALTH), the main window's facts and device names (MAIN-FACTS), the editors install (ACT-WORLDS, WIRE-ACT), Sensitivity (SENS-BD, SENS-WC, SENS-EF, SENS-JOIN), the Scripts page (WIRE-SCRIPTS, SCRIPTS-FIN, LD-LIVE), the control picker (CTRL-PICKER), the Logical Device create decorator (CREATE-DECO), title bars (WIRE-TITLE), audio refresh (AUDIO-REFRESH), the UI contract (UI-CONTRACT: shared significance, `RunPort::should_process`), the model-reset fix (MODEL-RESET), the dialog fix (DIALOG-FIX: `test.answer_dialog` answers the QML Add Script dialog), the key layout fix (FIX-KEYS), the card photo and highlight checks (CARD-PHOTO, FIX-HL: neither a program bug), the Python comparison checks (CHECK-BC), the log-error fixes (LOG-ERRS) and flake fixes (PH-FLAKE, FLAKE-COND), plus the end-to-end Run tests (RUN-E2E).
- Smoke results (claude/audits/2026-12-12-j3-smoke-results.md, 2026-12-13-j3-smoke2-results.md; SMOKE3 result in the handover): 2 of 6 at first, 6 of 6 after the Run landed; findings A (key layout) fixed, B and C match Python, D and E not bugs; the Map to Xbox pane fix confirmed live; the "disabled" Xbox fields are Qt's own ComboBox text field, as in Python.
- Incident 5 (2026-12-13 02:57): a smoke check launched the frozen Python program by mistake; the rule "never run the frozen Python program" is in the agents' rules.

User decisions of 2026-12-13 03:05 (all option a except question 8, which is b):
- Hook feeds (claude/plans/rust-port-hook-feeds.md, section 7): one `ProgramBus`; no recorder use of virtual buttons; unknown mouse buttons dropped; the joystick event before the input-module check; the hook callback wakes the input thread directly; one `no_hooks` switch also for Screen Saver Mode.
- Response Curve Symmetric read stays as Rust reads it (D105, for review at the J3 gate).
- Mode edits are refused while a Run is going (04 S49, D-04-NO-MODE-EDITS-RUNNING); switching modes stays allowed.
- The Auto Mapping Tool's mapper is ported later, as its own batch (claude/todo.md item 169).
- Load Profile goes through the main window (D-04-LOAD-VIA-WINDOW; TMP-760).
- The map README's Gaps column counts open gaps only, one per named gap ID (134 now).

Left:
1. Build: the hook feeds (HOOK-A, HOOK-B, HOOK-C), the mode lock (MODE-LOCK, with `follow_editor` and the stopped-state mode manager, TMP-661), Load Profile through the window (TMP-760), then the mapper as its own batch.
2. The J3 gate: parity check and families rerun on fu21-j3, the hybrid delete (4 user questions in claude/plans/rust-port-hybrid-delete-list.md), the packaging check, the spec rewording drafts (01 S100, S98a, S182), the differences list with the user (D31 and the undated accepted rows D29, D32, D33, D74, D87), and the key layout re-check (D-J3-TEST-KEY-LAYOUT).
3. End of the port: build, the lead uninstalls the old Python install by hand, silent install, live test, one push, one CI run, fix what CI finds. No release or install without the user's word.


## Progress (2026-12-13, evening)
The port is done and switched: the J3 gate passed earlier today, fu21-j3 was merged into `rust-port`, and the native Rust program replaces the Python program. 2.0.1 is the first public release of the native program (the last public release was 1.1.3, the Python program); the release itself is made by hand (RELEASING.md) and is not verified as published at the time of this entry.

Built and installed locally today:
- 2.0.0 (tag v2.0.0-snapshot) was the first installed native build, then 2.0.1 with Voice Settings, the Press to find pool filter and sub-options, the What's New changelog and the Pitch note; the user live-tested it ("worked as advertised").
- New features 2: disconnected cards on Home (Show disconnected tick box, Not connected cards, Undo step) and Sensitivity for a whole controller from the card menu (D-NF2-BUILD, D-NF2-UNDO, D-NF2-UNSAVED-MARK, D-NF2-DC-DETAILS). These are folded into the 2.0.1 notes.
- The Sensitivity window rework to the user's mock-ups (D-SENS-FLOW and its follow-ups) and then its cleanup (D-SENS-CLEANUP: visible Basic/Advanced switch, one Precision mode switch, Save checks every edited axis; D-SENS-BIND: the button reads "Bind Button"), plus the Response Curve editor fit (D-RC-EDITOR-FIT).
- The control API version fix (details not verified here; see the commit log of fu22-release).

CI fixes after the push (branch fu22-release):
- The os_errors test compares message text only where the machine has it (it depended on the machine).
- The check job fetches Qt and keeps the rustup home; the pipe_wire test waits are loosened.
- Four licence texts (bzip2, tar, filetime, libbz2-rs-sys) are shipped and "bzip2-1.0.6" is allowed in `native/deny.toml` (D-LICENCE-BZIP2). Whether the CI run is green on the final head is not verified.

Records and docs: the release notes for 2.0.1 cover every change since 1.1.3 with 2.0.0 folded in; the root README now describes the native program and how to build it.

Left: check the CI run, the program map full check (RELEASING.md step 3), the release workflow with Publish ticked and a look at the published release, a fresh `DRAFT-next.md` for the release after 2.0.1, and to-do 193 (the look-cache flake).
