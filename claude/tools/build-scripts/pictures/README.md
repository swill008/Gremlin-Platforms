# Picture compare kit

> **2026-12-24 (PICFIX2): the drawn pictures are RETIRED as the yardstick.** The user, ~18:35: "the current images of
> the program will be the standard. the program has changed alot since then. so lets update the tests to accpet the
> current images."; ~18:40 "agreed" to question 50 a: "the install pauses and you get a side-by-side of each
> difference, with live areas masked; what you accept becomes the new standard; what you reject goes on the fix
> list." (question 48: the standard is the program's own screens, taken from the trial 9 build and accepted by the
> user after the live check; answers in act-stage2 claude/plans/2026-12-24-questions-1525-world-core.md, 46-52).
> Every shot is now compared with the STANDARD (section "Picture standard" at the end). The approved drawings, the
> pairs files and EXPECTED-DIFFS.md stay as files: the pairs now only say which shots must exist; the recipes
> (including the NEEDS T9 ones) stay, they take the shots the user accepts. The sections below the line describe the
> retired drawn-picture compare and are kept for the record.

---

## (Retired) Picture compare kit (prepared 2026-12-21, extended 2026-12-23 for the tour build, NOT RUN)

Rule (memory picture-compare-before-install): after the build, before any install, every window with an approved
picture is shot off-screen at the user's size (about 2000 px wide; last night 2000x1200) and compared side by side
with the picture. A difference stops the install.

## Files
- `run_picture_compare.sh <deploy folder>`: starts the deployed program in TEST MODE (never the installed one):
  `GREMLIN_BEHAVIOUR_PROGRAM=<deploy>/app/gremlin_app.exe --test-api`, Qt offscreen, a temp USERPROFILE and temp
  folders on E: (test/behaviour/harness.py `Program` does this), fake Elite folder from the repo's own test rig.
  Runs `test_piccmp_shots.py` (logged with tools/agent_log.py PICCMP), then `make_sheets.py`.
  Example: `bash run_picture_compare.sh E:/RustBuild/act-stage2-deploy`.
  The program must not be open on the PC (second-copy check: the tests skip). Run one pytest process only.
- `test_piccmp_shots.py`: Elite shots PICCMP-01..11 (2000x1200) and `WIN-<command>.png` for 16 default-state windows.
- `test_piccmp_plugins.py`: Plugins window (question, On) and Elite Map to Control (own rig, Elite starts Off).
- `test_piccmp_library.py`: Device Library L1-L9 configurations, Copy preview, search with Tag off (a simulated PC each).
- `test_piccmp_vjoy.py`: vJoy Viewer / Home vJoy cards / Output View on the other person's setup (needs E:/RustBuild/testdata/vjoy-complaint-2026-12-20).
- `test_piccmp_windows.py`: Mapping editor, Module Setup (Test Stick, OSC), Auto-load, Scripts, Paused, Device Bindings, Xbox output, OSC page.
- `picture_map.py`: the table of picture -> window -> state. Writes `pairs.json` (pairs with a shot) and `MAP.md` (all rows).
- `make_sheets.py pairs.json <outdir>`: one `<name>-sheet.png` per pair, approved picture LEFT, built shot RIGHT (PySide6, offscreen).
- `MAP.md`: all 75 rows: 62 ready (a shot is written by a test), 13 skipped with a reason, 0 needs-state.

Output: shots in `E:/RustBuild/tmp/piccmp-run/`, sheets in `E:/RustBuild/tmp/piccmp-run/sheets/`.
Sheets are looked at by eye (no pixel diff: approved pictures are drawn at other sizes, some are strips or crops).

## What each sheet compares
- `E01..E09`: the Elite Dangerous window against the missing-devices / keybinds mock-ups
  (claude/audits/2026-12-20-missing-devices/mockups). Pictures are crops; find the matching part of the 2000x1200 shot.
- `G*`: default-state windows against claude/audits/2026-12-15-gui-evaluation pictures. The pictures often show 150% UI
  scale or the smallest size; a running program's scale cannot be changed (option.set ui-scale does not rescale), so
  compare layout and wording, not pixels.
- `P1`: Plugins window against E:/RustBuild/plg-shots/1-plugins-window.png.
- Skipped rows (13, reason in MAP.md): macro editor, key recorder, editor pane title (need an input selected in the main window, no test drives it); reason tooltip (hover); error box; Input Tester (separate program); Elite in-use box (P7); vJoy proposal pictures V2, V4, V6, V7 (transient or renamed states), V15, V16 (covered by V19).
- vJoy complaint V1-V20 are all BUILT (to-do 211, 2026-12-20), so they are compared, not skipped; V3, V5, V12, V14, V19 share the Extra-held shot, V1, V13, V18 the Run shot.
- Unverified: window-to-picture matches were taken from file names and the gui-evaluation README, I did not open every image.
  The Elite E01..E09 pairing is inferred the same way.

## The 5 known differences (from 2026-12-20 23:10, not from the split; do not re-report as new)
1. Missing devices "present" line lists devices the keybinds use, so it can say vJoy 2 present under a vJoy 2 not-plugged-in card.
2. Keybinds Properties lists vJoy 2 before vJoy 1.
3. Hardware keeps count order across kinds, so vJoy 2 can sit apart from vJoy 1.
4. The selected command tab has no underline (the picture has one).
5. Properties hint wording is "files ... names" in the build, "file ... name" in the picture.
(Source: claude/plans/handover-2026-12-19-program-plugins.md line 156.)

## Untested
Nothing here has been run. Several recipes are copied without running (scripts list, OSC Module Setup menu entry, Paused text, Xbox output). Likely fix-ups on a first run: the `-p conftest` / PYTHONPATH import of `parity_ui`,
`wtools.named_all` / `rig.ui.wait_for` argument names, window titles that refuse `window.resize`.


## Tour build additions (2026-12-23, PICS-PREP)
Run only the tour part: `bash run_picture_compare.sh E:/RustBuild/<deploy> tour` (no second argument = all old + tour).
New modules: `test_piccmp_tour.py` (Save Diagnostics, Log Files, Live Log Reader Debug/Trace, Options pages) and
`test_piccmp_tour_unplugged.py` (own program with a seeded configuration.json for the unplugged stick).
Pairs: `pairs-tour.json` (18, also merged into `pairs.json`). In a pair with no approved picture (name starts `SO-`)
the sheet is the shot alone (make_sheets accepts null for the left side). Shots are `TOUR-*.png` in
E:/RustBuild/tmp/piccmp-run/, sheets in .../sheets/.

| Sheet | Approved picture (plans/2026-12-23-tour-pictures or -log-settings-pictures) | Window and state the recipe sets |
|---|---|---|
| T14-diag-tree | save-diagnostics-tree.png | Save Diagnostics 906x2078, All pressed, screenshots / open profile / Windows errors unticked, Logs part open |
| T14-diag-suggested | save-diagnostics-suggested.png | same size, Suggested pressed, Logs open |
| T1-diag-scanning | save-diagnostics-scanning.png | 906x1898, 13 MB crash.log written first so the check runs ~35 s, shot while the waiting box shows (first open in the module) |
| T20-log-files-window | log-files-window.png | Log Files 1086x1086, Suggested, older copies and sizes seeded in the logs folder |
| LS-7-log-files-window-after | 7-log-files-window-after.png | same shot, Keep 3 copies (option global/logs/copies = 3) |
| T8-T10-trace-list-open, LS-5-trace | trace-list-open.png, 5-trace.png | Live Log Reader 2000x1473, Trace tab, nothing ticked, tracing off |
| T10-trace-list-tab | trace-list-tab.png | Trace tab, list folded (liveLog.trace.foldList) |
| T24-trace-list-unplugged | trace-list-unplugged.png | Trace tab, ghost device 2e8681b0-... with all + Out-of-step ticks seeded before start |
| LS-3-livelog-debug | 3-livelog-debug.png | Debug tab |
| LS-6-trace-options | 6-trace-options.png | Trace tab, Options popup open |
| LS-1b / LS-1 / LS-2 | 1b-options-logs-page, 1-options-general, 2-options-folders | Options 1154x1052, page Logs / General / Folders |
| SO-T15-description-and-privacy-box | none | Save Diagnostics with text in "Please describe your issue here" and a privacy box with 3 e-mail lines found (also the "save-time privacy box": there is no separate dialog at save time, the box is this one) |
| SO-T22-show-zip-file | none | Save Diagnostics right after a Save: "Diagnostics saved to ..." with Show Zip File (not pressed) |
| SO-T11-state-folded | none | Trace tab after Tracing on then off: the "State (N lines) ▸" line |
| SO-T25-points-count | none | Trace tab with Raw cleared: "Points: 18 of 19 ▾" |

Needs a state the recipe cannot set up (or cannot hold in a shot):
- 8-input-tester-logs.png: the Input Tester is a separate program (skipped in test_every_window_opens); compare by hand.
- Tool tips (log files "In use", Empty, unplugged "Last seen", Trace list names) are hover states; the control API has no hover call.
- Dates in Log Files / Save Diagnostics come from the test home (files made now), not the picture's 2026-12-xx; file sizes and names are seeded to match where the recipe can.
- trace-list-folded.png (strip, superseded by the tab, the user chose the tab) and the dropped Config-tab picture 4 have no recipe.
- The seeded configuration.json layout and a few action row keys (diagnostics.expand row "logs", Logs folder name) are UNVERIFIED; the first run may need fix-ups.
- Picture 8 and 7's Show/Empty links, the Options help lines: pictures say "placeholders" for row titles.


## Binding Flow + trial 9 additions (2026-12-24, PICFIX)
Run: `bash run_picture_compare.sh E:/RustBuild/<deploy> stage1` (alias `flow`). Postbuild step 7b runs exactly this;
step 7 still runs `tour`. Modules, one after another in their own pytest process: `test_piccmp_stage1.py` (Stage 1
pictures 01-05, 07, 12, 13; pairs-s2.json + pairs-s2b.json) then `test_piccmp_t9.py` (pairs-t9.json).
Output: a NEW folder per run, `E:/RustBuild/tmp/piccmp-flow-<deploy>-<HHMMSS>/` (shots, junit-*.xml, verdict.txt,
VERDICT.md, pairs-run.json, sheets/ with VERDICT.md copied in). Test homes under E:/RustBuild/tmp/piccmp-flow-home.
`PICCMP_LOG_NAME` sets the agent_log name (default PICCMP); `PICCMP_REPO` the harness repo (default act-stage2).

Strict verdict (`piccmp_verdict.py`, all modes): FAIL on a module that fails, errors or SKIPS (a skip means nothing
was shot, e.g. the second-copy check), a module with no junit, a pair whose shot is missing, empty or older than the
run, or a missing approved picture. The pairs' shot paths are read as file names in the run's OUT folder, so a shot
left from an earlier run never passes. Last line: `PICCMP VERDICT <mode>: PASS|FAIL (pairs N, shots ok N, failures N,
expected NEEDS X N) report <out>/VERDICT.md`; exit 0 PASS / 1 FAIL. Picture differences are judged by eye on the
sheets; known ones (EXPECTED-DIFFS.md, section "Trial 9") are written beside each pair in VERDICT.md.
`--allow-needs T9` (third/fourth argument) is ONLY for a deploy older than trial 9: then a failing `test_t9_*` and a
missing shot of a pair marked `{"needs": "T9"}` are listed as EXPECTED, not FAIL. Never use it on the trial 9 run.

`test_piccmp_t9.py` (own program, own fixture: T.16000M with the picture-03/10 paths and Module Setup claims,
VKBSim NXT, Gladiator EVO OT L, Gladiator EVO R Button 1 as in mock-1 (unclaimed), modes Default + Combat):
| Test | Shot(s) | Sheet / approved picture | Kind |
|---|---|---|---|
| test_s2_10_save_flow | S2-10-save-flow, S2-10b-save-flow-clash | 10-flow-editor-save-flow.png | strict |
| test_s2_09_insert_flow | S2-09-insert-flow (built-in Mode shift onto Combat's Button 4: Before you insert, then Cancel) | 09-flow-editor-insert-flow.png | strict |
| test_s2_11_action_library_window | S2-11-action-library-window (Hold to repeat a key selected; Mine 1, Imported 1) | 11-action-library-window.png | strict |
| test_t9_1_no_bands_grid_tag | T9-1-no-bands-grid-tag | mock-1-no-bands-grid-tag.png | NEEDS T9 |
| test_t9_2_labelled_frame | T9-2-labelled-frame (frame "Throttle" round every box, selected) | mock-2-labelled-frame.png | NEEDS T9 |
| test_t9_2b_frame_with_show_only_a_mode | T9-2b-frame-show-only-combat | none (SO-) | NEEDS T9 |
| test_t9_1c_whole_device_two_modes | T9-1c-whole-device-two-modes (after Tidy Everything) | none (SO-) | NEEDS T9 |
| test_t9_3_view_menu_grid | T9-3-view-menu, T9-3b-view-grid-submenu | none (SO-) | NEEDS T9 |
| test_t9_4_insert_menu_frame | T9-4-insert-menu | none (SO-) | NEEDS T9 |
| test_t9_1b_one_mode_no_tag | T9-1b-one-mode-no-tag (loads a one-mode profile last) | none (SO-) | NEEDS T9 |
Approved pictures for these pairs are copies in `approved-t9/` (mock-1/mock-2 from act-stage2
claude/audits/2026-12-24-no-bands-pictures/; 09, 10, 11 from pf9/t9 claude/plans/2026-12-23-binding-flow-pictures/final/,
same blobs as the pf-trial2 work tree). Pictures 06 and 08 stay out (Stage 3); the central box has no picture.

Smoke 2026-12-24 (PICFIX) on E:/RustBuild/t9g-deploy (grid + chart read; no frames, no no-bands, no Show Only a Mode):
- `stage1 --allow-needs T9`, 18:19:52-18:22:39 = 167 s: stage1 module 8/8 passed (89 s), t9 module: fixture and the
  three Stage 2 recipes passed, the seven test_t9_* failed with "NEEDS T9: ..." as expected; 39 of 41 shots written
  (the two frame shots need frames). Verdict PASS with 9 expected. Out: E:/RustBuild/tmp/piccmp-flow-t9g-deploy-181952.
- The same run's verdict WITHOUT --allow-needs: FAIL, 9 failures, exit 1 (E:/RustBuild/tmp/piccmp-flow-strictcheck-182251).
- First run 18:13 (before the sys.path fix): t9 module collection error -> verdict FAIL, 4 missing shots: strict works.
- `tour`, 18:23:34-18:24:14 = 40 s: 16 tests passed, 18 of 18 shots fresh, verdict PASS.
Found by the S2-11 shots (for the trial 9 compare, not judged here): the Action Library window shows Duplicate to Mine and
Export Flow... but no "Use in Flow Editor" (picture 11 legend 5), opened either way (Tools command or the editor's
Open Library); "Built-in flows (9)" vs the picture's (10); "Hold to repeat a key" is one Macro box vs the picture's
Map to Keyboard + Wait.


## Picture standard (PICFIX2, 2026-12-24) - the current way
Folder: `E:/RustBuild/picture-standard/` (`$PICCMP_STANDARD`): `standard.json` (per mode, per shot id: window, group,
size, build, run, taken, accepted_by, accepted_at, the user's words; replaced shots listed), `<mode>/<id>.png` (+ the
shot's window read .json), `<mode>/replaced/` (older standard shots, never deleted), `candidates/<mode>-<run>/`
(candidate sets with `candidate.json` and `sheets/<window group>-contact.png`), `candidates/latest-<mode>.txt`,
`gate/<deploy>-<mode>.txt` (last verdict of that deploy, for the install gate). Masks: `pictures/masks.json` (or
`<standard>/masks.json` if present).

Tool `piccmp_standard.py [--std DIR] <command>`:
- `take --run OUT --mode M [--since EPOCH] [--build NAME]`: a candidate set from a run's shots, contact sheets per window group.
- `accept <ids|all> --mode M --words "<the user's words>" [--by user] [--set NAME]`: candidates -> standard (refuses a FAIL run's set unless `--force`).
- `reject <ids> --mode M --words "<the user's words>"`: each id with its side-by-side path -> `E:/RustBuild/tmp/check-stage1/PICTURE-REJECTS.md` (the fix list).
- `compare --run OUT --mode M --since EPOCH` and `status [--mode M]`.

`run_picture_compare.sh <deploy> <mode> [--allow-needs T9] [--rerun OUT]` (verdict by `piccmp_verdict.py --standard`):
| Verdict | Exit | When | What happens next |
|---|---|---|---|
| PASS | 0 | every standard shot written; all the same (or different only inside masks); no new shot | install may go on (gate passes) |
| FAIL | 1 | a module failed/skipped, a pair's shot missing/stale, a standard shot not written | fix first, as before |
| PAUSE | 3 | no failure; N shots differ or are new. Prints `PICCMP PAUSE: N differences, see <out>/diffs` | STOP, ask the user: side-by-sides `<out>/diffs/<id>-diff.png` (standard left, new right, changed regions red, masks dashed blue) and the candidate set's contact sheets; accept/reject; then `--rerun <out>` |
| NEW-STANDARD | 4 | no failure; this mode has no standard yet (first trial 9 run). Prints `PICCMP NEW-STANDARD: N shots taken, see <candidates>/sheets` | STOP, the user looks at the contact sheets (after the live check, question 48); `accept all` (or ids) with the user's words; reject the rest; then `--rerun <out>` |
Compare rule: pixel difference per colour channel above 40/255 counts; more than 25 such pixels outside the masks is a
difference (two runs of the same build were identical to the pixel off-screen, see masks.json). A size change is a
difference. Each run's details: `<out>/standard-compare.json`, `<out>/VERDICT.md` (section "Standard compare").
`picture_gate.sh <deploy> [modes]` (default `tour stage1`): exit 0 only if the last compare of THIS build (same exe
time) of every mode said PASS; otherwise "PICTURE GATE STOP ..." and exit 3. Put it in front of any install.
`postbuild-s1-trial9.sh`: steps 7/7b map exit 3 -> PAUSE, 4 -> NEW-STANDARD (picture steps only), print the
`PICCMP PAUSE:` / `PICCMP NEW-STANDARD:` lines in the summary, and the script exits 1 (any FAIL), else 3 (a PAUSE),
else 4 (a NEW-STANDARD), else 0, with "POSTBUILD STOP: ..." for 3/4.
Retired, reference only: `PICCMP_STANDARD=none` (the old drawn-picture verdict + sheets), `PICCMP_DRAWN_SHEETS=1`
(also make the drawn-picture sheets; never part of the verdict). `make_sheets.py` is only used by those.
Masks: justified = the converter shots' test-home time stamp (seen in two runs); guesses = the date in P12's zip name.
Not masked (no evidence of change): Run shots P05* lit boxes/fades, status bar times, caret, T9/S2 and tour shots
(no second run of the same recipe yet). Add a mask when a PAUSE side-by-side shows only a live area.

Smoke 2026-12-24 (PICFIX2) on E:/RustBuild/t9g-deploy with a throwaway standard E:/RustBuild/tmp/picstd-smoke
(`--allow-needs T9`, legal there: t9g is older than trial 9):
1. 18:47:13-18:49:48 (155 s): NEW-STANDARD, exit 4, 51 shots taken, 4 contact sheets (Main window, Binding Flow
   Editor, Action Library, Update your files...). Out E:/RustBuild/tmp/piccmp-flow-t9g-deploy-184712.
2. `accept all` (smoke words), then `postbuild-s1-trial9.sh --only 7b` (DEPLOY, POSTBUILD_LOGS, PICCMP_STANDARD,
   PICCMP_EXTRA overrides) 18:51-18:53:59 (166 s): PASS, exit 0: same 47, masked-only 4 (converter stamps), differ 0.
3. Fake change: the run folder copied to E:/RustBuild/tmp/picstd-smoke-fakerun, a yellow box drawn on
   P03-editor-editing.png, postbuild 7b with `--rerun` (3 s): step PAUSE, "PICCMP PAUSE: 1 differences, see
   .../picstd-smoke-fakerun/diffs", postbuild exit 3 with "POSTBUILD STOP"; side-by-side
   .../diffs/P03-editor-editing-diff.png outlines the box. picture_gate.sh: STOP, exit 3. `reject` wrote the row to a
   smoke fix list (E:/RustBuild/tmp/picstd-smoke/PICTURE-REJECTS-smoke.md). Rerun of run 2: PASS, gate PASS, exit 0.
4. Offline unit tests `test_piccmp_standard.py` (no program): 2 passed in about 1 s.
Not smoke-tested: tour mode against the standard (another agent's t9s-deploy programs were running at 18:55; a tour
run would have met the second-copy check). The first trial 9 run of step 7 will be NEW-STANDARD the same way.
