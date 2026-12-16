# To-do

Only valid concerns are tracked here (user, 2026-12-11: "I want to track only valid concerns"). Every item was checked against the code on 2026-12-11; finished, stale and invalid items were removed, each with its verdict and proof, to `claude/audits/2026-12-11-todo-audit/` (the old list is `todo-before-audit.md` there).

**Format** (checked by `test/unit/test_todo_items_have_proof.py`): each item starts `N. STATUS (checked YYYY-MM-DD) concern`, STATUS one of OPEN, PARTLY, PLANNED, PARKED, HANDS-ON; OPEN and PARTLY items have an indented `Proof:` line (file:line, commit or failing test); PLANNED, PARKED and HANDS-ON items have an indented `Kept:` line saying whose choice it is. Numbers are never reused; a new item takes the next number after the highest. When an item is done, remove it and say in the commit what fixed it.

| Status | Items |
|---|---|
| OPEN | 11 |
| PARTLY | 6 |
| HANDS-ON | 2 |
| PLANNED | 14 |
| PARKED | 11 |
| Total | 44 |

## Open concerns

17. PARTLY (checked 2026-12-11) Two UI model files are still very large and module_model.py keeps growing.
    gremlin/ui/hardware_profile.py has 2478 lines and gremlin/ui/module_model.py 3201 lines (3132 on 2026-10-12). gremlin/ui/binding_catalog.py was shrunk (1147 to 276 lines) and is done.
    Proof: `wc -l` on the three files, 2026-12-11.

18. PARTLY (checked 2026-12-11) There is no screenshot test suite across UI scales; only fit tests check that windows keep their controls in view.
    Fit tests exist at 175 % and 200 % (test/unit/test_main_window_fits.py, test_tool_windows_fit.py, test_pages_fit.py, test_ui_scale.py). The scale range is 70-200 % (gremlin/ui/ui_scale_option.py SCALE_MAX = 200).
    Proof: Glob test/**/*screenshot* finds no files, 2026-12-11.

20. OPEN (checked 2026-12-11) qml/action_kinds.js keeps its own hand-written table of action names and kinds instead of taking them from the action plugins (gap GL-257).
    A new action not added to the table falls under "Other" in the right-click Add menu and in Options › Actions › Add Action Menu. The fix is to take the kind from the plugins in one place (with GL-217).
    Proof: qml/action_kinds.js:10 `var kinds = {` with 20 action names written out.

21. OPEN (checked 2026-12-11) Condition data classes are Qt objects, so the condition's data and its UI are mixed (gap GL-260); separating them is a redesign.
    Merge Axis and Dual Axis Deadzone data were already made free of Qt (batch 3).
    Proof: action_plugins/condition/condition.py:103 `class AbstractCondition(EditNoted, QtCore.QObject):`.

55. OPEN (checked 2026-12-11) Undo Delete Mode puts back a deleted mode's own Change Mode action with a mode name that was renamed after the delete, so the action points at a mode that no longer exists.
    The recovery copy of unsaved edits (04 S94) that this item started with is built (gremlin/profile_recovery.py); only this edge case is left.
    The delete keeps a snapshot of each input (ModeHierarchy.delete_mode) and restore_mode puts that snapshot back as it was; a later rename_mode does not update the snapshot.
    Map: page 04 gap 22.
    Proof: gremlin/profile.py:2510-2511 `profile.put_input(device_id, input_type, input_id, name, snapshot)` puts the snapshot back as it was; gremlin/ui/profile.py:934-943 `_rename_in_deletes` updates only the memo's parent and children, not the snapshots (code reading, no test).

131. PARTLY (checked 2026-12-11) Fifteen smoke-based test files still cut the smoke output to its last characters on failure instead of using the shared explain helper, so a CI failure in them may not explain itself.
    The shared helper test/smoke_report.py explain() exists and 213 test files use it.
    Still cutting: test/journeys/_harness.py, test/unit/test_control_api_windows.py, test_device_image_e2e.py, test_device_photo_e2e.py, test_device_photo_render.py, test_final_01.py, test_leaks.py, test_load_and_rename_safety.py, test_memory_release.py, test_planes_print.py, test_print_export_window.py, test_sensitivity_window_e2e.py, test_tray_memory.py, test_tray_window_sync.py, test_window_trace.py (all under test/unit/ except the first).
    Proof: test/unit/test_control_api_windows.py:304 `assert lines, (done.returncode, done.stdout[-2000:], done.stderr[-4000:])`.

137. OPEN (checked 2026-12-11) The glossary guard still skips qml/help and qml/tester, which hold old wording slips, so new slips there go unnoticed.
    The skip list is `_NOT_CHECKED_YET` in test/unit/test_glossary_words.py:65.
    Seen today: "centre" at qml/help/tools.js:833 and qml/tester/CompactCard.qml:84; "centred" at qml/help/device_bindings_actions.js:659. The guard will list the rest (including "Gremlin" alone) once the skip list is emptied.
    The name "Gremlin Input Tester" needs a glossary exception first (qml/help/tools.js:414, :446).
    Fix the words, then empty the skip list.
    Proof: test/unit/test_glossary_words.py:65 `_NOT_CHECKED_YET = {"qml/help", "qml/tester"}`.

146. OPEN (checked 2026-12-11) Help explains how to add a script to a profile but has no topic on writing one (decorators, the gremlin imports, an example).
    Upstream's docs site has none either (claude/audits/2026-11-23-script-examples/).
    Proof: qml/help/options_profile.js:357 `title: "Add scripts to a profile"` and :398 `title: "When a script can't load"` are the only script topics; no qml/help/*.js file mentions `import gremlin` or a decorator.

147. OPEN (checked 2026-12-11) VirtualInputVariableModel.label in gremlin/ui/script.py still returns the placeholder text "Bla 123".
    qml/ScriptConfiguration.qml:134 and :264 read `modelData.label`; check whether either delegate is fed this model before choosing between removing the property and giving it a real label.
    Proof: gremlin/ui/script.py:415 `return "Bla 123"`.

150. PARTLY (checked 2026-12-11) We already use upstream's dill2.dll (renamed dill.dll, 4951df66), but not upstream's 5958aed8 change that calls DILL.shutdown() at exit so DILL's event thread stops before the program ends.
    The upstream audit row (claude/audits/2026-11-24-upstream-since-fork/commits-2.md:19) wrongly says dill2 is missing; only the shutdown call is.
    A dill2 change touches the device-input layer, so it needs the user's go and a live device test.
    Proof: no `shutdown` or `atexit` in dill/__init__.py; joystick_gremlin.py:344 shutdown_cleanup does not call DILL.shutdown.

156. OPEN (checked 2026-12-11) test_rig_editor_golden fails five picture comparisons on this PC only (CI passes them).
    The pictures and counts (limit 50): session_r-menu-chip 2504, menu-chip-style-open 2559, transform-flipped 1754, picture-crop-reset 1064, styles-applied 1788. The counts are the same on the 1.1.2 code (c220fd2e), so a PC difference (fonts, font or Qt drawing setting, a Windows update; unverified) is more likely than a code change.
    Next: compare one failing picture with its golden (text, edges or colours), find what differs on this PC, then fix the test setup or the PC setting.
    Proof: single run 2026-12-11 with a temp USERPROFILE: 5 failed, 26 passed, the five counts above unchanged (test/unit/test_rig_editor_golden.py:256).

164. OPEN (checked 2026-12-11) Several on-screen words break the program's own wording rules (US spelling, the glossary, Title Case).
    (Numbered 0n before 2026-12-11.)
    UK spelling: "favourites" in the Device Map Options description (gremlin/ui/device_map_options.py:112), and the Favourites menu and "Favourites shown" option named in Help.
    Glossary: "Fit to Photo Frame" (qml/DialogDeviceMappingEditor.qml:3562); the glossary says picture.
    Capitals: "Turn group", "Turn together" (qml/rig_menu.js:891), "Paint format" (qml/rig_menu.js:784), and the right-click "Delete leader" (qml/rig_menu.js:409) against the Leader menu's "Delete Leader" (qml/rig_commands.js:293).
    The Options row "Reset card sizes" against its button "Reset All Card Sizes" (qml/OptionStatusCards.qml:28).
    "By Your Name" (qml/control_menu.js:149); the glossary says it is not renamed yet.
    The glossary itself writes "grey"/"greyed" and "centred" (claude/glossary.md:69, :82).
    Proof: the quoted lines above, read 2026-12-11.

165. OPEN (checked 2026-12-11) Help leaves out facts that the 2026-11-22 Help rewrite could not confirm.
    (Numbered 0o before 2026-12-11.)
    What Bidirectional and Prefer Center do; whether keys added on the Keyboard page are ticked automatically; the Appearance sections Shown, List and Text; whether Esc keeps an edited Library description; the HidHide technical table against HidHide 1.5.230; whether TouchOSC replies on its sending port.
    Each needs a check in the code or the running program before Help can state it.
    Proof: qml/help/device_bindings_actions.js:725 only says "Bidirectional and Closest to Center are also offered", with no explanation.

168. OPEN (checked 2026-12-11) Raw XML kept as is (an unknown action, an unreadable macro step) gains two blank indented lines per tag on every load and save, so the file grows without limit; its meaning is unchanged.
    Found by the Rust port golden corpus (B3-PROFILE). test/unit/test_golden_profile.py pins it: test_raw_xml_grows_only_in_white_space, and the raw_xml.xml byte test is xfail(strict) so it flags when fixed.
    Proof: test/unit/test_golden_profile.py:81 and :103, 2026-12-11.

196. PARTLY (checked 2026-12-14) **FULLCHECK-FIX-BATCH** (built in fu24-fc-batch, live re-test pending; open: OSC last seen follows uptime in test mode, 09 OSC-LAST-SEEN-UPTIME-TEST-MODE) Fixes approved from the full functional check, batch fu24-fc (building): empty condition saved, Library rename of a folder-only device (reopened), History old name, second module folder after restart, script path, OSC last seen and release at Stop, About R2, Esc on error dialog, Library status bar and Undo wording, Auto Mapping "1 inputs", first-start History entries, log errors, API devices reply and Delete Device dialog name.
    19 gaps on pages 01-10 of the program map, each marked approved 2026-12-14, fix batch fu24-fc (building).
    Proof: claude/audits/2026-12-14-full-check/README.md (Decisions with the user).

## Hands-on checks (the user)

5. HANDS-ON (checked 2026-12-11) The person-only checks from the 2026-10-07 hands-on run are still to be done by the user.
    They are the "Needs a person" sections of each file in claude/hands-on-results/ (real sticks, sound, native dialogs, network and update, a fresh exe). The program-run part (247 rows) and its fixes and decisions (old 5a, 5b) were done 2026-10-07.
    Kept: only the user can run them on real hardware.

197. HANDS-ON (checked 2026-12-14) Voice Settings (and the Device Map options built in the same batch) are still marked "live check pending" on the map; the user will test them.
    Voice Settings (01 S202 rows, 05 S182, 09 S181-S193, 14 voice rows) and the Device Map Options sub-options Press to find / Filter the pool (07, near line 72), built 2026-12-13 (NF-BUILD). Only the Kokoro download and playback is recorded as tried. User, 2026-12-14: "Ill test the voice settings later. put on the to do". When tested, the lead clears the "live check pending" marks on those pages.
    Proof: claude/audits/2026-12-14-prerelease-map-check.md lists the pages still marked "live check pending".
    Kept: only the user can test the voices by ear (user's choice, 2026-12-14).

## Planned features and ideas (need the user's decisions)

6. PLANNED (checked 2026-12-11) Idea: a Problems panel that shows the rule checks' findings in the app (unused actions, missing Logical controls, damaged module files, two inputs on one vJoy output), each with Go to.
    The checks exist in gremlin/validate.py (profile, device folders, Run leftovers) but no window or page uses them today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

10. PLANNED (checked 2026-12-11) Idea: copy a mode, or an input's bindings, from another profile.
    Nothing like it exists in the program today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

15. PLANNED (checked 2026-12-11) Idea: a test coverage report, then tests for the riskiest uncovered code.
    Neither continuous integration (CI) nor test/run_tests.py measures coverage today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

29. PLANNED (checked 2026-12-11) **GL-186** New draw shapes for the Device Mapping Editor: Plus, Radial ring and Named Card.
    They are not in the Draw shape list today (`qml/rig_menu.js` `_SHAPES`); the map describes them as SH1-SH3 on page 07.
    Kept: a planned feature waiting for the user's go and decisions (map 07 SH1-SH3, "planned").

106. PLANNED (checked 2026-12-11) Should a Layers kind filter in the Device Mapping Editor also hide the folded Background row, which today always shows?
    Today qml/rig_layers.js:899-900 pushes the Background row in Foreground mode whatever kinds the filter has ticked (spec 07 S120 describes the row but not its filter behaviour).
    The rest of item 106 (device folders, planes, questions a, c, d, e, and the spec wording) is built or closed; the one-time code OT-2 and OT-2b is tracked in item 109.
    Kept: the user's decision (one of the "Planes, open for the user" questions from 2026-10-11).



166. PLANNED (checked 2026-12-11) Idea: a "Racing wheel" vJoy device type with Steering, Accelerator and Brake, so driving games accept vJoy as a wheel.
    (Numbered 0g before 2026-12-11.)
    Needs vJoy 2.2.2.0 and the axes on the Simulation Controls page, which only the unmerged njz3/vJoy pull request #30 does (vJoyConf GUI only; vJoyConfig still swaps throttle and aileron). We would write the descriptor ourselves or ship the fork's unsigned vJoyConf.exe.
    First step when wanted: a test-machine check that Windows reports it as a wheel. Details: claude/audits/2026-11-22-vjoy-new-axes/issue30.md, users.md, njz3.md.
    Kept: the user's idea (2026-11-22: 1a, idea only).

167. PLANNED (checked 2026-12-11) Force feedback: games would send effects to vJoy and the program would pass them to a real device.
    (Numbered 0f before 2026-12-11.)
    The program has no force feedback today (the only mention is vJoyConfig's report format, gremlin/driver_jobs.py:493). vJoy 2.2 supports several effects at once (100 slots).
    Kept: the user's choice (2026-11-22: 16c, to-do only).
191. PLANNED (checked 2026-12-13) **MODE-VIEW** Showing what a mode or modifier button does (discussion 2026-12-13, future feature). Today a modifier is Change Mode › Temporary (or a Condition); while a Run is on, the Mode box, Device Bindings and the Device Mapping Editor's labels (Follow the Program) follow the running mode (04 S51, 07 S71). Ideas: (1) preview another mode's labels on the stick picture without running (hold a preview key or hover the modifier's binding); (2) show the shifted action as a small second line under each label, like a keyboard's shifted legend; (3) a live "now active" strip or Home card with the current mode and the held modifier; (4) a behaviour test that holds a Temporary Change Mode during a Run and checks the views swap (not yet checked live in the Rust program).
    Kept: the user's choice (2026-12-13: "lets put it on a todo list"; record only, no spec or code until the user starts it).

193. OPEN (checked 2026-12-13) **LOOK-CACHE-FLAKE** `backends::hardware_host::tests::the_qt_cases_match_python` (case the_look_cache_keeps_twelve) failed once inside the full qt_base `gremlin_ui --lib` run in batch NF2-BUILD (one kept cache file differed: 0599b621…:113 instead of 64149cbf…:116) and passed alone 3 of 3. Likely the keep-the-newest-twelve order depends on file times that tie under load. Fix: make the test (or the cache) order by a value that cannot tie. Not caused by the NF2 features (hardware_host untouched).
    Proof: batch NF2-BUILD run of `gremlin_ui --lib` (qt_base), 2026-12-13: one kept cache file differed in `backends::hardware_host::tests::the_qt_cases_match_python` (the_look_cache_keeps_twelve); record only until the user starts it.

170. PLANNED (checked 2026-12-13) **J3-GATE-DIFFERENCES** At the J3 gate show the user the differences list (`claude/audits/rust-port-differences.md`): D31 (open question) and the accepted rows with no date, D29, D32, D33, D74 and D87.
    Also the open-ended differences of table 2 marked for review at the gate (D105 Symmetric read, D106 Logical Device value object, D104 playing-thread ids, and the rest).
    Kept: the user's choice at the J3 gate; nothing is accepted until the user says so.

171. PLANNED (checked 2026-12-13) **J3-HYBRID-DELETE** The hybrid delete list (`claude/plans/rust-port-hybrid-delete-list.md`) has 4 questions for the user before anything is deleted.
    Kept: the user's choice at the J3 gate; nothing is deleted until answered.

172. PLANNED (checked 2026-12-13) **RUST-APPROVED-BUILDS** Builds the user approved on 2026-12-13 and that are not built yet: the hook feeds (HOOK-FEEDS, claude/plans/rust-port-hook-feeds.md, decisions 1-6), the mode lock (04 S49, D-04-NO-MODE-EDITS-RUNNING, MODE-LOCK), and Load Profile through the main window (D-04-LOAD-VIA-WINDOW, TMP-760).
    The refusal message's exact words for the mode lock are still open for the user (the message follows the existing running note).
    Kept: approved by the user 2026-12-13 (questions 1-8, 10); waits for build slots.

195. PLANNED (checked 2026-12-14) **RESET-NAME** New feature (New features batch, D-NEW-RESET-NAME): "Reset name" in the Device Library's right-click menu under Rename… (F2) for a renamed device.
    Kept: the user's decision 2026-12-14 (2b, 5a, 6a, 7a); spec page 10.

199. PLANNED (checked 2026-12-15) **GUI-IDLE-WHEN-HIDDEN** Stop the live screen updates while nobody can see them: none while the main window is minimized or in the tray, and only for the page in view (at screen speed) while it is shown.
    Measured on 2.0.2 (claude/audits/2026-12-15-rust-size-speed.md): moving two sticks costs about 20 % of one core, 8.7 % of it on the main thread, and minimizing saved only about 2 %. The pages are already unloaded in the tray (01 S87), but the input pump still hands every input to each follower of the module feed (`follow_module_events`: native/crates/app/src/program_screens.rs, modules_feed.rs, layout_pages/install.rs, shell/program.rs).
    First step: measure the main thread with the window minimized and each follower's share. Must keep working while hidden: the Run and its outputs, the tray icon, notices, Screen Saver Mode, and any tool window still open (for example the vJoy Viewer). On showing the window, its live values are read again at once, so nothing stale shows. Needs spec lines (01, 03) before code.
    Kept: the user's idea, 2026-12-15 ("if the window is minimized, can we not just stop updating the gui"); to be built only on the user's word.

200. PLANNED (checked 2026-12-15) **AUTO-HELP** New feature (New features batch): automatic help on the Device Bindings page and in the action editors.
    Came up with gripe 116: in a Reference, picking an action isn't enough, you must also press Share or Duplicate, and nothing on screen says so. For now that is in Help only (topic Reference). What "auto help" shows, where and when is not designed yet: bring the user a plan with pictures first, and keep their earlier wish in mind that no notes are added to windows.
    Kept: the user's idea, 2026-12-15 ("log as a new feature an auto help in the bindings and action editor. but for now we will document it in the help"); to be built only on the user's word.

## Parked (the user's choice)

198. PARKED (checked 2026-12-15) **LABELS-TIMER-RACE** When an action is changed while the program is busy, the Device Mapping Editor's labels can refresh one extra time; the final labels are correct.
    An unfinished fix from 2026-12-12 (with its tests) is kept in claude/plans/patches/device-map-labels-timer.patch, made against 1f5bef580. It changes the labels timer in native/crates/ui/src/hardware_profile_model.rs (`bindings_changed`) so a late tick is dropped; its Python test file no longer exists, so the test must be written in Rust.
    Kept: the user agreed on 2026-12-15 to keep the fix as a patch and not build it now, when the old worktrees were deleted.

- **Python program's own known gaps, after the Rust port** (user, 2026-12-11: "we will do it after the port is complete"): the open items in section 10 of program-map pages 01-13 (about 100 by a rough keyword count on 2026-12-11) are not worked during the port; Python stays the reference and the Rust port copies its behaviour. When the port is complete, triage them (page, effect, effort from timings.md) and fix the chosen ones in Rust.

13. PARKED (checked 2026-12-11) Startup time: load rarely used pages on first open, with a startup-time test.
    Measured before shelving (off-screen): window built and drawn about 0.9 s after start-up begins, the whole process about 2.0 s with an empty profile; the user's 386 KB profile about 0.92 s / 2.1 s. Removing single parts of Main.qml changed it by less than run-to-run noise. HidHide and the keyboard and mouse hooks were not measured.
    Kept: the user's choice (shelved by the user 2026-10-07).

39. PARKED (checked 2026-12-11) PySide6 is held below 6.12 because 6.12.0 crashed 24 off-screen program tests on CI (access violation) and changed menus; the cause is not fixed.
    `pyproject.toml` pins `PySide6 = ">=6.8, <6.12"` (717f5420). The study in claude/audits/2026-10-12-pyside-612.md points at Qt 6.12's separatorsCollapsible for the menus and lists Keyboard-page crash candidates. CI runs 37754952665 show the failures.
    Kept: the user's choice of 2026-10-12 ("2a": stay pinned below 6.12, no 6.12 trial now).

115. PARKED (checked 2026-12-11) Program code that only tests use is still in place and should move out in a later clean-up.
    Profile.bind_devices (gremlin/profile.py:1573), Profile.remove_unused (:965), plugin_manager.create_instance (gremlin/plugin_manager.py:119; check the scripting spec first, user scripts may call it), module_file.start_fresh (gremlin/modules/module_file.py:149) and Script.get_variable (gremlin/user_script.py:895).
    config.init_calibration and set_calibration stay (03 S111).
    The plan: move their tests to the program paths, then remove the functions.
    Kept: the user's choice: "115, will be later" and "leave the code as is for now. keep a record, but do not remove. I have one other person testing, so I need to keep the code for him." (2026-10-12).

143. PARKED (checked 2026-12-11) Should History record only devices and their configuration (profiles, modules, Device Library, Device Maps, HidHide device settings), with program preferences saved but not recorded?
    The sorted list was given in the chat of 2026-11-20 07:35. No spec or code until the user decides.
    Kept: the user's choice (2026-11-20: "lets go back one step. Im not ready to sort though this.").

149. PARKED (checked 2026-12-11) Upstream moved to Python 3.14; study our move from Python 3.13 after the upstream batches (PySide6 6.11.2, the other half of the original item, is already what we use).
    Today: pyproject.toml:15 `python = ">=3.13, <3.14"`; poetry.lock:898 PySide6 `version = "6.11.2"`.
    Background: claude/audits/2026-11-24-upstream-since-fork/.
    Kept: the user's choice to record it for later (2026-11-23: "26 and 27 can be added to the todo").

151. PARKED (checked 2026-12-11) A converter for old Joystick Gremlin R13 scripts (imports, decorator names, user_plugin argument order and .value, hat pairs to HatDirection; comments on lines it cannot convert; never changes the original).
    Upstream has none (only three documented edits). Plan background: claude/plans/older-scripts-compat.md.
    Kept: the user's choice (2026-11-23: "we wont add a converter for now, put that as a todo").

155. PARKED (checked 2026-12-11) Screen Saver Mode could switch devices off automatically, with no choosing of devices.
    It would check which devices never go quiet right before each power-off and switch them off; the list would be read-only; virtual devices and Wake PC-ticked devices never. It also covers Refresh Devices dropping a listed device it can't find (S27, S35).
    It would change page 12 statements S12, S21, S25, S27, S35, S37 and S40. Owner: page 12.
    Kept: the user's choice (2026-11-24: "lets park it for now.. we will keep it as it is").

161. PARKED (checked 2026-12-11) In setup, the required Visual C++ Runtime row shows unticked because Inno's check list derives a parent's tick from its unticked child row.
    (Numbered 0b before 2026-12-11.)
    The runtime is still installed when missing; only the tick looks wrong. The layout is in installer/gremlin_platforms.iss (FillDriverList, the two AddCheckBox calls at levels 0 and 1; KeepRuntimeTicked does not change what Inno shows). Gap RUNTIME-ROW-1, program map 01.
    Offered fix: two separate rows, the runtime ticked and greyed, the child's text indented.
    Kept: the user's choice (2026-11-21: "no" to fixing it now, leave it for now).

162. PARKED (checked 2026-12-11) Three vJoy 2.2.2.0 points from the compatibility study are kept in mind, not scheduled.
    (Numbered 0d before 2026-12-11.)
    Devices made outside the program with 2.2's new axis types may be left out, because start-up matching (gremlin/device_initialization.py, the axes/buttons/hats triple) uses dill's axis count, which may not match what Windows counts (not checked on hardware).
    vJoyConfig.exe is optional in vJoy's installer; when it is missing, gremlin/driver_jobs.py read_devices returns an empty list and setup and Tools › Drivers give no clear reason.
    vJoy 2.2.2.0's own open issues: installer hangs on some Windows 11 PCs (#1, #9, #10), the DllX64Location registry value not written (#7), all devices sharing one hardware ID (#4).
    Study: claude/audits/2026-11-21-vjoy-22-compat/.
    Kept: the user's choice (2026-11-22: 15a, record only).

163. PARKED (checked 2026-12-11) Support for vJoy 2.2's 8 new axis types (Wheel, Accelerator, Brake, Clutch, Steering, Aileron, Rudder, Throttle) is parked after study.
    (Numbered 0e before 2026-12-11.)
    Sixteen axes on one vJoy device don't reach games (DirectInput has 8 places), no other remapper offers them, and driver 2.1.9 can't make them. The program's axis table (gremlin/axis_names.py, used by gremlin/drivers.py VJOY_AXES) has the 8 original axes only.
    Study: claude/audits/2026-11-22-vjoy-new-axes/ (README.md first) and claude/audits/2026-11-21-vjoy-22-compat/.
    Kept: the user's choice (2026-11-22: 1a, parked after study).
190. PARTLY (checked 2026-12-13) **RUST-FULL-AUDIT** Code audit (3 parts), window audit and behaviour walk (3 parts) done 2026-12-13 (user: "do the behaviour audit and code audit"); the real-mode soak is the user's own (D-AUDIT-NO-SOAK). Every finding was fixed in batch 9 (fu21-b9); closes when batch 9 is green and merged. Plan: claude/plans/rust-port-full-audit.md.
    Proof: claude/audits/2026-12-13-code-audit-A.md, -B.md, -C.md, 2026-12-13-window-audit.md, 2026-12-13-behaviour-walk-A.md, -B.md, -C.md; fixes on page 14 (F-*, W-*, OSC-*, FX*).
