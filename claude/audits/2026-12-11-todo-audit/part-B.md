# To-do audit 2026-12-11, part B (claude/todo.md lines 134-278, items 24-49 plus 159 and 160)

Agent TODO-B. Every verdict below was checked against the code and git history on 2026-12-11 (branch Gremlin-Platforms, HEAD e9cbcb99).

### 24 — Fixed qWait calls in the off-screen smoke scripts
Verdict: DONE
Proof: `test/qt_wait.py` exists (the `wait_until` helper from batch N, QWAIT). Batch O (WAIT-1..4, 2026-10-12) replaced 236 more named waits and kept the rest on purpose, counted by reason. Today `grep -c "qWait("` finds 607 calls in 140 test files (374 in `*smoke*.py`, e.g. `test/unit/print_export_window_smoke.py` 19, `test/unit/usability_smoke.py` 8); these are the deliberately kept settles, must-not-happen checks and timers. The item's own rule was "fix as those areas are touched", so nothing open remains to track.

### 25 — Calibration axis graph used time.time()
Verdict: DONE
Proof: `gremlin/ui/device.py:863` `now = clock.monotonic()` (also :646, :665); no `time.time` left in the file. Changed in e414d0b3 "Audit fixes F1-F4 ...".

### 26 — BM41, a bigger page for the Device Mapping Editor
Verdict: STALE
Proof: e84790ac (2026-10-12) changed the line to "DONE (user 2026-10-12)" with no code change; the page is still the old size: `qml/VkbRigEditor.qml:171` `readonly property real worldPageW: 32000` and `gremlin/ui/hardware_profile.py:40` `PAGE_SIZE = {"page": 32000, "pageW": 32000, "pageH": 18000, "photoWell": 0.75}`. So the user dropped it rather than it being built. Note for the lead: the map still calls it planned (`claude/program-map/07-device-mapping-editor.md:572` "**BM41** (planned) ...", and S68 at :342 "[tracker: BM41 plans to change it]"); the map pages need the same closure.

### 27 — GL-270 read the page size back on load
Verdict: STALE
Proof: The item says the read-on-load part "waits for BM41", and BM41 was closed by the user (item 26). The "one page size" half is in: `gremlin/ui/module_model.py:3138-3139` `for key in ("pageW", "pageH", "photoWell"): doc.setdefault(key, PAGE_SIZE[key])`. Nothing reads the stored size back (QML uses the constant, `qml/RigGrid.qml:34` `var pageW = ed.worldPageW`), which only matters if the page size ever changes. Map question 07 Q14 (`07-device-mapping-editor.md:467`) is still open on the map and ties this to BM41.

### 28 — GL-274 picture library "Remove unused"
Verdict: STALE
Proof: Already CLOSED 2026-10-11 (D-03-DEVICE-FOLDERS removed the shared picture library). Grep for `remove unused|removeUnused` in `gremlin/` and `qml/` finds nothing; no picture-library module remains.

### 29 — GL-186 new draw shapes: Plus, Radial ring, Named Card
Verdict: USER
Proof: Not built: `qml/rig_menu.js:500` `var _SHAPES = ["rect", "roundrect", "ellipse", "triangle", "diamond", "arrow", "arrow2"]`. The map lists them as planned: `07-device-mapping-editor.md:573-575` SH1-SH3 "(planned)". (The "plus/radial" names in `qml/rig_groups.js` are five-way group formats, not draw shapes; `rig_menu.js:469` says Named card is no longer offered as a format.)
New item:
29. PLANNED (checked 2026-12-11) **GL-186** New draw shapes for the Device Mapping Editor: Plus, Radial ring and Named Card.
    They are not in the Draw shape list today (`qml/rig_menu.js` `_SHAPES`); the map describes them as SH1-SH3 on page 07.
    Kept: a planned feature waiting for the user's go and decisions (map 07 SH1-SH3, "planned").

### 159 — SENSITIVITY-FROM-CARD
Verdict: USER
Proof: Recorded 2026-12-11 (a8bb5fca); plan file `claude/plans/sensitivity-on-cards-and-disconnected-cards.md` exists; open questions 1-3 unanswered.
New item:
159. PLANNED (checked 2026-12-11) **SENSITIVITY-FROM-CARD** A Sensitivity… entry on the input module card's right-click menu, to set every axis of the controller in one window with the axis list on the left.
    The axis row's own right-click Sensitivity… stays. Open questions 1-3: where the settings are kept, how the axes are shown, and what happens to edits when switching axes.
    Plan `claude/plans/sensitivity-on-cards-and-disconnected-cards.md`; map 05 sections 9 and 10.
    Kept: the user's request of 2026-12-11 ("lets save this as the next set of features in the program map"); waits for the user's answers.

### 160 — DISCONNECTED-CARDS
Verdict: USER
Proof: Recorded 2026-12-11 (a8bb5fca), same plan file; open questions 4-6 unanswered.
New item:
160. PLANNED (checked 2026-12-11) **DISCONNECTED-CARDS** Show the module cards of unplugged devices on Home, with a show/hide filter.
    It changes 03 S96 (and the wording of Q10 and S81) once the user answers questions 4-6.
    Plan `claude/plans/sensitivity-on-cards-and-disconnected-cards.md`; map 03 sections 9 and 10.
    Kept: the user's request of 2026-12-11 (same request as 159); waits for the user's answers.

### 30 — A test leaves a different EventListener in place
Verdict: STALE
Proof: NOT REPRODUCED in batch M (ORDER-A, 2026-10-12: 96 files in one process, the listener was never replaced); the original note was a theory. A standing guard now catches it if it ever happens: `test/unit/conftest.py:404` "# The package's EventListener (event_listener below), for the item 30 check." and `:424` `return "the EventListener was replaced"`. No recurrence found since.

### 31 — Log noise "No parameter with key ('global','internal','twin-device-names')"
Verdict: DONE
Proof: `test/unit/conftest.py:377` `def joystick_init(register_config_options: None) -> None:` (settings registered before the fake devices start), batch M ORDER-B, committed in 46820406 "Action summary on every bindable row; two test order leaks fixed".

### 34 — Order leak test_batch2_b7 -> test_history_recording
Verdict: DONE
Proof: `test/unit/test_batch2_b7.py:265` `monkeypatch.setattr(cfg, "_history_view", cfg._settings_view(), raising=False)` and the guard at :300 `f"Configuration._history_view left at this test's {name}"` (batch M ORDER-A, 46820406).

### 35 — Timing flake in test_double_tap_tempo::test_single_tap_long
Verdict: DONE
Proof: `test/action_interaction/test_double_tap_tempo.py:26` `from .virtual_timers import VirtualTimers, virtual_timers` and :38 `with virtual_timers() as timers:`; no fixed waits left (batch C, C-DTAP).

### 36 — Listen / macro Record switch highlighting outside the holder set
Verdict: DONE
Proof: 31f05950 "Listen and macro Record hold input highlighting like Run, Calibration and OSC Add"; `gremlin/ui/util.py:299` `shared_state.hold_input_highlighting(self._highlight_holder)` and :307 `shared_state.release_input_highlighting(`.

### 38 — Local-only access violation in test_device_reconnect::test_auto_mapping_tool_keeps_its_ticks
Verdict: STALE
Proof: NOT REPRODUCED on 2026-10-12 code (batch M, CRASH-B: seed 394220 replayed in one process, no crash up to test 1,215). Last evidence is that run of 2026-10-12; CI never showed it, and the last 30 CI runs (`gh run list --limit 30`, 2026-11-22 to 2026-12-11) carry no note of it. Nothing to show it still happens.

### 37 — Person checks: idle stutter, re-plugged stick value
Verdict: DONE
Proof: Closed by the user 2026-10-12: "the stutter is fixed; close it".

### 39 — PySide6 6.12 crashes and menu differences
Verdict: USER
Proof: Still pinned: `pyproject.toml:19` `PySide6 = ">=6.8, <6.12"` (717f5420 "Hold PySide6 below 6.12: 6.12.0 crashes the off-screen program tests on CI"); `poetry.lock` now exists. The cause was studied (claude/audits/2026-10-12-pyside-612.md) but not fixed; the user chose to stay pinned.
New item:
39. PARKED (checked 2026-12-11) PySide6 is held below 6.12 because 6.12.0 crashed 24 off-screen program tests on CI (access violation) and changed menus; the cause is not fixed.
    `pyproject.toml` pins `PySide6 = ">=6.8, <6.12"` (717f5420). The study in claude/audits/2026-10-12-pyside-612.md points at Qt 6.12's separatorsCollapsible for the menus and lists Keyboard-page crash candidates. CI runs 37754952665 show the failures.
    Kept: the user's choice of 2026-10-12 ("2a": stay pinned below 6.12, no 6.12 trial now).

### 40 — Retire the Device Pack window
Verdict: DONE
Proof: Closed 2026-10-11 (D-FIXLIST-B2): one Export / Import Device window; `qml/DialogDevicePack.qml:30` `title: "Export / Import Device"`.

### 42 — Test teardown exit hang (native cause)
Verdict: DONE
Proof: Cause found and fixed in 571208b9 "Reliability batch: ... crash and hang causes ..."; `test/run_tests.py:30-33` "A part must end within EXIT_HANG_S of pytest's summary line. One that doesn't is an EXIT HANG: ... it is ended and the run fails."; tests `test/unit/test_exit_hang.py:91` `test_the_summary_names_the_hang_and_it_fails_the_run`. The item's note that EXIT_HANG_FAILS stays off is out of date: no such switch exists any more; an exit hang always fails.

### 43 — Exit-hang check
Verdict: DONE
Proof: de73a665 "Tests: report exit hangs, and never load the real vJoy driver"; now a failure, not a warning (see 42).

### 44 — Tests must never touch the real vJoy driver
Verdict: DONE
Proof: de73a665; `test/vjoy_guard.py:182` `def install() -> None:`, called from `test/conftest.py:49` `vjoy_guard.install()`; real vJoy opt-in through `GREMLIN_REAL_VJOY=1` (`test/integration/conftest.py:44`).

### 45 — Canvas editor into the shared Rename box
Verdict: STALE
Proof: e84790ac (2026-10-12) marked it "DONE (user 2026-10-12)" with no code change. `RenameField` is used only in `qml/DialogDeviceMappingEditor.qml`, `qml/OptionDeviceMapLibrary.qml` and `qml/WindowDeviceLibrary.qml`, not the canvas chip editor. Note for the lead: the map still calls it parked (`claude/program-map/01-app-shell.md:677` "45 (parked, D-01-CANVAS-EXEMPT)" and `07-device-mapping-editor.md:565`); those gap lines refer to a to-do number that will no longer exist.

### 46 — test_rig_editor_golden CI flakes; undo-step follow-ups
Verdict: DONE
Proof: 4c9ee389 "Test: rig golden scenarios end undo runs on the condition, not on timing"; the (a)-(c) follow-ups were the UD batch (one undo step per command, S55), recorded in the item as done 2026-10-08.

### 47 — Test races: stall detection, s44 settings order
Verdict: DONE
Proof: The s44 cause (settings not registered) is fixed by the conftest dependency (`test/unit/conftest.py:377` `def joystick_init(register_config_options: None)`, 46820406); the CI-only stall fixed by 571208b9's child start-up allowance. No recurrence named in the last 30 CI runs checked (read only, `gh run list --limit 30`); failures there were checked by title only, not by log.

### 48 — vJoy loopback stand-in for the integration tests
Verdict: STALE
Proof: e84790ac (2026-10-12) marked it "DONE (user 2026-10-12)" with no code change; no loopback stand-in exists (`git log --grep=loopback` finds only OSC commits), and `test/integration/conftest.py:44-46` still says the tests skip unless `GREMLIN_REAL_VJOY=1`.

### 49 — Calibration "Raw" box should be read-only
Verdict: DONE
Proof: `qml/DialogCalibration.qml:432-433` `readOnly: true` / `selectByMouse: true`; test `test/unit/test_calibration_raw_read_only.py:24` `test_raw_box_ignores_typing_and_shows_live_value`; commit 9db7bec2 "... Raw read-only in Calibration; test guards".
