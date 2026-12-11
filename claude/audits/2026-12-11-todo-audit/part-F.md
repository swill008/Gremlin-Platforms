# To-do audit, part F (agent TODO-F, 2026-12-11)

Range: claude/todo.md top-level items 131-158 (lines 641-666), items 159 and 160
(named in the brief; they sit at todo.md lines 166-167), and the un-numbered or
sub-listed content of "## Notes kept for reference", "## Done",
"## Working standard (pointer)" and "## D-NEXTLIST-1" (lines 556-628).
Items 152-155 (todo.md lines 71-122) and the numbered items 107-130 inside
lines 554-640 are outside this part. Numbers 152-155 do not appear in
lines 641-666; the file ends at item 158.

All checks were read-only (git, grep, gh) except three single targeted pytest
runs (items 156-158) with USERPROFILE set to a temporary folder.

## Numbered items 131-160

### 131 — Smoke output cut on failure in many test files
Verdict: VALID
Proof: The shared helper now exists: test/smoke_report.py:62 `def explain(` ("Why a smoke run failed: exit code, head and tail of stdout and stderr, and the file ... with the full output"), added in 571208b9 "Reliability batch: CI leak, device arrows, crash and hang causes, test messages", and 213 test files import smoke_report. But 15 files still cut the output with `stdout[-N:]` / `stderr[-N:]`, for example test/unit/test_control_api_windows.py:304 `assert lines, (done.returncode, done.stdout[-2000:], done.stderr[-4000:])` and test/unit/test_device_image_e2e.py:66 `assert lines, stdout[-1500:] + stderr[-1500:]`.
New item:
131. PARTLY (checked 2026-12-11) Fifteen smoke-based test files still cut the smoke output to its last characters on failure instead of using the shared explain helper, so a CI failure in them may not explain itself.
    The shared helper test/smoke_report.py explain() exists and 213 test files use it.
    Still cutting: test/journeys/_harness.py, test/unit/test_control_api_windows.py, test_device_image_e2e.py, test_device_photo_e2e.py, test_device_photo_render.py, test_final_01.py, test_leaks.py, test_load_and_rename_safety.py, test_memory_release.py, test_planes_print.py, test_print_export_window.py, test_sensitivity_window_e2e.py, test_tray_memory.py, test_tray_window_sync.py, test_window_trace.py (all under test/unit/ except the first).
    Proof: test/unit/test_control_api_windows.py:304 `assert lines, (done.returncode, done.stdout[-2000:], done.stderr[-4000:])`.

### 132 — Device arrows dead end on the Logical Device page
Verdict: DONE
Proof: The item already says DONE (batch M, ARROWS; 01 S58b, D-01-ARROWS-CYCLE); commit 571208b9 "Reliability batch: CI leak, device arrows, crash and hang causes, test messages; ..."; claude/program-map/01-app-shell.md:428 "S58b The title's ‹ › arrows step through the input cycle (sticks, Keyboard, OSC, Logical Device), wrapping at the ends."

### 133 — Deferred Qt work left by earlier tests (full-run crashes)
Verdict: DONE
Proof: The item already says DONE (batch O: L133-A/B fixed the fixtures; the guard moved after fixture teardown). The per-test flush is in place: test/conftest.py:450 `QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)` (and :669); commit 571208b9 "Reliability batch: CI leak, device arrows, crash and hang causes, ...".

### 134 — Input Tester button brings an open tester to the front
Verdict: DONE
Proof: The item already says DONE with the user's words: "input tester is fixed now. tested it" (2026-10-12).

### 135 — OSC card line flood test failed once under full-run load
Verdict: STALE
Proof: One failure in a full run on 2026-10-12 (seed 570729), 3 of 3 passes alone; no recurrence found since: the last 15 CI runs (`gh run list --workflow ci.yml --limit 15`) name no failure of test_osc_card_line_e2e, and the test file has not changed since bb89aebd. The throttle owner is gremlin/ui/osc_card_status.py:23 `THROTTLE_MS = 250`. The "two updates per tick" idea was never verified. Last evidence: the 2026-10-12 full run.

### 136 — Release workflow moved to action-gh-release v3
Verdict: DONE
Proof: .github/workflows/release-exe.yml:115 `uses: softprops/action-gh-release@v3` (1c18fd3d "Release workflow: softprops/action-gh-release v3 (Node 24)"). The release runs since then succeeded (47717755983 on 2026-12-06, 45597527409, 45046223520) and release Gremlin-Platforms-R2-1.1.3 holds its files (R1 and R2 Setup.exe, R2 zip); a grep of run 47717755983's log for "Node.js 20" / "node 20" finds nothing.

### 137 — Glossary guard skips qml/help and qml/tester
Verdict: VALID
Proof: test/unit/test_glossary_words.py:65 `_NOT_CHECKED_YET = {"qml/help", "qml/tester"}` is still in place, and wording slips remain in those folders, for example qml/help/tools.js:833 `a hat pushed off centre` and qml/tester/CompactCard.qml:84 `return h < 0 ? "centre" : h + "°"`. The item's own line numbers are out of date.
New item:
137. OPEN (checked 2026-12-11) The glossary guard still skips qml/help and qml/tester, which hold old wording slips, so new slips there go unnoticed.
    The skip list is `_NOT_CHECKED_YET` in test/unit/test_glossary_words.py:65.
    Seen today: "centre" at qml/help/tools.js:833 and qml/tester/CompactCard.qml:84; "centred" at qml/help/device_bindings_actions.js:659. The guard will list the rest (including "Gremlin" alone) once the skip list is emptied.
    The name "Gremlin Input Tester" needs a glossary exception first (qml/help/tools.js:414, :446).
    Fix the words, then empty the skip list.
    Proof: test/unit/test_glossary_words.py:65 `_NOT_CHECKED_YET = {"qml/help", "qml/tester"}`.

### 138 — Hold Esc to stop recording (hands-on)
Verdict: DONE
Proof: The item already says DONE with the user's words: "ok, this has been fixed" (2026-10-26).

### 139 — Installer close patch (quit request to the tray window)
Verdict: DONE
Proof: The item already says DONE (tried 2026-11-16 05:02 on the user's PC: quit request taken, program closed and restarted by the installer).

### 140 — Tool windows reopen on a screen that is off
Verdict: DONE
Proof: The item already says DONE (2026-11-19, built, S145) with the user's design choice quoted.

### 141 — "Updated — now x.y.z" banner with What's new
Verdict: DONE
Proof: The item already says DONE (2026-11-20; 1a2c8547, 5088de92, 137aacf4, 211ef989, c2247322; S183). The upstream audit also notes "Already have our own (gremlin/whats_new.py, 01 S183)" (claude/audits/2026-11-24-upstream-since-fork/commits-2.md:22).

### 142 — Screen Saver Mode disables devices before displays off
Verdict: DONE
Proof: The item already says DONE (2026-11-20, c93448ce, S21; tested on the user's PC: no freeze, 1 wake).

### 143 — Should History record only devices and their configuration
Verdict: USER
Proof: The user parked the question: "lets go back one step. Im not ready to sort though this." No spec or code change was found for it.
New item:
143. PARKED (checked 2026-12-11) Should History record only devices and their configuration (profiles, modules, Device Library, Device Maps, HidHide device settings), with program preferences saved but not recorded?
    The sorted list was given in the chat of 2026-11-20 07:35. No spec or code until the user decides.
    Kept: the user's choice (2026-11-20: "lets go back one step. Im not ready to sort though this.").

### 144 — OT-6: R1-named installer copy on each release
Verdict: USER
Proof: Still in place: .github/workflows/release-exe.yml:96 `# ONE-TIME (tracker OT-6): R1-named copy so R1 1.0.39 updates itself; remove when the user says.`; release 1.1.3 still carries Gremlin-Platforms-R1-1.1.3-Setup.exe.
New item:
144. PARKED (checked 2026-12-11) One-time code OT-6 publishes an R1-named installer copy with every release so R1 1.0.39 can update itself.
    Where: .github/workflows/release-exe.yml:96, marked `ONE-TIME (tracker OT-6)`.
    Kept: the user's choice; remove only when the user says (user decision 2026-11-20, release "Gremlin-Platforms R2 1.1.0").

### 145 — OT-7: remove the old R1 Start menu entry
Verdict: USER
Proof: Still in place: installer/gremlin_platforms.iss:3701 `{ ONE-TIME (tracker OT-7): remove the R1 Start menu entry left by older installs }`.
New item:
145. PARKED (checked 2026-12-11) One-time code OT-7 in the installer removes the R1 Start menu entry left by older installs.
    Where: installer/gremlin_platforms.iss:3701, marked `ONE-TIME (tracker OT-7)`.
    Kept: the user's choice; remove only when the user says (2026-11-20).

### 146 — Help has no topic on writing scripts
Verdict: VALID
Proof: The only script topics in Help are qml/help/options_profile.js:357 `title: "Add scripts to a profile"` and :398 `title: "When a script can't load"` (plus OSC's qml/help/osc.js:733); no Help file mentions a decorator, `import gremlin` or `def ` (grep count 0 in every qml/help/*.js).
New item:
146. OPEN (checked 2026-12-11) Help explains how to add a script to a profile but has no topic on writing one (decorators, the gremlin imports, an example).
    Upstream's docs site has none either (claude/audits/2026-11-23-script-examples/).
    Proof: qml/help/options_profile.js:357 `title: "Add scripts to a profile"` and :398 `title: "When a script can't load"` are the only script topics; no qml/help/*.js file mentions `import gremlin` or a decorator.

### 147 — Dead placeholder VirtualInputVariableModel.label
Verdict: VALID
Proof: gremlin/ui/script.py:413-415 `@QtCore.Property(str, notify=changed)` / `def label(self) -> str:` / `return "Bla 123"` is still there. qml/ScriptConfiguration.qml:134 and :264 read `modelData.label`, so whether any delegate shows this model's label must be re-checked before deleting (the item said "no QML reads it"; checked then only for the vjoy delegate).
New item:
147. OPEN (checked 2026-12-11) VirtualInputVariableModel.label in gremlin/ui/script.py still returns the placeholder text "Bla 123".
    qml/ScriptConfiguration.qml:134 and :264 read `modelData.label`; check whether either delegate is fed this model before choosing between removing the property and giving it a real label.
    Proof: gremlin/ui/script.py:415 `return "Bla 123"`.

### 148 — Map README totals disagree with the table
Verdict: DONE
Proof: claude/program-map/README.md:119 `| **Total** | | **1548** | **183** | **597** (+ page 10) | |`; the rows at :107-118 add up to exactly S 1548, Q 183, gaps 597 (summed by hand today). Map audit commit a8bb5fca "Map audit against the code; next features recorded ...". The general full map check before each release stays in CLAUDE.md rule 6.

### 149 — Upstream moved to Python 3.14 and PySide6 6.11.2
Verdict: USER
Proof: Half of it is already met: poetry.lock:897-898 `name = "pyside6"` / `version = "6.11.2"`, and today's test runs report "PySide6 6.11.2 -- Qt runtime 6.11.2". Python is still 3.13: pyproject.toml:15 `python = ">=3.13, <3.14"` (test runs: "Python 3.13.15"). The user asked only to record it ("26 and 27 can be added to the todo").
New item:
149. PARKED (checked 2026-12-11) Upstream moved to Python 3.14; study our move from Python 3.13 after the upstream batches (PySide6 6.11.2, the other half of the original item, is already what we use).
    Today: pyproject.toml:15 `python = ">=3.13, <3.14"`; poetry.lock:898 PySide6 `version = "6.11.2"`.
    Background: claude/audits/2026-11-24-upstream-since-fork/.
    Kept: the user's choice to record it for later (2026-11-23: "26 and 27 can be added to the todo").

### 150 — Upstream's dill2.dll change
Verdict: VALID
Proof: Half done. dill2 itself is in: dill/PROVENANCE.md "`dill/dill.dll` is upstream Joystick Gremlin's **dill2.dll** ("DILL v2.0"), renamed", commit 4951df66 "DirectInput reader: R16's dill2 for both programs, loaded only from our folder; licences shipped" (2026-10-10). The upstream audit's statement "dill/ has only dill.dll" (commits-2.md:19) missed this. Still missing: upstream 5958aed8's `DILL.shutdown()` at exit; grep for `shutdown` / `atexit` in dill/__init__.py finds nothing, and joystick_gremlin.py shutdown_cleanup (:344) does not call it.
New item:
150. PARTLY (checked 2026-12-11) We already use upstream's dill2.dll (renamed dill.dll, 4951df66), but not upstream's 5958aed8 change that calls DILL.shutdown() at exit so DILL's event thread stops before the program ends.
    The upstream audit row (claude/audits/2026-11-24-upstream-since-fork/commits-2.md:19) wrongly says dill2 is missing; only the shutdown call is.
    A dill2 change touches the device-input layer, so it needs the user's go and a live device test.
    Proof: no `shutdown` or `atexit` in dill/__init__.py; joystick_gremlin.py:344 shutdown_cleanup does not call DILL.shutdown.

### 151 — Converter for old R13 scripts
Verdict: USER
Proof: No converter exists (no converter module under gremlin/; the plan claude/plans/older-scripts-compat.md is the only material). The user chose to defer it: "we wont add a converter for now, put that as a todo".
New item:
151. PARKED (checked 2026-12-11) A converter for old Joystick Gremlin R13 scripts (imports, decorator names, user_plugin argument order and .value, hat pairs to HatDirection; comments on lines it cannot convert; never changes the original).
    Upstream has none (only three documented edits). Plan background: claude/plans/older-scripts-compat.md.
    Kept: the user's choice (2026-11-23: "we wont add a converter for now, put that as a todo").

### 156 — test_rig_editor_golden: 5 pictures differ on this PC only
Verdict: VALID
Proof: Still reproduces. Single targeted run today (USERPROFILE in a temp folder, `-p no:randomly`): `test/unit/test_rig_editor_golden.py` gave 5 failed, 26 passed in 162 s; the same five pictures with exactly the same counts as the item: session_r-menu-chip.png 2504, menu-chip-style-open.png 2559, transform-flipped.png 1754, picture-crop-reset.png 1064, styles-applied.png 1788 (limit `assert count <= _MAX_DIFFERENT_PIXELS`, 50, test/unit/test_rig_editor_golden.py:256). CI passed this file on run 47712344844 (2026-12-06).
New item:
156. OPEN (checked 2026-12-11) test_rig_editor_golden fails five picture comparisons on this PC only (CI passes them).
    The pictures and counts (limit 50): session_r-menu-chip 2504, menu-chip-style-open 2559, transform-flipped 1754, picture-crop-reset 1064, styles-applied 1788. The counts are the same on the 1.1.2 code (c220fd2e), so a PC difference (fonts, font or Qt drawing setting, a Windows update; unverified) is more likely than a code change.
    Next: compare one failing picture with its golden (text, edges or colours), find what differs on this PC, then fix the test setup or the PC setting.
    Proof: single run 2026-12-11 with a temp USERPROFILE: 5 failed, 26 passed, the five counts above unchanged (test/unit/test_rig_editor_golden.py:256).

### 157 — test_search_window flakes on CI
Verdict: STALE
Proof: Not reproduced. Single targeted run today (temp USERPROFILE): `test/unit/test_search_window.py` 13 passed in 3.4 s. The run the item names, 47712344844, finished with conclusion success (`gh run view 47712344844`: job check success), so the failure was not lasting there either; no later completed CI run fails it (the only later run, 48759917639, was still in progress at the time of this check). Last evidence: run 47712344844 (2026-12-06) and a local flake earlier that week. Note for the lead: the item is only 5 days old; if it should be watched one more release, keep it as OPEN with this evidence.


### 158 — test_preview_press_on_press_off_run_off failed once locally
Verdict: STALE
Proof: Not reproduced. Single targeted run today (temp USERPROFILE): `test/unit/test_sensitivity_window_e2e.py::test_preview_press_on_press_off_run_off` 1 passed in 3.0 s. The item itself says it passed on GitHub CI with the same seed (13784) and alone; it was seen only once, in a local replay of CI order. Last evidence: that one local replay (2026-12-06). The isolation idea (an earlier test leaving the input cache switched on) was never verified.


### 159 — SENSITIVITY-FROM-CARD (planned feature)
Verdict: USER
Proof: Planned by the user on 2026-12-11 ("lets save this as the next set of features in the program map"); the plan file exists: claude/plans/sensitivity-on-cards-and-disconnected-cards.md (todo.md line 166).
New item:
159. PLANNED (checked 2026-12-11) SENSITIVITY-FROM-CARD: Sensitivity… on the input module card's right-click menu sets every axis of the controller in one window (axis list on the left); the axis row's right-click Sensitivity… stays.
    Open questions 1-3: where the settings are kept, how axes are shown, edits when switching axes.
    Plan: claude/plans/sensitivity-on-cards-and-disconnected-cards.md; map 05 sections 9 and 10.
    Kept: the user's choice (2026-12-11: "lets save this as the next set of features in the program map").

### 160 — DISCONNECTED-CARDS (planned feature)
Verdict: USER
Proof: Planned in the same request on 2026-12-11; same plan file (todo.md line 167).
New item:
160. PLANNED (checked 2026-12-11) DISCONNECTED-CARDS: show unplugged devices' module cards on Home, with a show/hide filter.
    It changes 03 S96 (and Q10, S81 wording) once the user answers questions 4-6.
    Plan: claude/plans/sensitivity-on-cards-and-disconnected-cards.md; map 03 sections 9 and 10.
    Kept: the user's choice (2026-12-11: "lets save this as the next set of features in the program map").

## "## Notes kept for reference" (todo.md lines 556-566)

### Note 1 — _neutral_vjoy resets the real vJoy device between integration modules
Verdict: STALE
Proof: True but not a concern: test/integration/conftest.py:304 `def _neutral_vjoy(` puts the test vJoy device at rest per module, as described. It is a description of the test set-up, not something to do; it belongs in the test docs (or the conftest docstring, which already says it), not the to-do list.

### Note 2 — PROFILE-UNUSED-ACTION fires for open-pane actions and Undo copies
Verdict: DONE
Proof: Open pane drafts are now excluded: gremlin/validate.py:278-281 `in_drafts = library.draft_held()` ... `if aid not in used and aid not in in_drafts:`; the docstring at :126-128 says Undo copies staying in memory is intended (04 S14, S75). Item 12 it "matters for" is DONE (todo.md:110, f6417411).

### Note 3 — import_module_file says "That file could not be read." for non-object JSON
Verdict: STALE
Proof: Still true (gremlin/modules/store.py:3074-3076: `doc = registry.read_doc(src)` ... `return "That file could not be read."`; registry.read_doc returns `dict | None`, gremlin/modules/registry.py:202), but it is a note of behaviour, not a concern: the message is correct for a file that is not a module document. Nothing to track.

## "## Done" (todo.md lines 568-601)

Every entry here is already a closed record; confirmed as follows. None is a concern to track.

### Item 2: CI on one branch only
Verdict: DONE
Proof: c3743f47 "CI runs on Gremlin-Platforms only; old manual "CI Tests" workflow removed"; .github/workflows/ci.yml:25 `# One branch only: every push also goes to develop, ...`.

### Item 3: Device Mapping Editor exports in the background
Verdict: DONE
Proof: 8cf783dd "Button Map exports are written in the background"; gremlin/ui/hardware_profile.py:979 `def saveAreaAsync(` and :854 `areaSaved = QtCore.Signal(bool, str)`.

### Item 4: Old "CI Tests" workflow removed
Verdict: DONE
Proof: c3743f47 (above); .github/workflows/ holds only ci.yml, gh_pages.yml, pylint.yml, release-exe.yml (no python-test.yml).

### History Before/After highlights the deltas
Verdict: DONE
Proof: f505f776 "History: Before/After highlight what changed, with Previous/Next Change".

### Signed installer — won't fix
Verdict: DONE
Proof: Closed by the user's decision D-REL-UNSIGNED (2026-10-07); a won't-fix record, nothing to track.

### AU-56 (200 % cuts contents off) — to be replaced by item 1
Verdict: DONE
Proof: Item 1 is DONE (todo.md:59, user 2026-10-12: "we fixed it by zooming out to 50% and if it runs over at higher zoom scale we will come back and fix it"). Note: a separate entry at todo.md:669 still lists AU-56 as "open, on hold"; that line is outside this part, but the two disagree and the lead should reconcile them.

### One-time catch-up (Stages 0-1, batches 1-3, final phase)
Verdict: DONE
Proof: d68f4d88 "Catch-up batch 1: Run lifecycle, module file store and action Library", 31861922 "Catch-up batch 2: ...", ae635492 "Catch-up batch 3: text, glossary, help and clean-up", a7fdaf0b "Final phase: full test plan, missing tests, fixes for what they found".

### Stage 0 — program map, spec and gap list
Verdict: DONE
Proof: claude/program-map/ exists with its README totals table (README.md:105-119).

### Stage 1 — safety net
Verdict: DONE
Proof: CI (.github/workflows/ci.yml), random order and validate (gremlin/validate.py) are in place; covered by the catch-up commits above.

### G-HISTORY — History across the whole program
Verdict: DONE
Proof: 4597e486 "History, phase A: the store (one line per saved change, a writer thread, limits)" (with 20155486, 780f16b8).

### G-LIBLEAK — Unused actions written to the profile
Verdict: DONE
Proof: b4539968 "Profile: only actions an input uses are saved; the leaks are closed".

### Hidden Cards in the Home menu, no window
Verdict: DONE
Proof: qml/StatusPage.qml:1291 `MenuModel.section("hidden", "Hidden Cards", _page.hiddenCardRows()),`.

### Audits 2 and 3
Verdict: DONE
Proof: 6edbdcd8 "Audit 2 A: one rule for which module file a device uses" .. a1459e22 "Audit 3: end-to-end traces of the audit 2 fixes, gaps fixed at the root".

## "## Working standard (pointer)" (todo.md lines 603-608)

### Working standard pointer
Verdict: STALE
Proof: Not a concern: it only points to `.claude/CLAUDE.md` "Working standard", which holds the full rule (status line, no artifacts, live agent logs, parallel agents). As a to-do entry it tracks nothing; the lead may keep it as a header note outside the item list if wanted.

## "## D-NEXTLIST-1" (todo.md lines 613-628)

### D-NEXTLIST-1 items 1-6 (Xbox Viewer into Output View, Home card drag, cards +50 %, Library thumbnails, audit results, Library row text)
Verdict: DONE
Proof: Each already says "DONE 2026-10-12 (c52f7205, D-NEXTLIST-1)"; c52f7205 "Next run: Device Image, Xbox Output View, Home cards, Library rows; audit clean-up". Spot checks: the liveStamp bug is fixed (qml/DeviceMapCard.qml:47 `property int liveStamp: buttonStamp + axisStamp + hatStamp + _buttons.stamp + _axes.stamp + _hats.stamp`, no `count`); the dead Options switch `last-keep-after-release` is gone from gremlin/.

### Planning answers (user, 2026-10-12)
Verdict: DONE
Proof: The answers were the plan for items 1-6, built in c52f7205 (above). A record only.

### SPECCHK wave 2 deletions (drop_logical_steps, ConfigSectionModel.scope, put_gmap_wires)
Verdict: DONE
Proof: grep in gremlin/ finds no `drop_logical_steps`, `put_gmap_wires`, `put_wires` or `PutWires`, and no `scope` in gremlin/ui/option.py: all three deletions landed.

### User approval: Add Image on a Keyboard/OSC stub card; theme/ in the CLAUDE.md list
Verdict: DONE
Proof: .claude/CLAUDE.md change-control rule 5 lists `vjoy/` and `theme/` among the program folders; the Add Image approval is a recorded user decision (a record, not a concern); its build was not re-traced in this audit.
