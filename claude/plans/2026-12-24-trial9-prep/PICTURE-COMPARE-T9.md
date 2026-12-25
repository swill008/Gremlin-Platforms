# Picture compare list for trial 9 (PICPREP, 2026-12-24, read-only scout; clock 17:56 to ~18:05)

Rule (memory picture-compare-before-install): before any install, screenshot every approved-picture window at the user's size
(2000 x 1200 in the kit), compare it side by side with the picture, and stop the install on a difference. Pictures set scope,
not pixels (memory pictures-are-scope): layout, wording, which parts exist and where, not exact pixels or the colours of a mock-up.
Everything below runs off-screen through test/behaviour/harness.py Program (test mode, temp USERPROFILE on E:); never the installed program.
Not verified by running anything (read-only job): recipes are read from the scripts; I did not run them.

## 1. What the postbuild script covers today (postbuild-s1-trial9.sh)

- Step 7 "picture compare (tour)" runs `run_picture_compare.sh <deploy> tour` = modules test_piccmp_tour and test_piccmp_tour_unplugged,
  pairs-tour.json (14 pairs with a picture plus 4 screenshot-only SO- shots): Save Diagnostics, Log Files, Live Log Reader (Debug, Trace),
  Options (General, Folders, Logs). These are the 2026-12-23 tour pictures. NO trial 9 / Binding Flow picture is in this step.
- Nothing in the script runs test_piccmp_stage1.py (the Binding Flow compare: 26 pairs in pairs-s2.json, 2 in pairs-s2b.json). It was run
  by hand for trial build 2 (shots in E:/RustBuild/tmp/piccmp-s2, homes under E:/RustBuild/tmp/piccmp-s2-home).
- No recipe exists for the two approved no-bands pictures, for any Stage 2 picture (09, 10, 11) or for the Show Only a Mode, grid-off or
  central-box states.
- Step 7's exit code is not a verdict (the script ends each module with `|| true`); the step greps the log for failed/error/Traceback.
  It also never runs make_sheets for the S1 pairs. The "fixed tour test" I could not find under that name: test_piccmp_tour.py has a
  .bak-1446 beside it (a fix at 14:46); step 7 runs the fixed file. UNVERIFIED what exactly was fixed.

## 2. The pictures, one by one

Common state for all editor pictures: the fixture of test_piccmp_stage1.py test_00_fixture (profile with modes Default and Combat
through `modes.add`, three fake sticks T.16000M / TWCS Throttle / VKBSim via `test.plug`, Module Setup claims written, paths built with
`bindings.add` / `bindings.connect`). The editor is opened by the stage1 helper `_editor()` (window "Binding Flow Editor"), resized by
`window.resize` to 2000 x 1200 (`shot(... size=(W,H))`, W/H from PICCMP_W/PICCMP_H). Ids below are from the box's e2e tests (box/e2e).

### A. Approved 2026-12-24 ~16:08 (question 13, "approved") - NEW, no recipe yet

| Picture | Shows | Window and size | State to reach | How to reach it | In postbuild? |
|---|---|---|---|---|---|
| mock-1-no-bands-grid-tag.png (2539 x 1005; claude/audits/2026-12-24-no-bands-pictures/ in act-stage2) | Binding Flow Editor, ONE control (VKB Button 1): no mode band or lane title; the Mapping Editor's grid and rulers (0..140 across, 0..70 down); chain start box > Mode: Default > Claim > Map to vJoy and a Tempo (short/long) > Change Mode and Map to vJoy (warning); a small "Default" tag above the control box; Setup panel left, Action Library right (Plain actions folded, "Fits: Button 1 (a button)"); status bar "View 100% | Showing: ... | Mode Default | Last change: ..." | Binding Flow Editor, 2000 x 1200 | profile with 2+ modes (the tag shows only then); View > Grid > Show Grid ON (default on); Snap on; one control selected in Setup; Stopped; Setup and Action Library panels docked open | open editor as P03a does (`flowEditor.setup.select` of the control), `window.resize`; grid is on by default; no ids needed. Check also `flowEditor.show.everything` | NO |
| mock-2-labelled-frame.png (2539 x 1005) | Same chart plus a green labelled frame "Throttle" drawn around all boxes, selected, with 8 resize handles (corners + edge middles), label chip on the top-left edge | same | as above, then draw a frame with `flowEditor.frame.add {x, y, width, height, label:"Throttle"}` around the boxes and `flowEditor.frame.select {frame}` | `action.run` window=editor action=flowEditor.frame.add / .select (pf9/frames 918c1ba89, merge being finished; the ids are the ones in box/e2e test_flow_frames.py) | NO |

What the user approved in words (question 13): "build them as shown": no band, the Mapping Editor's grid, the mode tag on a control box
when 2+ modes; a frame you draw (Insert > Frame), selected with resize handles; dragging carries the boxes fully inside it, Ctrl+drag moves
the frame alone, double-click the label renames it, nothing is forced into a frame. The mock-up text box inside the picture is not part of
the window. Differences to expect and accept: the mock has one mode name "Default" while a real shot has Default and Combat tags; the
mock's panels are open at a fixed 2539 width.
Extra shots worth taking beside the picture (scope, not pixels): a one-mode profile (NO tag), the whole device with two modes (tags
"Default" and "Combat" on separate rows from the top left, one empty row between modes after Tidy: answer 17), the inherited chip with its tag,
frame while a mode is shown only (never dimmed, question 24/28).

### B. Binding Flow Stage 1 pictures (approved 2026-12-23; user: pictures first, built to them). Recipes exist in test_piccmp_stage1.py

IMPORTANT: pictures 03, 05, 07 were drawn WITH bands. Trial 9 has none, so the lanes/titles in those pictures are an EXPECTED difference
(superseded by mock-1 and answer 6b); compare box shapes, wording, menus, panels, the running lights.

| Picture (pf9/t9 claude/plans/2026-12-23-binding-flow-pictures/final/) | Size | Window and state | Postbuild recipe (pairs-s2.json ids) |
|---|---|---|---|
| 01-main-window-device-bindings.png | 2274 x 1697 | main window, Device Bindings page, a device with bound controls | P01, P01b narrow (test_01) |
| 02-main-window-ways-in.png | 2274 x 1662 | row menu, Tools > Mapping menu, palette "flow" search | P02a, P02b, P02c (test_02) |
| 03-flow-editor-editing.png | 2271 x 1418 | editor, whole device T.16000M "Showing: T.16000M (4 controls)", Tempo selected | P03, P03a, menus P03-menu-File/Edit/View/Insert/Arrange/Help (test_03). View and Insert menus now differ: Grid submenu, Show Guides, Clear Guides, Snap rows, Insert > Frame, Show Only a Mode |
| 04-flow-editor-box-settings.png | 2271 x 1418 | Tempo settings dialog, Condition form, after OK, stale OK | P04, P04b, P04c, P04d (test_04) |
| 05-flow-editor-running.png | 2271 x 1418 | Run going: lights on boxes (press, release, axis 0.42, fade, follow presses, stopped, quick tap) | P05a..P05h, P05b2 (test_05; pairs-s2b) |
| 07-flow-editor-overview.png | 2271 x 1418 | overview/minimap with Find | P07a, P07b, P07c (test_07) |
| 12-converter-before.png, 13-converter-after.png | 1500 x 1000 | Convert Files window before and after; What's New bar | P12, P13, PWN (test_12_13; needs old-layout file check-stage1-shared-tempo-OLD.xml) |

All of these have recipes but are NOT in postbuild step 7. The Stage 1 module needs: PICCMP_OUT=E:/RustBuild/tmp/piccmp-s2,
PICCMP_HOME_ROOT, PICCMP_TAG, PICCMP_W=2000 PICCMP_H=1200, GREMLIN_BEHAVIOUR_PROGRAM/GREMLIN_RESOURCE_DIR for the trial 9 deploy,
PYTHONPATH as in run_picture_compare.sh, then `make_sheets.py pairs-s2.json <out>/sheets`.

### C. Stage 2 pictures (approved 2026-12-23; in trial 9 per TRIAL9-WHAT-TO-CHECK section G) - NO recipe at all

| Picture | Size | Shows | State and how to reach | In postbuild? |
|---|---|---|---|---|
| 09-flow-editor-insert-flow.png | 2271 x 1418 | the "Before you insert" list and an inserted flow's boxes landing at a control (G12) | insert built-in "Mode shift" into a profile without its modes; use the flow-insert id of the Action Library panel (Use in Flow Editor) or drag; id not read by me | NO |
| 10-flow-editor-save-flow.png | 2271 x 1418 | Save as Flow dialog: name field, what is left out, Replace / Keep Both / Cancel on a clash (G10) | select two boxes, File > Save as Flow...; do it twice for the clash | NO |
| 11-action-library-window.png | 2200 x 1410 | Action Library window: four folding groups (Plain actions closed, Built-in flows, Mine, Imported), Find, Show, Level, Fits, Import Flow... (G6, G7) | window id `tools.actionLibrary` (named in the Stage 2 study) via `window.open`; open "Built-in flows" and select one to see its four text parts | NO |
| 06-flow-editor-preview.png, 08-flow-editor-hints.png | - | Preview and hints | Stage 3, NOT in trial 9: do not compare, say so in the sheet list | n/a |
| plans/2026-12-24-binding-flow-stage2 "words table" pictures | - | docked Action Library panel with (i) buttons and foot line | not read by me | NO |

### D. Other approved pictures that trial 9 can touch (lower risk)

- The tour pictures (Save Diagnostics, Log Files, Live Log Reader, Options) are in step 7. Trial 9 changed no QML for them, so they are a
  regression check only. Note the grid and What's New lines add new text to Options? UNVERIFIED.
- The older 62-pair kit (pairs.json: Elite window, gui-evaluation windows G*, Plugins, Library L1-L9, vJoy V1-V20) is run only by
  `run_picture_compare.sh <deploy>` with no second argument. Postbuild never runs it. It was last run for the earlier build; trial 9
  touches main-window QML (Device Bindings page, What's New bar, Help) so G-pairs for the main window and Help could change. Known
  differences list: pictures/EXPECTED-DIFFS.md and README "5 known differences".
- Central box (Make a Central Box, dashed box with numbered points): no approved picture found in the places I read. If the user
  approved one, it is not in claude/audits/2026-12-24-no-bands-pictures/ or the binding-flow-pictures folder (checked file names only).
  Mark this as "no picture, behaviour only" in the sheet list.
- Show Only a Mode (dimmed other modes, status bar " · Combat only, other modes dimmed"): answered in words (24 a, 39 a), no picture.
  Cannot be compared to a picture; take a shot for the user's eyes: `flowEditor.show.mode {mode:"Combat"}` then `flowEditor.show.allModes`.
- Grid menu / guides: words only (answers 20-22). Shot of the View menu with the Grid submenu for the user's eyes.

## 3. Gaps the lead must add to the postbuild script

1. Add a step 7b: run test_piccmp_stage1.py (all tests, one pytest process) against the trial 9 deploy, then make_sheets for pairs-s2.json
   and pairs-s2b.json. Step 7 as written never touches the Binding Flow pictures. Time limit: no timing row for the whole module; trial build 2's
   shots exist but I did not read their time (rough guess 10-15 min; label it a guess).
2. Write a new module test_piccmp_t9.py (reuse the stage1 fixture and helpers) with these shots, and add them to a new pairs-t9.json:
   T9-1 mock-1 (one control, 2 modes, grid on, tag, no band); T9-1b one-mode profile (no tag); T9-1c whole device, two modes, rows from the
   top left; T9-2 mock-2 (frame "Throttle" drawn and selected around the chain); T9-2b frame while Show Only a Mode is on (frame normal,
   other modes dimmed); T9-3 View menu with the Grid submenu; T9-4 Insert menu showing Frame; T9-5 a central box (Make a Central Box on a
   gate; for the user's eyes). Left side of pairs: mock-1 and mock-2 PNGs from act-stage2 (copy them into pf9/t9 first: they exist only in
   the act-stage2 worktree, not under pf9/t9's claude/audits; I checked ls-tree on pf9/t9 and saw no no-bands-pictures folder in the
   audit list I printed, though the listing was cut by head, so recheck).
3. Add recipes for Stage 2 pictures 09, 10, 11 (Action Library window; Save as Flow dialog and clash; insert with "Before you insert")
   and pairs for them; pictures 06 and 08 stay out (Stage 3), say so in the summary.
4. Tell the sheets about the expected band difference in pictures 03, 05, 07 (lanes gone) so it is not reported as a failure; likewise the
   new View/Insert menu rows in P03-menu-View and P03-menu-Insert.
5. Fix the verdict: step 7 cannot fail on a missing shot. Add a check that every pair's shot file exists and is non-empty before make_sheets
   (a missing shot is a FAIL), and for SO- shots that they exist.
6. Decide whether to run the full 62-pair kit (no argument) once for trial 9; main-window QML changed. If yes, add it as its own step with
   a limit, or list it as not run in the report.
7. Preconditions for the editor shots: modes.add Combat in the fixture (done in stage1 test_00), UI scale and window size via
   PICCMP_W/PICCMP_H, window.resize may refuse some titles (README note). Grid settings are program-wide (answer 16): the test home
   starts them on, so a fresh temp USERPROFILE gives the picture's state.
8. The sheets are looked at by eye by the lead (no pixel diff): put the sheet folder path into the report, and send the user the
   mock-1/mock-2 pairs with SendUserFile.
