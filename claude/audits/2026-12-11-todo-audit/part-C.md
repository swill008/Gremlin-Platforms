# To-do audit 2026-12-11, part C (items 50 to 80, todo.md lines 279-426)

Agent TODO-C. Every verdict was checked against today's code (branch Gremlin-Platforms, head e9cbcb99).
Items 58, 60, 70, 71, 74 and 75 are not in the range (no such lines in todo.md).

### 50 — Silent test-process death in full run part unit-3
Verdict: STALE
Proof: Last and only evidence is the 2026-10-09 full run (unit-3 ended ~60 s in with no summary, last at test_device_library_GC_guide.py::test_the_delete_topic_follows_the_states); the same-seed rerun was green and no later sighting is recorded in claude/todo.md (grep "silent", "no summary" finds only this item). The last 15 CI runs (`gh run list`, 2026-11-23 to 2026-12-11) show no such part death; their failures were named test failures fixed in later commits (e.g. "CI fixes before 1.1.3").

### 51 — Device Library ideas (drag a setup onto a stick, sort the list, highlight the search match)
Verdict: STALE
Proof: Closed by the user ("DONE (user 2026-10-12)", added in e84790ac) without being built: qml/OptionDeviceMapLibrary.qml has no sort and no DropArea (grep "sort", "DropArea", "highlight" finds nothing). So it was dropped, not built. Note for the lead: claude/program-map/10-*.md lines 272-274 still list "To-do 51 (ideas, not in the spec)" in section 10 and should be removed with this item.

### 52 — Streamline shared pieces (DangerButton, ConfirmDialog, search box, message line, heading, empty state, folder picker, Undo bar)
Verdict: DONE
Proof: ea296dde "Shared pieces: one delete question, red button, search box, message line, Undo bar, folder memory". The two pieces the item called "not verified" exist and are used: qml/components/SectionHeading.qml (used at qml/DialogHardwareHide.qml:335 `SectionHeading {`) and qml/components/EmptyState.qml (used at qml/ControlTree.qml:560, qml/DialogCalibration.qml:355, qml/DialogConfigureModule.qml:582). The three stall sightings inside the item (2026-10-09, CI 37979393055 and 38012818159, local unit-2) have no later recurrence recorded. Note for the lead: page 10 lines 269-271 still say "To-do 52 (after 1.0.30)" as a gap.

### 53 — Help gap fill, passes 1 to 3
Verdict: DONE
Proof: 384891fb "Help: fix outdated text, add missing topics, fill in thin ones"; 4e56e49a "...Help pass 2...".

### 54 — "Show me" links in Help
Verdict: DONE
Proof: ec5a042b "Help: Open and Show me links to menus, toolbar, windows and settings".

### 55 — Profile recovery copy (04 S94), with the Undo Delete Mode edge case
Verdict: VALID (recovery copy DONE; the edge case is still open)
Proof: The recovery copy is built (gremlin/profile_recovery.py exists; map page 04 gap 21). The edge case: gremlin/profile.py:2460-2465 snapshots each input at delete time (`and (snapshot := profile.library.snapshot(item)) is not None`) and gremlin/profile.py:2516-2517 puts the snapshot back unchanged (`profile.put_input(device_id, input_type, input_id, name, snapshot)`); nothing updates a Change Mode action in the memo when a mode is renamed later. Map page 04 gap 22 still lists it as "not covered". Found by reading the code; no test was run.
New item:
55. OPEN (checked 2026-12-11) Undo Delete Mode puts back a deleted mode's own Change Mode action with a mode name that was renamed after the delete, so the action points at a mode that no longer exists.
    The recovery copy of unsaved edits (04 S94) that this item started with is built (gremlin/profile_recovery.py); only this edge case is left.
    The delete keeps a snapshot of each input (ModeHierarchy.delete_mode) and restore_mode puts that snapshot back as it was; a later rename_mode does not update the snapshot.
    Map: page 04 gap 22.
    Proof: gremlin/profile.py:2516-2517 `profile.put_input(device_id, input_type, input_id, name, snapshot)` restores the snapshot taken at gremlin/profile.py:2460-2465 with no rename fix-up (code reading, no test).

### 56 — Spec vs program wording (03 S46, 03 S103, 08 S104, 05 S59, 07 S12)
Verdict: DONE
Proof: a3f448d2 "Module Setup and Calibration: refusal messages as the spec says". gremlin/ui/module_model.py:705-706 `f"Plug in {device_name or 'the device'} to change its setup. "` / `"Nothing was saved."`; gremlin/ui/device.py:985 `"Not saved. The lowest value is above the highest. "`; 05 S59 reworded with test test_shared_action_keeps_name.py (map page 05 line 436 and G23).

### 57 — Program version in the main window title bar
Verdict: DONE
Proof: gremlin/ui/window_titles.py:4 `"""Every window's title bar starts with the program name and version (01 S57).` and line 28 `return f"{PROGRAM} {util.get_code_version()}"`.

### 59 — Logical Device in the Device Library (own module file)
Verdict: DONE
Proof: D-04-LD-FILE built in 000e35d0 (map page 04 gap 18: "own module file, permanent ids, version 15"); gremlin/logical_device_file.py exists.

### 61 — Device Library always lists the built-ins
Verdict: DONE
Proof: gremlin/device_library.py:1031 `_add_empty_built_ins(rows, order, row_for)` and :1066 `def _add_empty_built_ins(`; test/unit/test_library_builtin_always_listed.py exists; map page 10 gap LIB-BUILTINS closed.

### 62 — OSC in conditions and macros
Verdict: DONE
Proof: 6a55f094 "OSC rewrite batch 3: conditions/macros/scripts read OSC, ...". gremlin/osc.py:553-554 `class OscState:` / `"""OSC's inputs as conditions, scripts and macros read them (09 S159,`.

### 63 — OSC sender allow-list
Verdict: DONE
Proof: 6a55f094. gremlin/osc.py:107 `def sender_allowed(` and :114 `allow = server_settings().get("allow_senders") or []`.

### 64 — OSC per-input axis shaping
Verdict: DONE
Proof: 6a55f094. gremlin/osc.py:597-599 `"""An axis input's value after its deadzone and Invert (S161)."""` ... `return axis_shaping.shape(value, row.invert, low, high)`.

### 65 — OSC address patterns (wildcards)
Verdict: DONE
Proof: 36bbcdb7 "OSC rewrite batch 2 (wildcards, ...)"; gremlin/osc_pattern.py exists.

### 66 — Import a TouchOSC layout (.tosc)
Verdict: DONE
Proof: 6a55f094 "... TouchOSC import ..."; gremlin/osc_tosc.py exists.

### 67 — OSC from user scripts
Verdict: DONE
Proof: 6a55f094 "... conditions/macros/scripts read OSC ..."; gremlin/user_script.py:42-43 imports `osc_output,` and `osc_pattern,`.

### 68 — OSC feedback from action states
Verdict: DONE
Proof: 36bbcdb7 "... action-state feedback"; gremlin/osc_feedback.py:249 `def _action_state(source: dict) -> bool | None:`.

### 69 — OSC encoder acceleration
Verdict: DONE
Proof: 6a55f094 "... encoder acceleration"; gremlin/osc.py:57 `# Encoder acceleration (S164): ticks inside this window speed the turn up,`.

### 72 — Input with no actions shows a blank right side
Verdict: DONE
Proof: Closed with the user's answer ("72 is solved with the right click context menu"). qml/KeyboardPage.qml:6 `// Rows open the pane; the right-click menu holds Add Action, Rename,`.

### 73 — "Unable to set geometry" when tool windows reopen
Verdict: DONE
Proof: d90939af "Tool windows reopen with their whole frame inside the screen's work area"; gremlin/ui/window_placement.py:184 `def _fit_client(` and :410 `window.setGeometry(_fit_client(saved, screen, margins))`.

### 76 — Reset Devices button on the HidHide page
Verdict: DONE
Proof: 68096ab2 "HidHide page: Reset Devices restarts the ticked USB game devices so every program opens them again"; gremlin/device_disable.py:48 `# The helper runs pnputil bounded 30 s per device.`; qml/DialogResetDevices.qml exists. (The hands-on check of the Windows permission prompt is tracked as map gap RESET-HANDS-ON, not in this item.)

### 77 — Upgrade the DirectInput reader dill.dll
Verdict: DONE
Proof: 4951df66 "DirectInput reader: R16's dill2 for both programs, loaded only from our folder; licences shipped"; dill/PROVENANCE.md: "`dill/dill.dll` is upstream Joystick Gremlin's **dill2.dll** ("DILL v2.0"), renamed".

### 78 — Licence notice for dill (and spdlog)
Verdict: DONE
Proof: 4951df66; licenses/dill.txt and licenses/spdlog.txt exist; installer/gremlin_platforms.iss:96 `Source: "..\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion`.

### 79 — How the Input Tester ships; --self-test of the built exe
Verdict: DONE
Proof: Closed with the user's answer ("ship with everything included (Input Tester ships with the program); no self-test"). installer/gremlin_platforms.iss:91 `; The whole PyInstaller folder: gremlin_platforms.exe, Gremlin Input Tester.exe,`.

### 80 — Security: dill.dll loaded from the working folder
Verdict: DONE
Proof: 4951df66; dill/__init__.py:292-303 `def dll_path(...)`: """... Never the working folder ...""", returning `os.path.abspath(os.path.join(meipass, DLL_NAME))` or the package folder only.

## Counts
VALID 1 (55), DONE 22, STALE 2 (50, 51), USER 0, UNPROVEN 0.
