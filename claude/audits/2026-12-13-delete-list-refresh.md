# J3 delete list refresh (GATE-DELETE, 2026-12-13)

Read-only study of `claude/plans/rust-port-hybrid-delete-list.md` against branch fu21-b2 (2528e722d), read with
`git show fu21-b2:<path>` and `git grep ... fu21-b2 -- <folder>`. No build, no cargo, no Python was run. Nothing was
deleted. Started 06:17, finished 06:20. Facts marked "unverified" were not checked in code.

## Short answer

- The list's biggest claim, FLAG 1 (eight Qt models built only with `pyext`), is stale: all eight, and the tray and the
  Sensitivity model, now build with `qt_base`. Only `window_plumbing_python.rs` and `window_plumbing.cpp` are still `pyext`.
- Tracker today: 66 open, 48 removed, 2 kept (counted from the row table in
  `claude/plans/rust-port-temporary-code.md`; its own summary table is stale, as the list already said).
- Question 2 of the list is answered by the code. Question 1 is half answered by user decision D-RUST-J-PY-SOURCES
  (stage J question 7, option a, decided 2026-12-12). Questions 3 and 4 remain.
- The list misses three hybrid-only Rust files that carry no TMP marker, and a few other items (section 3).

## 1. Flag by flag

| Flag | Status today | Evidence on fu21-b2 |
|---|---|---|
| 1. `pyext`-gated Qt models | Changed, mostly done. Not a J3 work list any more. | `native/crates/ui/build.rs`: `QT_FILES` (qt_base) holds `control_layout_model.rs`, `hardware_layout_model.rs`, `osc_layout_model.rs`, `keyboard_layout_model.rs`, `logical_layout_model.rs`, `device_pack_model.rs`, `sensitivity_model.rs`, `input_listener_model.rs`, `system_tray.rs`; `QT_CPP` holds `binding_pages.cpp`, `keyboard_layout_model.cpp`, `logical_layout_model.cpp`, `sensitivity_live.cpp`, `input_listener_model.cpp`, `system_tray.cpp`, `leave_text.cpp`. `PYEXT_FILES` (build.rs:178-187) is now only `src/window_plumbing_python.rs`; `PYEXT_CPP` (build.rs:190-200) only `src/window_plumbing.cpp`. `native/crates/app/Cargo.toml` feature `qt` enables `gremlin_ui/qt_base` (unchanged), which now carries the models. This matches the off-screen checks. |
| 1 (remainder) | Still needed: one Qt half. | `window_plumbing.cpp` and `include/gremlin_ui_window_plumbing.h` are `pyext` only; `app/src/tray_host.rs:325` (TMP-400) says the hidden window's memory release is missing in the Rust program ("window plumbing's MemoryRelease is pyext only"). Which other functions in `window_plumbing.cpp` the Rust program lacks was not checked (unverified). The Rust program's window tools use `ui_shim/src/window_tools.cpp` through `window_plumbing::tools` (`app/src/shell/window_calls.rs:6,24`). |
| 2. `python_exception` (TMP-23) | Changed: more callers, not fewer. Still needed. | Defined `ui/src/facade.rs:43`. Callers in code the Rust program keeps: `backends/option.rs:236`, `backends/options_window.rs:167`, `backends/scripts.rs:147`, and also `backends/live_log.rs:291,312`, `backends/hardware_host.rs:544`, `app/src/shell/ctl_calls.rs:30,129` (the control API error text, in the `app` crate). Hybrid-only users: `facade/config.rs:35,43` (TMP-33). `facade.rs` itself is not behind `pyext`; its doc comment says "the `pyext` side builds the exception from this name". So deletion means rewriting 6 Rust-program call sites (7 lines) and the goldens that pin the prefix text (unverified which). |
| 3. TMP-25 / TMP-92 | Changed: TMP-92 removed, TMP-25 narrowed to one function. | `NoListen` is gone from `app/` (git grep finds only `ssm.rs` `NoListener`, an unrelated type). The tracker marks TMP-92 `removed`. In `input_listener_model.rs` the `FACTORY`, `set_factory` and `relay` the list names are gone; the TMP-25 marker is now on `new_address()` at line 173 only (the hybrid makes models by address). `input_listener_python.rs` (170 lines) is the Python relay and is `pyext`. |
| 4. TMP-26 / TMP-39 | TMP-26 done (removed). TMP-39 still open. | TMP-26 row: removed. TMP-39 markers remain at `app/src/runtime/devices.rs:35,42,243,269,298` and `runtime/mod.rs:634` (`allow(dead_code)` until the Device Information screen reads the lists); tracker status open. |
| 5. Golden generators import the hybrid | Still needed; count changed. | `test/golden_files/make_*.py`: 34 files (list said 30), for example `make_calibration_expected.py:41` `from gremlin.ui import rust_install`. Decision D-RUST-J-PY-SOURCES (stage J "Decisions" 7, all option a; `claude/program-map/01-app-shell.md:908`; handover `rust-port-handover-2026-12-12-b.md:9`) says a frozen copy under `reference/python/` keeps them working. `reference/` does not exist on fu21-b2 (git ls-tree). What the frozen copy must contain (does it include `rust_install.py`, `rust_ui.py`?) is still not decided: see question 1 below. |
| 6. Shared test infrastructure imports the hybrid | Still needed. | Still importing `rust_ui`/`rust_install`/`gremlin_ui`: `test/conftest.py`, `test/inert_drivers.py`, `test/journeys/_harness.py`, `test/fake_tray.py`; `test/unit/conftest.py` is among the 94 unit files below. |
| 7. Parity corpus needs the Python program | Still needed. | `.github/workflows/ci.yml`: `poetry sync` line 96, "Build the Rust UI module (gremlin/gremlin_ui.pyd)" lines 122-123 (`tools/build_ui.py`), `import pytest, PySide6` line 147; parity corpus step after (unverified line). The `rust` job still passes `--features gremlin_ui/qt` at lines 268 and 280 (clippy and test), so the feature name matters when `qt` stops meaning `pyext`. `claude/plans/rust-port-packaging-check.md` items 28, 29, 31 record the same (missing / done with a hole / missing). |
| 8. `py_value.rs`, `PyError` are permanent | Unchanged, still correct. | `ui/src/py_value.rs` exists. Not re-verified who uses it beyond the file existing. |
| 9. QML for Python-registered types | Not checked (unverified). | The coverage map `claude/audits/rust-port-coverage-map.md` and `rust-port-j3-assembly.md` are the places to read. |

### TMP rows

Counted from the tracker table on fu21-b2: 116 rows with status: 66 open, 48 removed, 2 kept (TMP-31, 32).
Open rows (66, by ref): TMP-1 to 16, 21 to 25, 27 to 30, 33 to 52, 54, 55, 57 to 61, 63, 80, 83, 90, 93, 95, 311, 312, 316,
319, 400, 481, 651, 922.

Newly `removed` since the list was written (the list itself still shows these as open or as flags):

| Rows | What closed |
|---|---|
| TMP-17, 18, 19, 20 | The four binding pages' Python adapters: replaced by `layout_pages.rs` (WIRE-PAGES). Their `*_python.rs` files are gone from the tree. The list's section B rows for them are obsolete. |
| TMP-26 | `PyLayoutProfile` in the layout models. |
| TMP-81, 82 | Window calls "not built" and the normal-mode runtime stand-ins. |
| TMP-92, 94, 96, 97, 98 | `NoListen`, `NoTesterLink`, the open-profile and History stand-ins. |
| TMP-310, 313, 314, 315, 317, 318 | Library and viewer wiring stand-ins. |
| TMP-140, 240, 258, 300, 340, 390, 401, 460, 480, 500, 550, 660 to 663, 670, 671, 740, 760, 810, 921, 923, 930, 970 | Other `allow(dead_code)` and loud stand-ins that the program wiring replaced (J3-WIRE, J3-OWN6). The list does not name most of these (they were added to the tracker after it). |

Rows still open that the list does not mention: TMP-83 (the main window's loud ports, `main_window.rs:36`), TMP-319 (the
cards' world stand-ins, `modules_world.rs:209,245`), TMP-400 (`tray_host.rs:325`), TMP-481 (`editor_worlds.rs:107,117`),
TMP-651 (two `dead_code` allows in `python.rs:145,4514`, hybrid only), TMP-316 (`layout_world.rs:35`), TMP-922
(`program_bus.rs:153`). All but TMP-651 are "wire the real owner" work, not deletions (section E of the list).

File sizes today (`git show | wc -l`): `rust_install.py` 12316, `joystick_gremlin.py` 1574, `gremlin_ui.pyi` 1366,
`rust_ui.py` 91 (unchanged); `python.rs` 5798 (list: 5787); `window_plumbing_python.rs` 745 and `system_tray_python.rs` 348
(list: 1155 and 1095, so those two files shrank).

### The "129 file" searches, rerun on fu21-b2

Search: `rust_ui|rust_install|import gremlin_ui|gremlin\.gremlin_ui`.

| Search | List said | Today |
|---|---|---|
| `test/` all matches | not stated | 184 files (183 `.py` and `test/test_times.json`) |
| minus `test/rust_*.py` (30 files in the tree), `test/unit/test_*rust*.py` (30 in the tree), `test_install_connects_once.py` | 129 | 132 Python files (the rest is `test_times.json`, `golden_files/README.md`, `shell_expected.json`) |
| of those: `test/golden_files/make_*.py` | 30 | 34 |
| of those: `test/unit/` (includes `conftest.py`) | 95 | 94 |
| of those: root helpers | 4 (`test/conftest.py`, `inert_drivers.py`, `fake_tray.py`, journeys harness) | 4, the same four |
| `gremlin/` | 40 | 41 |
| `action_plugins/` | 2 | 2 |
| files importing PySide6: `gremlin/`, `action_plugins/`, `tools/` | 73, 28, 7 | 74, 28, 8 |
| `test/` importing PySide6 (not in the list) | not stated | 606 files (not the same as the hybrid-import list; only a size for the dependency removal) |

Note: `test/fake_tray.py` is counted both under TMP-29 and in the 132; the list did the same.

## 2. The four questions, restated

Upstream comparison: upstream JoystickGremlin has no Rust port, so there is nothing upstream to compare for any of these.
Efforts come from `claude/timings.md` rules of thumb: "Agent fix / feature / docs" 3-8 min per agent, "Review /
read-only study" 5-10 min. The stage J plan already quotes "agent docs/refactor 5-10 min" for the copy step.

**Dropped: list question 2 (which of the eight `pyext` models are built as Rust backends before J3).** Today's facts answer it.
`build.rs` builds all eight, plus the tray and the Sensitivity model, with `qt_base` over Rust backends (section 1, flag 1). The
only `pyext` Qt part left is `window_plumbing.cpp` with `window_plumbing_python.rs`, and its missing piece (memory release,
TMP-400) is already a tracker row. No decision is needed from the user.

**1. What does the frozen `reference/python/` copy contain?**

The user decided on 2026-12-12 (stage J question 7, option a) that the Python sources leave the program and a frozen
copy under `reference/python/` keeps the 34 golden generators working until the user says to remove it. That copy does not exist
yet. The open detail: the generators import `gremlin.ui.rust_install` (for example `make_calibration_expected.py:41`),
which is itself a hybrid file listed for deletion (TMP-1), plus `rust_ui.py`, `signal.py` and the facades. Four shared
test files (`conftest.py`, `inert_drivers.py`, `_harness.py`, `fake_tray.py`) import the hybrid too.

- a) Recommended: the frozen copy holds only what the generators and the frozen tests import (`rust_install.py` and the
  modules it needs), and the 94 hybrid unit tests and the TMP-29/30 test groups are deleted at J3 rather than kept.
  Effort: 5-10 min (timings.md: agent docs/refactor, per the stage J plan); the import closure check is part of it.
- b) The generators are re-pointed at the frozen `testdata/frozen_*.py` copies (TMP-31), so `rust_install.py` is not
  kept. Effort: no timing data for 34 generators; rough guess 30-60 min, and some goldens may change.
- c) The whole `gremlin/` tree is copied (everything, hybrid files included). Effort: 3-8 min (timings.md: agent fix);
  larger reference tree, and the guard tests must be told it is not program code.

**2. Which stand-alone Python items go with the hybrid?** (This is the list's question 3, narrowed.)

`gremlin_device_helper.py`, `input_tester.py` and `tools/build_input_tester.py`: their Rust replacements are `done`
(`claude/plans/rust-port-packaging-check.md` items 3 and 5: `gremlin_device_helper` and `gremlin_input_tester` binaries).
`gremlin_ctl/` (4 files) has the Rust crate `native/crates/ctl`. None of the four Python items is on the tracker, and
stage J lists `input_tester.py` for retirement only (stage-j.md:162).

- a) Recommended: all four go with the Python sources at J3 (the Rust crates replace them), and the frozen copy keeps
  them only if question 1 says a). Effort: 3-8 min (timings.md: agent fix), plus map updates.
- b) Keep `gremlin_ctl/` as a reference (the spec's gremlin-ctl source) and delete the other three. Effort: 3-8 min.
- c) Keep all four, unused, until the user says. Effort: none; guard tests keep them as program code.

**3. Which Python dependencies leave `pyproject.toml` at J3?** (The list's question 4.)

Python packages in `pyproject.toml`: PySide6, PyInstaller, pytest-qt, pywin32, miniaudio, python-osc, zeroconf,
jsonschema; `poetry.lock`. PySide6 and PyInstaller go with the shell. The rest are needed only if something still
runs Python: the parity corpus (ci.yml `check` job, flag 7), the golden generators (question 1), and the Python tests that
remain. 134 Python files outside `test/rust_*` still import the hybrid, and 606 `test/` files import PySide6 (hybrid and
non-hybrid), so the answer depends on question 1. I recommend deciding it after question 1.

- a) Recommended: after question 1, remove PySide6, PyInstaller and pytest-qt with the shell; keep the rest while the
  frozen reference copy and the parity corpus need them; re-check at the next release. Effort: 3-8 min plus a CI run
  (timings.md: agent fix; CI time from the table).
- b) Remove every Program-only package at J3 and let the reference copy run only where its own imports allow. Effort:
  3-8 min; goldens cannot be regenerated if the copy needs `pywin32` or `miniaudio`.
- c) Leave `pyproject.toml` untouched until the first Rust release. Effort: none; the lock check in CI keeps running.

**4. (New) Does the J3 gate's `pyext` removal happen as a rename?**

`qt = [qt_base, pyext]` in `native/crates/ui/Cargo.toml`, and `ci.yml` lines 268 and 280 pass `--features gremlin_ui/qt`.
Once `pyext` is deleted `qt` would equal `qt_base`. This is a small detail the list noted only in section D.

- a) Recommended: delete `pyext` and `qt` from `gremlin_ui`, and change the two CI lines to `gremlin_ui/qt_base`.
  Effort: 3-8 min (timings.md: agent fix).
- b) Keep the name `qt` as an alias of `qt_base`. Effort: 3-8 min; one more name to explain.
- c) Rename `qt_base` to `qt` everywhere. Effort: no timing data; rough guess 15 min (touches `app/Cargo.toml`, `build.rs`,
  `lib.rs`, the shim and CI).

## 3. What the list misses

1. `native/crates/ui/src/backend_python.rs` (401 lines), `device_models_python.rs` (352) and `input_identifier_python.rs`
   (194): hybrid-only (pyext, `lib.rs:306,314,318`), PyO3 adapters of the main window's models. They carry no `TEMP (TMP-n)`
   marker and are in no tracker row (git grep on `claude/plans/rust-port-temporary-code.md` finds none of the three names).
   The guard test checks markers and rows, so it cannot catch them. The list's TMP-41 to 46 name the Python sides only.
   Suggest rows added by the lead, and the files added to TMP-8's family.
2. `native/crates/ui/src/input_listener_python.rs` (170): covered by TMP-25's marker, but TMP-25's own file column names
   only `input_listener_model.rs`; the file is not in section B of the list. Add it.
3. `window_plumbing.cpp` and `include/gremlin_ui_window_plumbing.h` (and `gremlin_ui_window_trace.h`, which the cpp includes;
   unverified whether that header is also pyext only): the Qt half of TMP-16. The list's flag 1 says it moves to `qt_base`;
   today it is still `pyext` (`build.rs:199`), and TMP-400 depends on it.
4. `native/crates/ui/src/lib.rs` header comment (lines 7-10) and the `qt_base` comment in `Cargo.toml` still say "every Qt
   model is behind `pyext`" and "holds no QML type"; both are false now and go in the same batch that removes `pyext`.
5. `facade/` gates: `facade.rs` has 12 `#[cfg(feature = "pyext")]` lines, `lib.rs` 15, `py_log.rs` 2, `input_listener_model.rs` 1,
   `build.rs` 4 (git grep counts, `fu21-b2`). The list's TMP-27 names the files; the count is the gate checklist.
6. `rust/spike` (a top-level folder): not on the list or the tracker; unverified what it holds, check before J3.
7. `release-notes/` and `claude/program-map/*` pages that name the hybrid files: the map guard needs the same batch to
   update them (the list says this in section D).
8. 34 `test/golden_files/make_*.py` and the `test/golden_files/README.md` and `shell_expected.json` files that name
   `rust_install` in text: they follow question 1's answer.
9. `.github/workflows/pylint.yml` runs `poetry install` and `poetry-version: "latest"` (lines 11-27): not on the list; it
   goes or changes with the Python sources.

Nothing else new was found at the level of "a hybrid-only file added today". Not checked (unverified): whether any QML
file imports a module that has no Rust registration (flag 9), and the contents of `rust/spike`.
