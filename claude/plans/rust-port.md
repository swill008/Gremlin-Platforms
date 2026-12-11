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
| `action_plugins/` (29 actions) | 65 | 15,600 |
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
thread. That can be fixed in Python first. So the first slice is measurement,
not Rust. If the reason for the port (question 1) is a smaller installer or a
whole-program rewrite rather than latency, the slice order below changes.

## Stages
| Stage | What | Spec pages | Effort |
|---|---|---|---|
| 0 | Probes: callback-to-vJoy latency in ns, CPU/GIL share at 4 sticks x 1 kHz, binding delay while the UI is busy. Read-only logging. | none (no behaviour change) | no timing data; ~1 batch |
| 1 | Move input -> wiring -> output off the Qt main thread, in Python | 06, 02 (thread spec change, needs the user) | no timing data; several batches |
| 2 | Re-measure. Stop here if latency is fine. | none | 1 batch |
| 3 | Rust plumbing: crate with maturin (study proposes `native/`), CI (cargo test, clippy, fmt, rust-cache), guard tests learn `.rs` (changes 01 S156, needs the user), licences, PyInstaller hidden import | 01 | 2-4 h (study's rough guess) |
| 4 | First Rust module: the Screen Saver Mode raw-input listener, or SendInput + the 100 Hz mouse loop | 12 or 06 | 3-7 days each (study's rough guess) |
| 5 | Joystick event pump (dill callback without the GIL), only if stage 2 shows the GIL matters | 02 | 1-2 weeks (rough guess) |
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

## Before stage 0 (user's PC)
Visual Studio Build Tools (C++) and rustup. The user installs these, and only
at stage 3. Stages 0-2 need no Rust.

## Code freeze
Answer 5b: no feature work while the port runs. The planned features stay
parked (`sensitivity-on-cards-and-disconnected-cards.md`).

## Open
1. The main reason for Rust: a) speed and hang-proofing, b) a smaller installer
   with no Python, c) maintainability and type safety, d) learning or
   preference. With b or c, stage 6 and a full move become the goal. With a,
   stages 0-2 may end the port.
2. Whether the code freeze also blocks stages 0-2 (Python changes that are
   not features). Recommended: no, they are port work.
