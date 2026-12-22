# Upstream memory work (P-UP study, 2026-12-22)

Read-only study. Refs checked: upstream/develop (HEAD c479d342c) and upstream/r13. Start 03:58, end see report.

## Search results

- `git log upstream/develop --grep=memory -i` gives 9fb7147b3, 66bb24777, 02a280e80, 9602a510c, 460f69d03 (2022, old).
- `--grep=leak -i` gives d3f55d9b9 and 02a280e80.
- `--grep=profil -i` gives many profile-feature commits. Only 9602a510c and 2877b2e40-era items touch memory; the rest are unrelated.
- `--grep=tracemalloc` gives nothing.
- `git grep` for `tracemalloc|memory_info|psutil|gc.collect|QV4_MM`:
  - upstream/develop: only `gremlin/ui/backend.py:573` (`QtCore.QTimer.singleShot(0, gc.collect)`, a later-added call, see 9fb7147b3) and `poetry.lock:376` (psutil as a test hook dependency only, not used by the program).
  - upstream/r13: no hits.
- Conclusion: upstream has no memory diagnostics or tracing tool. It has only leak workarounds and cleanup. Nothing to compare to our trace tool directly.
- upstream/r13 does not contain 02a280e80 or 9602a510c (checked with merge-base --is-ancestor). The memory fixes are develop-only (Oct 2026).

## Commits

| Commit | Date | What it does | Files (checked) | Compares to our option |
|---|---|---|---|---|
| 02a280e80 "Work around PySide6 memory leak" | 2026-10-24 | Works around PYSIDE-1407: PySide6 never frees Python objects that QML instantiates. Adds `gremlin/ui/model_factory.py` (new). Python objects are created in Python through a factory slot that sets the QObject parent, so they are deleted with the parent. Removes `Backend.windowGeometry` slot. 27 files, +409/-223 (mostly QML). | `gremlin/ui/backend.py`, `gremlin/ui/model_factory.py`, Kobold QML views (`style/qml/Kobold/Views/*.qml`) | This is the biggest candidate for the "ten-fold" memory cause if QML-created Python objects are leaking. Relevant to the Qt 6 question: this is a PySide6 bug, so a Qt 6 upgrade (PySide6 version) may or may not carry it. Unverified: whether our tree uses the same QML-created Python objects. |
| 9602a510c "Memory related management improvements" | 2026-10-24 | Keeps one `ScriptListModel` for the backend lifetime (constant property) instead of building a new one on each `scriptListModel` read. Fixes `sys.path` growth on profile load (`sys.path = list(set(sys.path))` replaced with a normalised, membership-checked insert). Adds `gremlin/util.py:join_thread` (join unless current thread). 16 files, +170/-26. | `gremlin/ui/backend.py`, `gremlin/ui/profile.py`, `gremlin/ui/script.py`, `gremlin/user_script.py`, `gremlin/util.py`, `ScriptManager.qml` | Profile-load leak. Compares to our "profile load" trace points: this is a per-profile-load object leak, not a renderer cost. |
| 66bb24777 "Selection model memory handling" | 2026-10-25 | Reuses selection models (`gremlin/ui/profile.py` +38), and action plugins (`dual_axis_deadzone`, `merge_axis`, `reference`) changed to reuse them. Adds `test/unit/test_selection_model_reuse.py` (+113). 5 files, +184/-10. | `gremlin/ui/profile.py`, three action plugin `__init__.py` files, test | Per-window/per-model object count. Compares to our "per window" trace: count of live selection models. |
| 9fb7147b3 "Reduce memory usage spikes and gc" | 2026-10-26 | Adds `gc.collect()` after profile change (`backend.py`, after `profileChanged.emit()`, roughly line 539 in that commit). Adds `Controls/ObjectLoader.qml` (+42) to load QML items lazily. Rewrites `InputItemBinding.qml` (-43 net). 6 files, +74/-43. | `gremlin/ui/backend.py`, `style/qml/Kobold/Controls/ObjectLoader.qml`, `InputItemBinding.qml`, `ActionNode.qml`, `ResponseCurveAction.qml` | Spike reduction. Compares to a "spike" option (explicit collect vs lazy load). A forced `gc.collect()` is a cheap test: it shows whether memory is cyclic garbage, not live objects. Later moved to `QTimer.singleShot(0, gc.collect)` (backend.py:573 on develop). |
| d3f55d9b9 "Avoid repeatedly calling leaky vjoy functions" | 2026-10-26 | Verifies vJoy driver version once per process (`VJoy._driver_verified` class flag) instead of on every `VJoy()`. 1 file, +16/-11. | `vjoy/vjoy.py` | Not a memory-growth fix as such. It removes repeated driver calls that leak in the vJoy DLL. Must not be used as a test pattern: vJoy is protected here (the blue-screen rule). Do not touch vJoy for this study. |
| 460f69d03 "Memory management of dynamically created widgets" | 2022-07-14 | Old QML object lifetime fix in `qml/ActionNode.qml`, `DeviceInputList.qml`, `Main.qml`. Predates the Kobold UI, so probably not applicable. | 3 QML files | Historical only (unverified applicability to the current QML tree). |

## What upstream does NOT have (checked)

- No tracemalloc, no memory_info or psutil use in program code, no per-window memory counter, no software-drawing or renderer toggle in the develop/r13 grep (the renderer toggle was not searched by name; unverified).
- No Qt 6 switch commit in these refs (the Qt 6 question is not answered by this study; unverified).

## Options compared

- Option A, CPU software drawing on/off: no upstream commit found (unverified; not searched by name).
- Option B, Qt 6: upstream develop uses PySide6 with the PYSIDE-1407 workaround above. A Qt 6 change does not remove the workaround because it is a PySide6 issue (unverified whether PySide6 fixed PYSIDE-1407 in a later release).
- Option C, memory trace tool: upstream has none. Our tool would be new relative to upstream.

## Notes

- The rule of running shell output through tools/agent_log.py P-UP was not applied to these git reads. Report only.
- No files were changed except this one. No commits, builds or program starts.
