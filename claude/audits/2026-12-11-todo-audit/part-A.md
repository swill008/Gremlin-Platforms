# To-do audit, part A (claude/todo.md lines 1-133, items 0 to 23)

Agent TODO-A, 2026-12-11, 04:17 to 04:20. Read-only audit against the code at
e9cbcb99. Every proof below was read from the working tree or git today.

### 0b — Setup: runtime row shows unticked
Verdict: USER
Proof: installer/gremlin_platforms.iss:2384 `RuntimeRow := DriverList.AddCheckBox(RuntimeName, Status, 0, True, False,` and :2388 `RuntimeNewestRow := DriverList.AddCheckBox(RuntimeNewestCaption, '', 1,` still make the runtime a level-0 parent with a level-1 unticked child; claude/program-map/01-app-shell.md:696 RUNTIME-ROW-1 "Known gap, left as is (user 2026-11-21: "no" to fixing it now)".
New item:
0b. PARKED (checked 2026-12-11) In setup, the required Visual C++ Runtime row shows unticked because Inno's check list derives a parent's tick from its unticked child row.
    The runtime is still installed when missing; only the tick looks wrong. The layout is in installer/gremlin_platforms.iss (FillDriverList, the two AddCheckBox calls at levels 0 and 1; KeepRuntimeTicked does not change what Inno shows). Gap RUNTIME-ROW-1, program map 01.
    Offered fix: two separate rows, the runtime ticked and greyed, the child's text indented.
    Kept: the user's choice (2026-11-21: "no" to fixing it now, leave it for now).

### 0c — No zero-axis vJoy devices
Verdict: DONE
Proof: gremlin/drivers.py:577-580 `def can_untick_axis(dev: VJoyDevice, name: str) -> bool:` ... `return not (name in dev.axes and len(dev.axes) <= 1)`; gremlin/ui/drivers_model.py:452 "The last ticked axis stays (S185)"; commit d95b3f78 "Gremlin-Platforms R2 1.1.1: drivers pages, vJoy devices, one axis-name table, Start with Windows".

### 0d — vJoy 2.2.2.0 points to keep in mind
Verdict: USER
Proof: point 1: gremlin/device_initialization.py:363 `hash_value = (dev.axis_count, dev.button_count, dev.hat_count)` matches on dill's axis count (dill/__init__.py:117 `("axis_count", ctwt.DWORD)`); whether dill counts the new 2.2 axis types was not checked on hardware. Point 2: gremlin/driver_jobs.py:563 `"""What vJoy has now (read-only); [] when vJoy or vJoyConfig is missing."""` gives an empty list, not a reason. Point 3 is about vJoy's own upstream issues, not our code.
New item:
0d. PARKED (checked 2026-12-11) Three vJoy 2.2.2.0 points from the compatibility study are kept in mind, not scheduled.
    Devices made outside the program with 2.2's new axis types may be left out, because start-up matching (gremlin/device_initialization.py, the axes/buttons/hats triple) uses dill's axis count, which may not match what Windows counts (not checked on hardware).
    vJoyConfig.exe is optional in vJoy's installer; when it is missing, gremlin/driver_jobs.py read_devices returns an empty list and setup and Tools › Drivers give no clear reason.
    vJoy 2.2.2.0's own open issues: installer hangs on some Windows 11 PCs (#1, #9, #10), the DllX64Location registry value not written (#7), all devices sharing one hardware ID (#4).
    Study: claude/audits/2026-11-21-vjoy-22-compat/.
    Kept: the user's choice (2026-11-22: 15a, record only).

### 0e — vJoy 2.2's 8 new axes
Verdict: USER
Proof: the item says PARKED (user 2026-11-22: 1a); gremlin/drivers.py:508 `VJOY_AXES = tuple(a.vjoy_config for a in axis_names.AXES)` still has only the 8 original axes.
New item:
0e. PARKED (checked 2026-12-11) Support for vJoy 2.2's 8 new axis types (Wheel, Accelerator, Brake, Clutch, Steering, Aileron, Rudder, Throttle) is parked after study.
    Sixteen axes on one vJoy device don't reach games (DirectInput has 8 places), no other remapper offers them, and driver 2.1.9 can't make them. The program's axis table (gremlin/axis_names.py, used by gremlin/drivers.py VJOY_AXES) has the 8 original axes only.
    Study: claude/audits/2026-11-22-vjoy-new-axes/ (README.md first) and claude/audits/2026-11-21-vjoy-22-compat/.
    Kept: the user's choice (2026-11-22: 1a, parked after study).

### 0h — Protect vJoy devices another program is using
Verdict: DONE
Proof: gremlin/ui/drivers_model.py:92 `"""Ids vJoyConfig reports as held by another program (06 S185)."""`; qml/WindowDrivers.qml:582 `property string tip: inUse ? "in use by another program" : ""`; commit d95b3f78 (release 1.1.1).

### 0i — One set of axis names, Set B
Verdict: DONE
Proof: gremlin/drivers.py:508 `VJOY_AXES = tuple(a.vjoy_config for a in axis_names.AXES)`; Grep finds no `AXIS_WORDS`, `AXIS_SHORT` or `class AxisNames` left in gremlin/; gremlin/input_tester/devices.py:23 `AXIS_NAMES = {a.number: a.short for a in AXES}  # from the one axis table`. Commit d95b3f78.

### 0j — Tools › Drivers in setup's style
Verdict: DONE
Proof: qml/WindowDrivers.qml:386 "The vJoy devices (S185, layout b like setup's page): heading,", :413 `text: "vJoy devices"`, :632 `text: "✕"`. Commit d95b3f78.

### 0k — Start with Windows; Test now ignores mouse movement
Verdict: DONE
Proof: gremlin/startup_entry.py:16 `RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"` (also wired in gremlin/ui/option.py and gremlin/ui/system_tray.py); gremlin/screen_saver_mode.py:2680-2681 "the countdown cancels it: a key press, mouse click or wheel, not movement or program input (S37)". Commit d95b3f78.

### 0m — vJoy update keeps the devices
Verdict: DONE
Proof: gremlin/drivers.py:883 `"""(lost, added): lost = before devices missing after or with another` and :924 `f"After updating vJoy, {who} is missing. ...`; commit cb1010aa "1.1.1: a vJoy update keeps the devices; Help rewritten for plain reading".

### 0n — Screen wording that breaks the program's own rules
Verdict: VALID
Proof: still on screen: qml/DialogDeviceMappingEditor.qml:3562 `text: "Fit to Photo Frame"`; qml/rig_menu.js:409 `"Delete leader"` vs qml/rig_commands.js:293 `"Delete Leader"`; qml/rig_menu.js:784 `_tog("Paint format", ...`; qml/rig_menu.js:891 `"Turn group" : "Turn together"`; gremlin/ui/device_map_options.py:112 `"How many favourites the top of the right-click menu shows ...` (UK spelling); qml/control_menu.js:149 `M.action("By Your Name", ...)`; the Home option link qml/help/home_devices.js:104 `show:option/Reset card sizes` vs qml/OptionStatusCards.qml:28 `text: "Reset All Card Sizes"`; claude/glossary.md:82 "centred", :69 "greyed".
New item:
0n. OPEN (checked 2026-12-11) Several on-screen words break the program's own wording rules (US spelling, the glossary, Title Case).
    UK spelling: "favourites" in the Device Map Options description (gremlin/ui/device_map_options.py:112), and the Favourites menu and "Favourites shown" option named in Help.
    Glossary: "Fit to Photo Frame" (qml/DialogDeviceMappingEditor.qml:3562); the glossary says picture.
    Capitals: "Turn group", "Turn together" (qml/rig_menu.js:891), "Paint format" (qml/rig_menu.js:784), and the right-click "Delete leader" (qml/rig_menu.js:409) against the Leader menu's "Delete Leader" (qml/rig_commands.js:293).
    The Options row "Reset card sizes" against its button "Reset All Card Sizes" (qml/OptionStatusCards.qml:28).
    "By Your Name" (qml/control_menu.js:149); the glossary says it is not renamed yet.
    The glossary itself writes "grey"/"greyed" and "centred" (claude/glossary.md:69, :82).
    Proof: the quoted lines above, read 2026-12-11.

### 0o — Help facts left out as unconfirmed
Verdict: VALID
Proof: qml/help/device_bindings_actions.js:725 `"<b>Bidirectional</b> and <b>Closest to Center</b> are also offered."` names Bidirectional without saying what it does; the other facts were not checked one by one (they need a live check or upstream reading).
New item:
0o. OPEN (checked 2026-12-11) Help leaves out facts that the 2026-11-22 Help rewrite could not confirm.
    What Bidirectional and Prefer Center do; whether keys added on the Keyboard page are ticked automatically; the Appearance sections Shown, List and Text; whether Esc keeps an edited Library description; the HidHide technical table against HidHide 1.5.230; whether TouchOSC replies on its sending port.
    Each needs a check in the code or the running program before Help can state it.
    Proof: qml/help/device_bindings_actions.js:725 only says "Bidirectional and Closest to Center are also offered", with no explanation.

### 0l — Open Profile notice names an unplugged device by its ID
Verdict: DONE
Proof: the item is struck through and marked Done 2026-11-22 (release 1.1.1); commit d95b3f78 is the 1.1.1 release commit. Not re-traced further.

### 0g — Idea: "Racing wheel" vJoy device type
Verdict: USER
Proof: idea only (user 2026-11-22: 1a); Grep finds no "racing wheel" or "Accelerator" in gremlin/drivers.py or gremlin/axis_names.py, so nothing is built.
New item:
0g. PLANNED (checked 2026-12-11) Idea: a "Racing wheel" vJoy device type with Steering, Accelerator and Brake, so driving games accept vJoy as a wheel.
    Needs vJoy 2.2.2.0 and the axes on the Simulation Controls page, which only the unmerged njz3/vJoy pull request #30 does (vJoyConf GUI only; vJoyConfig still swaps throttle and aileron). We would write the descriptor ourselves or ship the fork's unsigned vJoyConf.exe.
    First step when wanted: a test-machine check that Windows reports it as a wheel. Details: claude/audits/2026-11-22-vjoy-new-axes/issue30.md, users.md, njz3.md.
    Kept: the user's idea (2026-11-22: 1a, idea only).

### 0f — Force feedback
Verdict: USER
Proof: Grep for force feedback / FFB in gremlin/ and qml/ finds only a comment about vJoyConfig's report format (gremlin/driver_jobs.py:493 `"FFB Effects: ..."`); no force feedback feature exists.
New item:
0f. PLANNED (checked 2026-12-11) Force feedback: games would send effects to vJoy and the program would pass them to a real device.
    The program has no force feedback today (the only mention is vJoyConfig's report format, gremlin/driver_jobs.py:493). vJoy 2.2 supports several effects at once (100 slots).
    Kept: the user's choice (2026-11-22: 16c, to-do only).

### 0a — vJoy axis picker, option c
Verdict: DONE
Proof: the item already says DONE (built 2026-11-21); gremlin/drivers.py:522 `axes: tuple[str, ...] = VJOY_AXES  # ticked axis names, VJOY_AXES order`; commit 61cfa426 "Driver setup built up to testing: setup's Drivers page, Tools > Drivers, helper driver jobs; restart trace names its source".

### 0 — Driver setup build batch
Verdict: DONE
Proof: commit 61cfa426 (built 2026-11-21) and the release commit d95b3f78 (1.1.1); claude/program-map/06-runtime-outputs.md S185 records later changes "found in the test machine", so the real-driver tests on the Hyper-V machine did run.

### 1 — Limit the UI scale to 175 %
Verdict: DONE
Proof: closed by the user 2026-10-12 ("we fixed it by zooming out to 50% ..."; SCALE_MAX stays 200); gremlin/ui/ui_scale_option.py:24 `SCALE_MAX = 200` matches that answer.

### 154 — Overnight wake-cause check
Verdict: DONE
Proof: the item already says DONE (closed 2026-11-25, user "1a"), with the night's results recorded in it.

### 155 — Screen Saver Mode automatic switch-off
Verdict: USER
Proof: the item says PARKED (2026-11-24, user: "lets park it for now.. we will keep it as it is").
New item:
155. PARKED (checked 2026-12-11) Screen Saver Mode could switch devices off automatically, with no choosing of devices.
    It would check which devices never go quiet right before each power-off and switch them off; the list would be read-only; virtual devices and Wake PC-ticked devices never. It also covers Refresh Devices dropping a listed device it can't find (S27, S35).
    It would change page 12 statements S12, S21, S25, S27, S35, S37 and S40. Owner: page 12.
    Kept: the user's choice (2026-11-24: "lets park it for now.. we will keep it as it is").

### 5 — Hands-on program-run results (5a-5d)
Verdict: USER
Proof: 5a and 5b say DONE 2026-10-07 (commits 27d99d8b..93e9a615); the results files are still there with "Needs a person" sections (claude/hands-on-results/*.md: 01 x1, 02-06 x2, 03 x4, 04 x1, 05 x1, 07 x4, 08-09 x1; last changed e50c4ed8, 2026-10-07). 5d ("catch-up plan rows for pages other than 02/06 were not run") refers to the one-time catch-up of 2026-10-06 (claude/system-maps.md:18); UNPROVEN whether it still matters after many releases; the lead decides. The tracker page link in the item is dead (artifacts dropped 2026-11-21).
New item:
5. HANDS-ON (checked 2026-12-11) The person-only checks from the 2026-10-07 hands-on run are still to be done by the user.
    They are the "Needs a person" sections of each file in claude/hands-on-results/ (real sticks, sound, native dialogs, network and update, a fresh exe). The program-run part (247 rows) and its fixes and decisions (old 5a, 5b) were done 2026-10-07.
    Kept: only the user can run them on real hardware.

### 6 — Problems panel
Verdict: USER
Proof: gremlin/validate.py:109 `def profile(p: Profile) -> list[str]:` exists, but Grep finds no import of gremlin.validate in gremlin/ui or qml (only comments in gremlin/base_classes.py:635 and gremlin/modules/output.py:1048); nothing shows its findings in the app.
New item:
6. PLANNED (checked 2026-12-11) Idea: a Problems panel that shows the rule checks' findings in the app (unused actions, missing Logical controls, damaged module files, two inputs on one vJoy output), each with Go to.
    The checks exist in gremlin/validate.py (profile, device folders, Run leftovers) but no window or page uses them today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

### 7 — Profile recovery copy after a crash
Verdict: DONE
Proof: commit df271e84 (D-04-Q14); test/unit/test_profile_recovery.py exists.

### 8 — Test panel without the game
Verdict: DONE
Proof: the item says DONE (user 2026-10-12). Not re-traced.

### 9 — Find in profile
Verdict: DONE
Proof: commit 0e194b78 "Search: an indexed, type-to-search window across every profile"; qml/DialogSearch.qml:20 "Search (D-01-SEARCH-INDEX): type to find keys, actions, names and outputs"; gremlin/search_index.py:79 `_BINDING_ROLES = ("reads-input", "runs-in-mode", "inherited")` covers modes.

### 10 — Copy a mode or an input's bindings from another profile
Verdict: USER
Proof: Grep in gremlin/ and qml/ for copy-from-another-profile code (import mode, copyModeFrom, from another profile) finds nothing; not built.
New item:
10. PLANNED (checked 2026-12-11) Idea: copy a mode, or an input's bindings, from another profile.
    Nothing like it exists in the program today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

### 11 — Save diagnostics zip
Verdict: DONE
Proof: commit faf5c0ca (D-01-DIAG-ZIP); test/unit/test_diagnostics_zip.py exists.

### 12 — Rule checks from report to fail
Verdict: DONE
Proof: commit f6417411 (D-TEST-RULES-FAIL); test/unit/test_rules_fail_on_damage.py exists.

### 13 — Startup time
Verdict: USER
Proof: the item says SHELVED by the user 2026-10-07.
New item:
13. PARKED (checked 2026-12-11) Startup time: load rarely used pages on first open, with a startup-time test.
    Measured before shelving (off-screen): window built and drawn about 0.9 s after start-up begins, the whole process about 2.0 s with an empty profile; the user's 386 KB profile about 0.92 s / 2.1 s. Removing single parts of Main.qml changed it by less than run-to-run noise. HidHide and the keyboard and mouse hooks were not measured.
    Kept: the user's choice (shelved by the user 2026-10-07).

### 14 — What's new in Check for Updates
Verdict: DONE
Proof: commit 11f8295c (D-01-UPDATE-NOTES); test/unit/test_update_notes_window.py exists.

### 15 — Coverage report
Verdict: USER
Proof: Grep for coverage / --cov in .github/workflows/*.yml, pyproject.toml and test/run_tests.py finds nothing; no coverage report exists.
New item:
15. PLANNED (checked 2026-12-11) Idea: a test coverage report, then tests for the riskiest uncovered code.
    Neither continuous integration (CI) nor test/run_tests.py measures coverage today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

### 16 — Faster CI caches
Verdict: DONE
Proof: .github/workflows/ci.yml:18-19 test-times cache in use and "A cached Poetry environment was tried and dropped"; :98 `uses: actions/cache/restore@v4`; commit a840239d (split + test-times cache). The compiled-QML cache was decided against (item text: Qt rejects every entry after a fresh checkout; saving under 1 s).

### 17 — Keep shrinking the large files
Verdict: VALID
Proof: `wc -l` today: gremlin/ui/hardware_profile.py 2478 lines, gremlin/ui/module_model.py 3201 lines (3132 at the 2026-10-12 scrub, so still growing), gremlin/ui/binding_catalog.py 276 lines (done).
New item:
17. PARTLY (checked 2026-12-11) Two UI model files are still very large and module_model.py keeps growing.
    gremlin/ui/hardware_profile.py has 2478 lines and gremlin/ui/module_model.py 3201 lines (3132 on 2026-10-12). gremlin/ui/binding_catalog.py was shrunk (1147 to 276 lines) and is done.
    Proof: `wc -l` on the three files, 2026-12-11.

### 18 — Screenshot tests at several UI scales
Verdict: VALID
Proof: fit tests exist (test/unit/test_main_window_fits.py:114 `_window(tmp_path, 175, "1600")`, :136 at 200; also test_tool_windows_fit.py, test_pages_fit.py, test_ui_scale.py), but Glob `test/**/*screenshot*` finds no screenshot suite. The item's "waits on item 1" no longer applies (item 1 closed, SCALE_MAX stays 200).
New item:
18. PARTLY (checked 2026-12-11) There is no screenshot test suite across UI scales; only fit tests check that windows keep their controls in view.
    Fit tests exist at 175 % and 200 % (test/unit/test_main_window_fits.py, test_tool_windows_fit.py, test_pages_fit.py, test_ui_scale.py). The scale range is 70-200 % (gremlin/ui/ui_scale_option.py SCALE_MAX = 200).
    Proof: Glob test/**/*screenshot* finds no files, 2026-12-11.

### 152 — Trace line when Windows reports displays off or on
Verdict: DONE
Proof: commit 6c10ea03 "Trace: warn when the display reports can't be set up; the snapshot names the hold in effect"; gremlin/screen_saver_mode.py:2718 `def on_display_state(self, on: bool) -> None:`.

### 153 — Trace summary names a hold already in effect
Verdict: DONE
Proof: commit 6c10ea03; gremlin/ui/screen_saver_mode_model.py:435-436 `return "Hold now: none"` / `return f"Hold now: {hold}" + (f" ({program})" if program else "")`.

### 19 — GL-254 viewing a key creates an empty input
Verdict: DONE
Proof: test/unit/test_keyboard_layout.py:401 `def test_viewing_a_key_with_no_actions_creates_no_input(` (guard test named in the item). Not run.

### 20 — GL-257 action_kinds.js keeps its own action-type table
Verdict: VALID
Proof: qml/action_kinds.js:10-18 `var kinds = { "Map to vJoy": "map", ... "Reference": "logic" }` is still a hand-kept table of action names; claude/gap-list.md:414 GL-257 "part done (batch 3): ... action_kinds.js keeps its own table".
New item:
20. OPEN (checked 2026-12-11) qml/action_kinds.js keeps its own hand-written table of action names and kinds instead of taking them from the action plugins (gap GL-257).
    A new action not added to the table falls under "Other" in the right-click Add menu and in Options › Actions › Add Action Menu. The fix is to take the kind from the plugins in one place (with GL-217).
    Proof: qml/action_kinds.js:10 `var kinds = {` with 20 action names written out.

### 21 — GL-260 Condition data and UI mixed
Verdict: VALID
Proof: action_plugins/condition/condition.py:103 `class AbstractCondition(EditNoted, QtCore.QObject):` with Qt properties at :157, :201, :210, :219, :228; claude/gap-list.md:417 GL-260 "Condition split is a redesign (proper process)".
New item:
21. OPEN (checked 2026-12-11) Condition data classes are Qt objects, so the condition's data and its UI are mixed (gap GL-260); separating them is a redesign.
    Merge Axis and Dual Axis Deadzone data were already made free of Qt (batch 3).
    Proof: action_plugins/condition/condition.py:103 `class AbstractCondition(EditNoted, QtCore.QObject):`.

### 22 — write_vjoy / write_xbox refuse writes when no Run is on
Verdict: DONE
Proof: gremlin/modules/output.py:593 `def _sending() -> bool:`, :630 and :1011 `if not _sending():` inside write_vjoy and write_xbox; commit e414d0b3.

### 23 — Renamed stick loses its card size and stack
Verdict: DONE
Proof: gremlin/ui/module_model.py:323 `def _renamed_cards(...)`, :360 `def _carry_renamed_layout(...)`, used at :2518.
