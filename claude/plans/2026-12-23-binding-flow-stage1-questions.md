# BINDING-FLOW Stage 1: questions for the user (2026-12-23)

**Answered 21:15: "all approved as recommended"** (questions 1-8 as written here, and two asked in the chat:
9 a) overnight, take each new question's recommended option, mark it "taken as recommended overnight" in the spec and
this file, list them for the user in the morning; questions that would remove a feature or change a safety rule wait;
10 a) install on the user's PC overnight once the end-of-stage build passes its suites and the picture compare,
with the data folder backed up first and the previous installer kept).

The building agents and the helper box's reviews raised these points. Each one touches what you see or a rule in the
spec, so the lead did not decide them. Questions 2, 3 and 4 are being built the recommended way for now (so the work
does not stop); choosing another option means a small fix (timings.md: agent fix, 3-8 min each). The others wait for
your answer. The wave 2 addendum's questions will be added below as 9, 10, 11 ... when it is finished.

"All a" is fine, or name the exceptions.

## From wave 1 (the converter and the engine)

1. **Converted bindings and the label "Root": drop the default label?**

    Old profiles gave every binding's top action the default label "Root". When the converter turns an old profile into
    the new format, that label would become the binding's Note, so every converted binding would show the Note "Root"
    (102 of the test files have it). Nobody typed it: it is the old program's default.

    - a) (recommended) Drop the label when it is exactly the default "Root"; keep any other label as the Note. Effort:
      agent fix, 3-8 min (timings.md).
    - b) Keep it as the Note "Root" on every converted binding. Effort: none.

2. **Library actions no binding uses: keep them as boxes nothing reaches?**

    An old profile can hold library actions that no binding uses. The converter now keeps each one as a box nothing
    reaches (it shows in the editor where it was placed, with the "nothing reaches this box" hint) and lists it in the
    converter's report. A builder checked the engine's code: such a box never runs (not at Run, not at Stop, not at a
    mode change), because the engine only builds what a binding reaches.

    - a) (recommended) Keep them and list them in the report (built this way now). Nothing from the old file is lost.
      Effort: none.
    - b) Leave them out and list them in the report as "not carried over" (the original file in the Old layout folder
      still holds them). Effort: agent fix, 3-8 min.

3. **Wait rounds in the Path row and the editor's lights: number only the rounds of a loop?**

    The spec says each round of a Wait LOOP is its own record, marked "round N" (06 S196), and a box in a Wait loop shows
    "round 3" (16 S108). It does not say what a plain Wait delay (no loop) shows when its delayed send goes out later.

    - a) (recommended) Only a Wait box in a loop numbers its rounds. A plain delay's later send is its own record with
      no number. (Built this way now.) Effort: none.
    - b) Number every delayed send from a Wait box, loop or not. Effort: agent fix, 3-8 min.

4. **Inputs that have a name but no binding: list them in the converter's report?**

    The file writer never writes an input that has no binding (04 S68). So when the converter meets an input whose
    bindings reach nothing, the input's name and OSC id cannot be kept without changing every normal save as well.

    - a) (recommended) The writer stays as it is; the converter lists each such input by name in its report as not
      carried over (built this way now). Nothing is lost silently, and normal saves do not change. Effort: none.
    - b) Change the writer so an input with a name or OSC id is saved even with no binding. Normal saves change too: an
      input whose last binding you remove would keep its name. Effort: agent fix, 3-8 min, plus a spec change to 04 S68.

## From wave 3 (test data, guards, the map)

5. **Tests that compare with answers the old Python program recorded, where the answer shows the old format.**

    Many tests compare the new program with answers the old Python program recorded. After the test files are
    converted, the inputs are in the new format, but some recorded answers still show the old format (old action lists
    or the old top action), because Python never gave an answer in the new format. Your answer 21 dropped whole tests of
    this kind for two groups. The known files: the window placement answers (690 cases, where every case also holds the
    two pane settings that are being removed), the unknown-sections answer (question 6), and 6 cases of the History
    description answers. Others are found when the test data is converted.

    - a) (recommended) Make the new program give the affected answers again, and check that each change touches only the
      old-format parts. Any other change is reported as a fault and never accepted. The tests are renamed, since they no
      longer hold only Python's answers. Every case is kept. This is how the 8 stored action outputs were redone today.
      Effort: no timing data; rough guess one small generate-and-check step per file.
    - b) Drop only the cases whose answer depends on the old format, and keep the rest. Against: some files would lose
      all their cases (every window placement case holds the pane settings). Effort: rough guess, small per file.
    - c) Drop each such test whole, as answer 21 did. Against: it also drops the cases that still hold. Effort: small.

6. **The saved answer for "unknown sections are dropped on save": change only its version number?**

    A test loads an old file with a comment, a namespace and an unknown section, saves it, and compares the result byte
    for byte with what Python saved. The new program always saves version 17, so Python's recorded `version="16"` can
    never match. Nothing else in that file changes in the new format.

    - a) (recommended) Keep Python's recorded text and change only the version number to 17. If anything else then
      differs, it is reported as a fault in the new program. Effort: agent fix, 3-8 min.
    - b) Make the new program write the answer again and check that only the version line changed. Against: if the new
      program is wrong, the new answer would pin the fault. Effort: the same.
    - c) Drop the test. Against: it is the only test that unknown sections, comments and namespaces are dropped on
      save. Effort: none.

7. **Map to Mouse in a box nothing reaches: which settings should its dialog show?**

    Map to Mouse shows its Button mode and its Motion settings by the type of the input it is on (button, axis or hat).
    In the new editor a box takes the type of the connections that reach it (16 S6). A box nothing reaches (after a
    delete, or an unused action kept by the converter, question 2) has no type, and the spec does not say what its
    settings show. In the old tree editor every action sat under a binding, so this never came up.

    - a) (recommended) Show the Button mode and all three Motion parts (button, axis and hat) until a connection gives
      the box a type; then only that type's part. The box's saved settings stay visible and can be changed before it is
      connected. Effort: part of the wave 2 forms work (no extra step).
    - b) Show none of the type parts until a connection gives the box a type. Against: settings the box holds cannot be
      seen or changed until it is connected. Effort: the same.

8. **A word in the glossary that differs from the word the built program shows: which wins?**

    The glossary rows for Stage 1 were approved before the build. At the end of the stage, the map keeper checks the
    built program's words and the Help against them. No rule says what happens when they differ.

    - a) (recommended) The glossary wins: the program text or the Help is changed to the glossary's word in the end-of-
      stage fix round, and every difference is listed for you in the stage report, so you can ask for a glossary change
      where the built word is better. Effort: part of the end-of-stage fix round.
    - b) Each difference comes to you as a spec change first, and the code waits for your answer. Against: one question
      per word, and the build waits. Effort: the same, plus the waits.

## Taken as recommended overnight (question 9 a)

The wave 2 addendum's section 7 (claude/plans/2026-12-23-binding-flow-stage1-wave2-addendum.md), 21:20:

1 a) the control box dialog keeps its changes until OK (one Undo step "Edit <control>"; Cancel drops them).
2 a) every Sensitivity Save and Remove is one step per axis on the one Undo list.
3 a) keep the Python-recorded replays and trim only what the spec removes, with a small script run once by each group
   the script is kept with the stage records under claude/audits/ (the addendum's a), consistent with the user's U1 a).
4 a) one settings dialog at a time in the Binding Flow Editor.
5 a) First axis / Second axis rows use the press-to-pick listener (qml/InputListener.qml); no Use This Axis button.
6 a) flowEditor.binding.add {device, control, mode, to?, kind?}: with `to` it also connects, one Undo step.
7 a) ANSWERED by the user at 21:30: "7 approved as recommended, Run just runs". Run just runs: an open box settings
   dialog keeps its changes and its OK works again once the profile stops; 06 Q6's question goes and G12 is reworded.
8 a) Undo puts that device's layout back in its own saved layout, whichever device is shown.
9 a) keep the Appearance settings that still act, renamed for the rows that remain; drop the ones with nothing left.
10 a) bindings.list gives input.custom_name and inherited_from in stage 1.
11 a) the Setup tree lists a Keyboard entry with the keys that have bindings (Not bound lists no keys); pressing finds
   joystick buttons, axes and hats only, not keys or the Logical Device.
12 a) Insert > Action... is a submenu of the kinds that fit, in the Add Action Menu's order.
13 a) Help > Keyboard Shortcuts... (Ctrl+K), id flowEditor.shortcuts.open; added to 16 S60.
14 a) a new "current mode is" test starts on the dialog's own mode; 16 S45 and 05 S195 reworded.
15 a) a lane is drawn at most as tall as the chart's visible height less the next lane's title row; taller lanes scroll.

Later overnight decisions (21:45):
- Update your files window wording the spec does not give (CONVWIN): the unused-action lines (amber, under each file),
  "The file was converted and checked." for a single file, and no Close button when no clean-up is offered: taken as
  the writer wrote them; checked against the glossary at the end of the stage (U4).
- The What's New bar shows only after the Update your files window (01 S268): SHELL holds it while that window is open.
- Edit counting in a box settings dialog: nothing counts as a profile edit until OK (16 S83).
- The Current Mode test value is the string "6", like the other operator entries.
- The control API (API group, 21:45): seven details the spec leaves open, taken as the writer chose them; the list is in
  its report (section 8), e.g. `changed` is a list of names, and an inherited row reports the asked mode with
  `inherited_from` naming its own. actions.types keeps its `type` and `settings` keys; the spec's wording is fixed.
- Wave 2 addendum question 16 (added by its review): a box's place on the control API is the saved place everywhere a
  box is named (bindings.get shows it, flowEditor.box.move takes it); a point with no box yet (select.area, box.add,
  a drop) is a point on the drawn chart. 13 S125 and S170 get reworded to say which. Taken a) overnight.
- The Trace line for an OSC feedback row that names several copies of a box reads "action <its first id> (+n copies)" (OSC group). Taken overnight.
- Sensitivity Save on several selected axes now makes its pieces per axis (the old program shared one set across them);
  this follows answer 2 a) (one Undo step per axis). Taken overnight; the replay test now checks counts and wiring.
- Undo after a mode is deleted (16 S91, 04 S46; job 61 item 2): only the parts of a step that name the mode go; a step whose boxes still exist keeps the rest, like a page Discard. My choice: the writer recommended dropping a combined step whole when its page part names the mode; the box and I chose the split, so a profile change you can still undo is not lost. Easy to reverse if you prefer the whole step to go.
- Your own files at the overnight install: when the new build first starts on your PC, the Update your files window is read back and closed with Not Now, so none of your profiles, Device Library configurations or OSC file is converted overnight; converting them is your choice in the morning (your data folder is backed up first either way). Every conversion check runs on a test copy.

Later overnight decisions, pass 4 (2026-12-24; taken as recommended under your answer 9, to be confirmed; each is easy to reverse by changing the statements it names):
- An id is one id however it is written (braces, capitals, urn:uuid:, no hyphens), on every way in (a profile file, a kept copy, History's restore, a Device Pack apply, a Library copy, a control API import, a Library file); only the adding ways in (Device Pack apply, Library copy, control API import) give an incoming box or connection whose id is taken a fresh one, so nothing already in the profile is replaced; a kept copy and History's restore keep their ids (04 S109, S74).
- In test mode, Delete Old Files, Log Files Clear and a plugin's Remove put files in a fake Recycle Bin inside the test home and never in the real one; a path outside the test home is refused (13 S189). This is what lets a test press Delete Old Files safely.
- "A box's settings dialog has edits not applied" already holds back the control API's writes and the plugin Applier (your earlier decision). New tonight: the control box's dialog (16 S85) counts in that one fact (05 S21, 13 S58 (4), 15 S9), and the Sensitivity window's Save waits on it too, until the dialog is applied or cancelled (05 S155).
- An edit that leaves a box's settings as they were, including a Condition's states and logical operator, writes nothing and adds no Undo step (05 S24).
- A proposal for later, not done: most saved test answers (goldens) have no way to write themselves again, so tonight's regenerations used throwaway capture edits, kept as records under claude/audits/2026-12-23-binding-flow-stage1/. One shared "compare with the saved answer, or write it with GOLDEN_WRITE=1" helper per crate (the rows tests already have one) would make that a single command. Your choice whether to add it.
- A proposal for later, not done: the control API finds a window by its shown title, and by a fixed key only where the title changes with the content (the Binding Flow Editor, whose title has the file name; the shortcuts windows). Every window could carry a fixed key so a script never depends on a title's wording. Your choice whether to add it.
- Wording, my choice: while a box's settings dialog is open, the binding pages' greyed Undo and Redo say "Close the box's settings to undo." / "Close the box's settings to redo." (05 S36: Undo waits while a dialog is open; the old words named the action pane, which is gone). Easy to reword.
- A follow-up for later, not done: each box kind now declares which modes its settings name (used tonight so Undo after a mode delete drops the right parts, with a guard that it agrees with the old code). Renaming and deleting a mode still use six older hard-coded readers; moving them onto the same declaration would leave one owner. Your choice when.
- Small clean-up, my choice: the Sensitivity window's Response Curve editor (a detached editor) no longer raises an old "no root action" error after its label is set; that copied the old Python layout, which version 17 doesn't have. Nothing on screen changes.
- Taken as recommended overnight, to be confirmed (08 S116 with S15, 16 S97): importing the same Device Pack file again after moving a box shows Import Ignored; places are left out of that check like every other comparison, and your moved box keeps its place.
- Taken as recommended overnight, to be confirmed (08 S141 with 16 S97): a box's place is never recorded as a change in History (a move makes no entry), but an entry keeps the box's place, so History's Restore puts the box back where it was. S141's words get reworded to say so.
- My choice (wording): with no device shown on Device Bindings (only when there are no sticks and no modules at all), the layout controls are greyed with "Plug in a device to change its layout.", and the control API refuses the same edits; before, an edit there held a layout that Save then dropped.
- A proposal for later, not done (needs a picture first): what View > Device Bindings shows when there are no devices at all (greyed, an empty-state screen with a next step, or the Logical Device page instead).
- Waits for you (a safety rule): in a test copy, a zip path typed by hand outside the test home is still accepted; refusing it would make 13 S137 / 16 S283 stricter. The default the window suggests is now always inside the test home.
- Answered by you on the box (04:09): Windows Update on the build VM is paused until 2026-12-31 and automatic updates are off by policy. To do after the install: turn it back on (the undo is in the box's notes\decisions.md).
- ANSWERED by you (04:14, "then approved as recommended"): in a test copy a zip outside the test home is refused; Save Zip and Convert is greyed with "In a test copy the zip must be inside the test home." (13 S137, 16 S283).
- ANSWERED by you (04:21, "approved as recommended"): (2) the stop words are the test's own in both the chart and Trace's Path row ("stopped here: Button 5 isn't held (nothing on false)" / "not run: Button 5 isn't held"; 06 S196, 16 S109); (3) while the editor is open, each axis event in a rate window builds its record and the newest is sent, so the last label is real (06 S203, 16 S110).
- A proposal for later, not done: tests silently see no box kinds unless something filled the list first (tonight: one shared start-up step for the tests); a stronger fix makes any kind lookup on an empty list fail at once.
- A proposal for later, not done: the line under a box's name on the chart ("750 ms", "1 test") is built in one place that lists kinds by name; each kind declaring its own line is the cleaner owner.
- Small, accepted: after Swap Devices, the "what refers to this control" list can show its rows in a new order (it follows the file's order; the spec doesn't fix one). Recorded on the map.
- Wording clarified, my choice (16 S79): the dashed ↺ connection is the one that goes back to an earlier box along the chart's own walk; it need not leave a Wait box (BF-W1-25).
- For you (instruction files are yours): the 1,500-line file rule's guard (test_file_sizes.py) now also covers tools/, after job 65 split tools/gremlin_mcp/server.py (2,535 lines) into 12 files by subject; .claude/CLAUDE.md and AGENTS.md could say the rule covers tools/ too. Recommend: yes, one sentence each; I haven't edited them.

Ideas study (2026-12-24, six Opus analysts + one reviewer; full text in the lead's scratch IDEAS-STUDY.json): all six RECOMMENDED for AFTER Stage 1, none now:
- Shared golden-write helper: after Stage 1, as one owner in core behind a test-only feature, and the switch must report what it rewrote and fail (never pass quietly), with the difference-checking scripts as a shared tool in the same batch. About 40-45 min for the tests the next stage changes.
- A fixed key per window: after Stage 1; 36 windows already have an action-list key, only 3 declare the windowKey the window calls read; needs your yes on 13 S6 (windows named by title); one name per window (align objectName). About 15 min.
- One owner for mode-holding settings: after Stage 1, and only after the loud empty-table check (else a missing install would silently rename nothing). About 20-40 min. Found: rename_mode_in_copy is dead code: deleted NOW (no behaviour change).
- Device Bindings with no devices: after Stage 1; a fresh install never sees it (Keyboard, OSC and Logical Device cards always exist); only when every card is hidden. Best option: open the Logical Device page; test for no INPUT card. 1-4 min plus a spec line.
- Fail loudly on an empty kinds table: after Stage 1. But the study FOUND A REAL BUG, being fixed NOW in Stage 1: at every start the Add Action Menu order and hidden kinds were wiped (the kinds were read before they were installed; 05 S6/S7). Interim tonight: one log line when the table is read empty.
- Each kind declares its chart line: after Stage 1; nothing on screen changes; about 38 files; Response Curve's shown names would have to move down a crate.
- CONFIRMED by you (04:50, "ok, all are approved as recommended"): every overnight decision above as recommended (keep), items 32 (the curve editor's old error stays removed) and 33 (a key per window: after Stage 1), the six ideas as after Stage 1 (now on claude/todo.md), and the file-size rule's wording for tools/ (written in .claude/CLAUDE.md and AGENTS.md).
- CONFIRMED by you (04:56, "all approved as recommended"), the decisions made after 04:50 (25 items):
  1. Undo after a mode delete: a part goes only if the side Undo puts back names the deleted mode, or the delete changed its box.
  2. Older Undo steps are judged against the profile they will meet after the newer steps are undone.
  3. A Condition shared by bindings on two sticks leaves out the PRESSED stick's name.
  4. The stop reason writes the device first ("Throttle Button 3 isn't held"), as the chart does (06 S196 example).
  5. The Wait help is corrected: a loop goes back through a Wait box to an earlier box; a box never connects to itself (16 S7).
  6. The status line keeps the row chips' ⚠ when vJoy can't send.
  7. A disabled page action asked through the control API answers {ran:false, reason} (13 S121).
  8. 01 S66 gains a third exception: Device Bindings' layout rows are greyed with their reason.
  9-11. Undo/Redo say "Close the box's settings to undo." / "...to redo." everywhere, from the shared style file; 06 S203's old sentence kept as (was: ...).
  12-19. Faults fixed per the spec (box note value out, hat words, Wait round light, action.list enabled, the Device Bindings QML error, the version 18 message, the Add Action Menu wipe at start); 16 (Find) was not a fault: a pin test only.
  20-25. Build and check: the two test-file splits, their map tags in the same commit, the dry-run routing, no empty-list measurement now, the Sensitivity test per answer 2 a, D1's key-name fix in scope.
- ANSWERED by you (05:04, "approved as recommended"): (1) deleting a mode takes it out of Change Mode targets; a Change Mode left with no target is unfinished (04 S46); (2) a box whose settings can't be read is kept as written, not run, marked and listed in Health, and every save keeps it (16 S5).
- ANSWERED by you (05:09, "approved as you recommended"): a Change Mode left with no target after a mode delete is KEPT, saved with its connections, shows its warning and is listed in Health (not unfinished, which would leave it out of the save); 04 S46 reworded. Also yes to dry-running the conversion on a copy of your data folder after trial build 2.
- ANSWERED by you (05:37, "all approved as recommended"), the more-approved-work set: (1) the overnight rule stays in force for the rest of Stage 1, daytime too, with a batch list about every 2 hours (feature removal and safety still wait); (2) read-only scouts and checks that serve already-approved work start without asking, a study on its own subject is still asked; (3) Stage 2 is written on side branches now, merged only after Stage 1 is installed and checked: first one list of the Stage 2 questions with recommendations, then group A once its contract is checked; (4) questions come in batches, hourly or at 5, blockers at once; (5) the converter lists every dropped input, a nameless one by its control (16 S317).
- ANSWERED by you (05:47, "approved as recommended"), the 05:50 set: (1) a quick tap keeps the press's lights with the release's (16 S107, S112); (2) program.exit refuses while the update window converts, even with discard: true, "The files are being converted." (13 S61); (3) the shared save flushes before its swap (01 S242).
- ANSWERED by you (06:05, "approved as recommended"): a value changer inside a Condition with actions after it is converted to connections from the end of each branch, not refused (16 S314); found by the conversion dry run on a copy of your data folder (your "test profile Gremlin Platforms.xml" was refused).
- CONFIRMED by you (06:18, "approve 1a"): keep and build the quick-tap change (16 S107, S112). The reason, proven by test: a Smart Toggle's press sends the output and its release stops at the toggle, so the release's lights replaced the press's and the output box was never seen lit; the same holds for any binding whose release stops earlier than its press.
- ANSWERED by you (06:37, "all approved; Your Stage 2 questions (56), readable version"): every Stage 2 question takes its recommended a); the record is claude/plans/2026-12-24-binding-flow-stage2-questions-answered.md.
- ANSWERED by you (07:12, "approved as recommded"), the 07:05 batch (claude/plans/2026-12-24-batch-list-0705.md): the Stage 2 words table approved with all 12 alternatives; the converter's dropped-input line becomes "Button 3 in mode Default wasn't carried over, because none of its actions led anywhere." (16 S317); the 16 calls since 05:00 confirmed.
