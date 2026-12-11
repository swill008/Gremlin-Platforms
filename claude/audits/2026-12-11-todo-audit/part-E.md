# To-do audit, part E (claude/todo.md lines 544-640: items 105-130 and the D-NEXTLIST-1 items 1-6)

Agent TODO-E, 2026-12-11 04:18-04:23. Read-only audit against the code at e9cbcb99.
The range also holds the D-NEXTLIST-1 list (top-level lines `1.`-`6.`), audited at the end.

### 105 — Multi-device test rig (devices preset in the journey harness)
Verdict: DONE
Proof: test/journeys/_harness.py:56 `RIG: dict[str, Any] = {` (the multi-device rig, used as `Journey(None, **RIG)` in test/journeys/test_j00_rig_smoke.py:47); commit 4ada874f "Release 1.0.32; multi-device test rig; vJoy Viewer shows renamed devices".

### 106 — Device folders and background planes: leftovers
Verdict: USER
Proof: Built parts confirmed: gremlin/modules/folders_move.py is gone (OT-1 removed, commit 74f9692e "Gremlin-Platforms R2 1.1.0: ... one-time code clean-up"); OT-2 and OT-2b are still in the code (gremlin/modules/planes_once.py:4 `"""ONE-TIME (tracker OT-2): ...`, gremlin/modules/planes_convert_files.py:4 `# ONE-TIME (tracker OT-2b): remove only when the user says`), which item 109 already tracks. Planes questions: (a) closed (claude/program-map/07-device-mapping-editor.md:513 "BG-SHOWME (closed 2026-10-11 ...)"); (c) the old 03 S88 "image" wording is no longer on page 03 (03 S88 is now the card menu statement, 03-modules.md:431); (d) fixed: qml/DialogDeviceMappingEditor.qml:953 `function openForDevice(name, guid) {` (no photo argument); (e) written: test/unit/test_planes_editor_more.py:62 `def test_align_and_distribute_in_background_mode`, :73 `test_zoom_is_the_same_in_both_modes`, :91 `test_leader_end_snaps_to_a_background_snap_point_while_dragging`. Spec wording: closed by D-03-FOLDERS-WORDING (04-profile-modes.md:372 "closed 2026-10-11"; 06 S95 now names `<modules>/Logical Device/module.json` at 06-runtime-outputs.md:395; 09 S44/S168 and OSC-TRACE-NAME closed at 09-osc-sound-misc.md:705); "another stick uses the file" and "binds the devices again" no longer appear on pages 03 and 08. Still open: (b) qml/rig_layers.js:899-900 `if (editPlane !== "background") rows.push(_backgroundRow())` adds the Background row whatever kind filter is set, so the user's question stands. The "event listener thread loads dill.dll in the device-export child" note: UNPROVEN, no recurrence found (test/conftest.py:51 DL1 guard still refuses it); suggest dropping it.
New item:
106. PLANNED (checked 2026-12-11) Should a Layers kind filter in the Device Mapping Editor also hide the folded Background row, which today always shows?
    Today qml/rig_layers.js:899-900 pushes the Background row in Foreground mode whatever kinds the filter has ticked (spec 07 S120 describes the row but not its filter behaviour).
    The rest of item 106 (device folders, planes, questions a, c, d, e, and the spec wording) is built or closed; the one-time code OT-2 and OT-2b is tracked in item 109.
    Kept: the user's decision (one of the "Planes, open for the user" questions from 2026-10-11).

### 107 — Flaky on CI: test_tester_log_rotates_at_one_megabyte
Verdict: STALE
Proof: Last evidence is CI run 38162521838 on 2026-10-11. The test is still in test/unit/test_input_tester_e2e2.py:632. `gh run view --log-failed` over the last 30 failed CI runs (2026-10-12 to 2026-12-06) shows no FAILED/ERROR line for it.

### 108 — Old history\button-map.jsonl left by the rename
Verdict: DONE
Proof: The item already reads "Done 2026-10-11": the file was moved to the user's backup folder; no code change was involved.

### 109 — Remove all one-time code
Verdict: USER
Proof: OT-1, OT-3, OT-4 and OT-5 are removed (gremlin/modules/folders_move.py, gremlin/device_map_settings_once.py, gremlin/library_part_id_once.py and gremlin/ui/click_trace.py are not in the tree; commit 74f9692e). OT-2 is still marked at gremlin/modules/planes_once.py, gremlin/modules/store.py:1459, :1534, :1867, :2864, :3107, gremlin/ui/device_pack.py:1052, :1607, gremlin/ui/hardware_profile.py:63, gremlin/library_swap.py:367, gremlin/history_modules.py:34; OT-2b at gremlin/modules/planes_convert_files.py:4.
New item:
109. PARKED (checked 2026-12-11) Remove the remaining one-time code, OT-2 (an old map's photo becomes the bottom background picture) and OT-2b (start-up conversion of old-format map photos), when the user directs it.
    OT-1, OT-3, OT-4 and OT-5 were removed for release 1.1.0 (commit 74f9692e).
    OT-2 lives in gremlin/modules/planes_once.py and the `# ONE-TIME (tracker OT-2)` lines in store.py, device_pack.py, hardware_profile.py, library_swap.py and history_modules.py; OT-2b is gremlin/modules/planes_convert_files.py and its call in joystick_gremlin.py.
    Kept: the user's choice ("dont remove it unless I direct it", 2026-11-20); a second person still uses the program.

### 110 — Temporary click trace (OT-5)
Verdict: DONE
Proof: gremlin/ui/click_trace.py is gone and Grep finds no "OT-5" in gremlin/ or qml/; commit 74f9692e "Gremlin-Platforms R2 1.1.0: rename, release bridge for R1, one-time code clean-up, ...".

### 111 — Crash in TTS close() at shutdown under load
Verdict: DONE
Proof: gremlin/tts.py:131-134 now deletes only the engine: "Only the engine: flushing every pending deleteLater on the thread deleted other objects mid-shutdown and aborted the process (111)." followed by `QtCore.QCoreApplication.sendPostedEvents(engine, QtCore.QEvent.Type.DeferredDelete)`; commit 571208b9 "Reliability batch: CI leak, device arrows, crash and hang causes, ..." (changes gremlin/tts.py and test/unit/test_tts_release.py). No recurrence in the last 30 failed CI runs.

### 112 — Add Image fails silently over the 260-character path limit
Verdict: STALE
Proof: Closed by the user: "mark 112 as wont fix and dont bring it backup" (2026-10-12). Not a tracked concern; the lead may keep it out of the new list.

### 113 — vjoy-tabs setting does not notify the tab bar
Verdict: STALE
Proof: Already CLOSED (C-VJTABS: not a gap), and the feature is now gone: Grep finds no `setPinned`, `vjoy-tabs` or `extra-tabs` in gremlin/ or qml/ (only a stale .pyc).

### 114 — Dead OSC edit path
Verdict: DONE
Proof: Grep finds no `updateInputSettings` or `openForEdit` in gremlin/ or qml/; qml/OscAddDialog.qml:7 "openWith() opens it filled in for a new input".

### 115 — Test-only program code kept on purpose
Verdict: USER
Proof: Still present: gremlin/profile.py:1573 `def bind_devices(self) -> None:`, gremlin/profile.py:965 `def remove_unused(self, action: AbstractActionData, recursive: bool = True) -> None:`, gremlin/plugin_manager.py:119 `def create_instance(`, gremlin/modules/module_file.py:149 `def start_fresh(path: Path) -> Path:`, gremlin/user_script.py:895 `def get_variable(self, name: str) -> AbstractVariable:`.
New item:
115. PARKED (checked 2026-12-11) Program code that only tests use is still in place and should move out in a later clean-up.
    Profile.bind_devices (gremlin/profile.py:1573), Profile.remove_unused (:965), plugin_manager.create_instance (gremlin/plugin_manager.py:119; check the scripting spec first, user scripts may call it), module_file.start_fresh (gremlin/modules/module_file.py:149) and Script.get_variable (gremlin/user_script.py:895).
    config.init_calibration and set_calibration stay (03 S111).
    The plan: move their tests to the program paths, then remove the functions.
    Kept: the user's choice: "115, will be later" and "leave the code as is for now. keep a record, but do not remove. I have one other person testing, so I need to keep the code for him." (2026-10-12).

### 116 — Load flake in the double-tap flow test
Verdict: DONE
Proof: Item already DONE (batch C, C-DTAP); test/unit/action_matrix/test_matrix_flow.py now uses the program clock (Grep "clock" matches the file). Note: the item names test_double_tap_tempo.py, which is not in test/unit/ today.

### 122 — Possible race: generated picture written after Save
Verdict: DONE
Proof: Item already CLOSED (not a race); the test now waits: test/unit/test_module_setup_photo_edit.py:55 `from qt_wait import wait_until`, :67 `w = wait_until(lambda: next(`.

### 125 — Load flake in OSC release-timer tests
Verdict: DONE
Proof: Item already DONE (batch C, C-DTAP); test/unit/test_osc_run.py now uses the program clock (Grep "clock" matches the file). The item's own note says other `_wait()` calls in that file were not changed; no failure of them found in the last 30 failed CI runs.

### 126 — CI: history_stable_smoke.py ended without a RESULT line
Verdict: STALE
Proof: Last evidence CI 38258772966 on 2026-10-12. Scanning `gh run view --log-failed` of the last 30 failed CI runs (2026-10-12 to 2026-12-06) finds no FAILED/ERROR/missing RESULT line for history_stable_smoke or test_history_window_stable.

### 127 — vJoy tabs: no way to choose them
Verdict: DONE
Proof: User decided "remove the old feature and code related to it" (batch C, C-TABROW). Grep finds no `setPinned`, `vjoy-tabs` or `extra-tabs` in gremlin/ or qml/, and test/*/test_handson_F4_tabs.py no longer exists.

### 128 — Start-up crash under heavy load (stall watch injects into Qt)
Verdict: DONE
Proof: test/conftest.py:333 "thread inside Qt's start-up crashed the process (access violation)" and :395 "ending the run (nothing raised into Qt's start-up)." (the fix: no injection during start-up, the process ends cleanly). Batch H, H-STALL.

### 129 — Order leak: OSC trace ticks
Verdict: DONE
Proof: test/unit/test_trace_osc_setup.py:63 `trace.set_osc_all(False)  # the ticks live in the config: don't leak them`.

### 130 — qapp fixture: watchdog.apply reads an unregistered setting
Verdict: DONE
Proof: test/conftest.py:282-283 `if gremlin.config.Configuration().exists(*gremlin.watchdog.OPTION):` / `gremlin.watchdog.apply()`; test/unit/test_app_config_switch_guard.py exists.

### D-NEXTLIST-1 item 1 — Xbox Viewer into the Xbox Output View
Verdict: DONE
Proof: Item already DONE; commit c52f7205 "Next run: Device Image, Xbox Output View, Home cards, Library rows; audit clean-up"; Grep finds no "Xbox Viewer" in qml/Main.qml.

### D-NEXTLIST-1 item 2 — Home card drag like Device Bindings rows
Verdict: DONE
Proof: Item already DONE; commit c52f7205.

### D-NEXTLIST-1 item 3 — Home cards up to 1080 x 780
Verdict: DONE
Proof: qml/StatusCard.qml:467 `readonly property int maxW: 1080`, :469 `readonly property int maxH: 780`; commit c52f7205.

### D-NEXTLIST-1 item 4 — Device Library row thumbnails
Verdict: DONE
Proof: Grep finds DeviceThumb used in qml/WindowDeviceLibrary.qml; commit c52f7205.

### D-NEXTLIST-1 item 5 — Code audit results
Verdict: DONE
Proof: qml/DeviceMapCard.qml:47 `property int liveStamp: buttonStamp + axisStamp + hatStamp + _buttons.stamp + _axes.stamp + _hats.stamp` (no list `count`); commit c52f7205 "... audit clean-up".

### D-NEXTLIST-1 item 6 — Library rows: saved-setups text under the name
Verdict: DONE
Proof: Item already DONE; commit c52f7205.

## Counts
DONE 18 (105, 108, 110, 111, 114, 116, 122, 125, 127, 128, 129, 130, D-NEXTLIST-1 items 1-6); STALE 4 (107, 112, 113, 126); USER 3 (106, 109, 115); VALID 0; UNPROVEN 0 (one sub-note of 106 unproven, see there).
