# Page 16, section 8, part 5: Preview and the logic checker (DRAFT)

Draft by the agent for part 16-preview-hints. Started 14:56, finished 15:08 (clock, this PC). Nothing in the repo was changed.
Sources read: `claude/plans/2026-12-23-binding-flow.md` (R21, R22, C7, C8, section 7, decisions H and K, correction 4),
the notes (decisions H, K, logic helper), the code map (H, logic checker, findings 6 and 7), pictures `06-flow-editor-preview.png`
and `08-flow-editor-hints.png`, spec pages 01, 02, 04, 05, 06, 13, the glossary and the writing guide.

The lead gives the real S numbers. Inside this draft the new statements are N1, N2, ... Every statement ends with the same tag:
`[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage 3)`.
"The Flow Editor" means the Binding Flow Editor. Page numbers with S numbers point at existing statements.

Decision letters used: H (Preview on the real engine with fakes), K (the words), helper (the logic checker; the notes call
it "logic helper", the design table calls it "helper"; the lead may want to give it a letter).

---

## A. New statements: Preview

**When Preview is there**

- **N1** Preview should work only while the profile is stopped. While the profile is running, the Flow Editor offers no Preview
  (its start item is greyed, with the reason "The profile is running. Stop it to use Preview.") and shows the live view instead
  (page 16, live layer). Cross-refs: 04 S49 (editing while running), 06 S196 (the reason record exists only while the profile
  is running), 13 S147 (`binding.explain` still refuses while stopped; Preview is not a way around it and changes nothing there).
  [tag: D-BINDING-FLOW (H)]
- **N2** Preview should start and stop from the Flow Editor and be on only while the Flow Editor is open; closing the Flow Editor
  stops Preview. Stopping Preview lets go of every held control, ends every Wait loop and every timer, and forgets Preview's memory.
  Cross-ref: 05 S162 (the Sensitivity window's Preview is a different, always-on view; the word is the same on purpose, glossary
  row 95). See Question 1 for where Preview is started. [tag: D-BINDING-FLOW (H, K)]
- **N3** The Flow Editor should say that Preview is on in three places: the bar across the top of the canvas
  ("Preview: nothing is sent to vJoy, keys, sounds or programs."), the top right of the menu bar ("Not running · Preview"), and the
  status bar (Preview, its mode, and the last thing it would have sent). The status bar keeps saying "The profile is stopped."
  [tag: D-BINDING-FLOW (H, K)]

**What Preview runs**

- **N4** Preview should run the real engine, built on its own from the open profile: the same actions, the same one memory per
  box (R2), the same Tempo, Double Tap, Smart Toggle, Macro and Wait timing, on the real clock. It is not a separate simulator and
  it does not use the explainer's "what would run" (13 S147). Cross-refs: 06 S100 (the input thread and the Run timers), 06 S36
  (Pause), 06 S38 (a release after a mode change reaches the bindings of the mode where the press happened), page 16 (the Wait
  action's rules). [tag: D-BINDING-FLOW (H)]
- **N5** Preview should build the profile the way the Run does, so it leaves out what the Run leaves out: an unfinished box and the
  boxes of a loop that has no Wait box (R4; Health names the loop). A Preview of a profile that can't be built at all says why in
  the bar and the status bar, in the form of the writing guide (what happened, why, what to do), and nothing starts.
  [tag: D-BINDING-FLOW (H)]
- **N6** Preview should need neither the controllers nor the output devices. A binding on a controller that isn't plugged in is
  worked by hand like any other; an output on a vJoy this PC doesn't have still shows in the would-send list. Cross-ref: 03 S150
  (an unplugged device's map still edits and shows). [tag: D-BINDING-FLOW (H)]
- **N7** Preview should keep its own state apart from the program's: its held controls, its mode, its pause, its Toggled on states
  (02 S41a) and its action memory belong to Preview. Starting, using or stopping Preview should change nothing the program keeps
  (the input state the Sensitivity window reads, 05 S162; the real current mode; a later Run's memory), and a Run started after
  Preview starts from nothing, as today. [tag: D-BINDING-FLOW (H); correction 4]

**Working the logic by hand**

- **N8** With Preview on, clicking a control box should press that control and clicking it again should release it (a "held"
  line under the box's name says which). A button, a key and a hat direction work this way; an axis box gets a small slider and the
  value rides along the lit connections. Cross-ref: 05 S161 (Condition's tests: Toggled on, Pressed). [tag: D-BINDING-FLOW (H)]
- **N9** Preview should let you set, by hand, the state of any control a Condition tests, whether or not that control has a
  connection to anything. Beside each such Condition the editor shows a small line, for example "T.16000M · Button 5 (set by
  hand): held", with a drop-down for the state (held / not held; an axis gets a value; a hat gets a direction). The test of the
  Condition uses that state. [tag: D-BINDING-FLOW (H)]
- **N10** Preview should have its own mode, picked from a **Mode** drop-down in the Preview bar. The "current mode is …" test (R5),
  the mode lanes' words ("active in Preview" / "not active") and the inherited paths all follow Preview's mode, never the program's
  current mode. Cross-refs: 04 S-mode inheritance statements (the lead to cite the exact S numbers), R8 (lanes). See Question 2 for
  the mode it starts in. [tag: D-BINDING-FLOW (H)]
- **N11** The Preview bar should have **Release all**, which lets go of every control Preview holds (the controls pressed by
  hand; Preview's own held outputs in the would-send list show their release), and **Stop Preview** (N2). [tag: D-BINDING-FLOW (H)]
- **N12** Inside Preview, **Change Mode** should change Preview's mode and **Pause** / **Resume** should pause and resume Preview
  only. The program's current mode and pause stay as they are. Cross-refs: 05 S93 (a Change Mode to a mode the profile lacks is
  ignored), 06 S36 (what Pause drops). [tag: D-BINDING-FLOW (H)]
- **N13** A Wait loop should keep going in Preview as it would in a Run: while the control is held, for its rounds, or until
  pressed again; **Release all** and **Stop Preview** end it; a mode change doesn't (R4, edge cases). [tag: D-BINDING-FLOW (H)]

**What Preview shows**

- **N14** Preview should light the path each press takes with the same lights as the live view: the lit connections, the box
  where the path stopped with its reason, values on lit connections, and the fade after 2 seconds (R14). It reads the same reason
  record as the live view and the Path row (06 S196), through Preview's own observers. [tag: D-BINDING-FLOW (H, G)]
- **N15** The Flow Editor should show, under the canvas, a **WOULD SEND (nothing was sent)** list, newest first. Each line has the
  time (to the millisecond), what would have been sent ("vJoy 1 Button 7 = on", "Key F5 press"), and where it came from
  ("Button 2 → Condition (true)", "Wait, round 3"). [tag: D-BINDING-FLOW (H)]
- **N16** The would-send list should cover every output: vJoy, keyboard, mouse, Xbox, Logical Device, Send OSC, Play Sound, Text
  to Speech, Run Command and Load Profile. None of them leaves the program. Send OSC, Play Sound, Text to Speech, Run Command
  and Load Profile are only listed, as "would …" (for example "would play …"); Load Profile does not load anything. Cross-refs:
  09 (OSC output and its Monitor: Preview's lines never reach the OSC Monitor, 05 S111), 06 S21 / 05 S100 (held keys are released
  at Stop; in Preview only the list shows it). [tag: D-BINDING-FLOW (H)]
- **N17** An output the PC can't send to (a vJoy it doesn't have) should show in the would-send list and on its box in red, as
  "would send here · vJoy 4 isn't on this PC". A Condition that tests a control that isn't there is set by hand (N9), so it
  doesn't stop the path. Cross-ref: 01 S197 (Health stays the owner of a missing output). [tag: D-BINDING-FLOW (H)]
- **N18** Script bindings should not run in Preview. The editor lists them as "not in Preview", so a missing line in the would-send
  list is never a mystery. Cross-ref: 06 S103 (script callbacks run on the input thread in a Run). See Question 3 for where the
  list is. [tag: D-BINDING-FLOW (H)]

**Nothing leaves the program**

- **N19** Nothing Preview does should reach a real output. No vJoy button or axis, key, mouse move, Xbox button, sound, speech,
  OSC message, program or profile change leaves the program, and no real output is held or released. [tag: D-BINDING-FLOW (H)]
- **N20** Nothing Preview does should reach what listens to a running profile. Its presses are not counted by the binding counters
  (06 S197), not recorded by Session Record, not shown in Trace's Path row (06 S196), the input latency figure (13 S90) or Monitor.
  Preview reports to its own observers only (correction 4). [tag: D-BINDING-FLOW (H); correction 4]

**Editing while Preview is on**

- **N21** The profile is stopped, so editing stays allowed in the Flow Editor (04 S49 doesn't apply). Each edit rebuilds Preview, and
  the rebuilt Preview starts with its held controls let go and its memory forgotten; Preview's mode and the by-hand states stay.
  See Question 4. The Action Library stays usable (picture 06). [tag: D-BINDING-FLOW (H)]
- **N22** Preview should not change the profile. Its held controls, hand-set states, mode and would-send list are not saved in the
  profile, are not in History and don't mark the profile as changed. [tag: D-BINDING-FLOW (H)]

**Ways in**

- **N23** Preview's gestures should each be a declared control-API action with arguments for the drags: start Preview, stop Preview,
  press and release a control, set a control's state, set the mode, Release all. Cross-refs: 13 S119, S120, S125, S127 (declared
  actions, ids, drags, the guard). [tag: D-BINDING-FLOW (H)]

---

## B. New statements: the logic checker (hints)

- **N24** The Flow Editor should check the open profile's connections and show hints about likely mistakes. A hint never stops
  anything: not editing, saving, starting the profile, or Preview. [tag: D-BINDING-FLOW (helper)]
- **N25** The checker should work out its hints when the connections change (an edit, an Undo, a Redo, a profile opened), not on
  every press, and it keeps no saved state: hints aren't in the profile and aren't in History. It reads the same chart the editor
  draws, so a hint can't disagree with what the editor shows. [tag: D-BINDING-FLOW (helper)]
- **N26** A hint should show as an amber **!** mark on the box it is about, with the hint's sentence as a note when you hover over the
  mark. Selecting the mark's box keeps the note on screen. [tag: D-BINDING-FLOW (helper)]
- **N27** Hint 1, **a Condition with nothing on false**: the Condition's box gets a mark and the note "When the test is false
  nothing happens: nothing is connected to false." The Condition's test and its true side may be anything. Cross-ref: 06 S196
  (the Path row says "not run: condition false" for the same case). [tag: D-BINDING-FLOW (helper)]
- **N28** Hint 2, **a timing box fed by two controls**: a Tempo, Double Tap or Macro that repeats while held, with connections
  from two or more different controls, gets a mark and the note "Two controls feed this <box name>: their presses mix (they share one
  memory). Fine if you meant it." (picture: "this Tempo"). Cross-refs: R2 (one box, one memory); 05 (Tempo, Double Tap, Macro, Smart
  Toggle settings: the lead to cite). See Question 5 for whether Smart Toggle belongs here. [tag: D-BINDING-FLOW (helper)]
- **N29** Hint 3, **two controls setting one output**: when two different controls in the same mode, inheritance counted, send the
  same output, the output box of the one the mode runs second gets a mark and the note names the other control and where it comes
  from, for example "In Combat, vJoy 1 Button 5 is also set by Button 3 (inherited from Default): two controls may fight over
  it." Cross-refs: 01 S161 and S197 (Health's **Used twice** is the same rule); see Proposal 1 and Question 6. [tag: D-BINDING-FLOW
  (helper)]
- **N30** Hint 4, **a box nothing reaches**: a box with no connection leading to it from any control (directly or through other boxes)
  gets a mark and the note "Nothing reaches this box: no connection comes in." Cross-ref: R2 (the box never runs). [tag:
  D-BINDING-FLOW (helper)]
- **N31** The status bar should count the hints, "Hints: 4 (click to go through them)". Each click selects the next hint's box,
  brings it into view and shows its note, in the order of the chart (mode lanes top to bottom, controls, then left to right).
  After the last hint the next click starts again. See Questions 7 and 8. [tag: D-BINDING-FLOW (helper)]
- **N32** The checker should not repeat Health. A broken output, a missing device, a binding with no actions and a control that isn't
  plugged in stay Health's (01 S197); the checker adds no hint for them. [tag: D-BINDING-FLOW (helper)]
- **N33** Hints should work the same with Preview on. Preview's presses don't change them, and a hint's mark shows beside the lit
  path. [tag: D-BINDING-FLOW (helper, H)]

---

## C. Changes to existing statements

1. **06 S197 (binding counters).** Current text, first sentence: "After `bindings.stats {start}` (13 S149), the wiring counts how
   often each binding ran and when it last ran, and, per device, the events heard and dropped."
   New text, added after the sentence: "A Preview of the Flow Editor (page 16) is not counted: its presses never reach the counters."
   Why: correction 4; Preview's wiring is built from the same code and would report to the program-wide observer list otherwise.
2. **06 S196 (Path row).** Current text, the sentence "While the Trace tab's Path row is selected, the wiring builds one reason
   record for each event of a control selected on the Trace tab." New text, added: "The Flow Editor's live view and Preview read
   the same record; Preview's events never appear in the Path row (page 16)." Why: one owner for the record, N14 and N20.
3. **01 S197 (Health).** No change to its text; add a cross-reference: "The Flow Editor's logic checker shows hints about the
   chart (page 16); a broken output and the other three checks stay here." Why: N32, so a reader of Health finds the boundary.
4. **13 S147 (`binding.explain`).** No change. The refusal "The profile isn't running. Start the profile, then try again." stays;
   Preview is the way to work a binding while the profile is stopped. A one-line pointer may be added to its help text. Why:
   avoiding two readings of "what would run" (decision H rejected the explainer as Preview's base).

---

## D. Proposals for the user (better designs, NOT written into the statements above)

1. **Hint 3 and Health's "Used twice" are one rule written twice.** Health (01 S161, S197) already tags a binding **Used twice**
   when the same output is sent by two or more different inputs in the same mode, inheritance counted (SEARCH-INHERIT, closed
   2026-10-12). Hint 3 is the same check. The design keeps "broken outputs" as Health's job but doesn't say "used twice" is Health's too.
   Proposal: one owner. The rule lives once (in Health's owner), the checker asks it, and the editor draws the answer as an amber
   mark on the box. The Health window keeps its list. This matches the rule "one owner per job" and stops two screens disagreeing.
   Effort: no timing data for this exact change; rough guess 1 agent, slightly less than writing the rule again.
2. **A way to dismiss a hint.** Two of the four hints ("Fine if you meant it") describe something that can be on purpose. As drawn,
   a deliberate choice keeps the status bar saying "Hints: 4" for good, which teaches people to ignore it. Proposal: **Ignore this
   hint** in the mark's menu, kept on the box in the profile (not in History), with **Show ignored hints** in the View menu. This
   adds a saved field, so it is the user's call; the design as approved has no dismissal.
3. **Hint 4 may be too noisy while building.** A box dragged out of the library and not yet connected is "a box nothing reaches". A
   hint at once, while you're still wiring it, nags. Proposal: mark such a box only after it has stayed unreached for a moment after the last edit
   (for example when the editor loses the box's selection). Behaviour for the user to approve; no pixels change.
4. **Show the "what would have run" list as a table of rows, not only text lines.** The would-send list is text lines. Rows with
   columns Time, Output, From would sort, filter and copy as text like Search's results (01 S161, S167). The design says list; the
   columns are a nicer way to say it.
5. **A Preview button in the menu bar's top right.** The picture shows "Not running · Preview" as plain text. Making "Preview" the
   place to click (a link-style item) puts the start where the eye already is. This is a layout choice; see Question 1.
6. **One "Preview" word in the status bar and the menu bar is enough.** The picture shows it three times (bar, menu bar, status bar,
   N3). If three feels like too many once built, the menu bar can lose it. No spec impact beyond N3.
7. **Preview press on the Setup tree.** The design presses by clicking a control box on the canvas. A control that the current
   filter hides ("Showing: T.16000M (4 controls)") can't be pressed. Proposal: double-click a control in the Setup tree also presses
   it in Preview (it already selects and filters). Not in the design, left out of the statements.

---

## E. Questions for the user (real gaps the design leaves open)

Numbers are within this draft only; the lead renumbers.

1. **How is Preview started?** The pictures show the Preview bar, "Stop Preview" and "Not running · Preview", but nothing starts it.
   - a) (recommended) **View › Preview** (checkable, with a shortcut) and the word **Preview** in the menu bar's top right is a click target
     (Proposal 5). It matches how View holds other modes of the same window; it is also a declared action (N23).
   - b) A **Preview** button in the status bar, nothing in the menus.
   - c) Preview starts by itself the first time you click a control box while the profile is stopped. It is quicker, but a click then
     does two things (select and press) and a click that meant to select would press.
2. **Which mode does Preview start in?** The picture shows Combat chosen, but the first start isn't described.
   - a) (recommended) The profile's startup mode, as a Run starts (04), so Preview begins where the real program would, and **Mode**
     changes it.
   - b) The mode of the lane or control currently selected in the editor. Handy while editing, but moves under you when you select.
   - c) The mode the toolbar's mode picker shows now. Surprising: the picker may hold a mode left over from the last Run.
3. **Where are the script bindings listed?** N18 says "listed as not in Preview".
   - a) (recommended) A line **Not in Preview** at the end of the would-send panel, naming each such control and mode, with a count in
     the bar ("2 script bindings aren't in Preview"). One place, always visible while Preview is on.
   - b) A grey **Script** chip on each such control's box in the chart. Seen where you press, but easy to miss on a big chart.
   - c) Both.
4. **What does an edit do to a Preview that's running?** The design says only "an edit rebuilds it".
   - a) (recommended) Held controls are let go, memory and timers are forgotten, Preview's mode and the by-hand states stay. The
     rebuilt engine always matches the chart and nothing stays stuck on a box that was deleted.
   - b) Everything resets, including the mode and the by-hand states. Simplest, but you re-set them after each tweak.
   - c) Keep memory too where the box still exists. Closest to "live editing", but it needs a rule for every kind of memory; no
     such rule exists.
5. **Does the "timing box fed by two controls" hint include Smart Toggle?** The design names "a timing box (Tempo, Double Tap, Macro
   repeat while held)"; the picture's legend says "timing". Smart Toggle's memory is shared in the same way (R2's example is two
   controls flipping one Smart Toggle, and a deliberate shared toggle is a normal use).
   - a) (recommended) No, the hint is for Tempo, Double Tap and a Macro that repeats while held, as the design names them. A shared Smart
     Toggle is a purposely shared memory.
   - b) Yes, include Smart Toggle and Chain (anything with a memory).
6. **Which outputs count for "two controls setting one output"?**
   - a) (recommended) Outputs where the last write wins: a vJoy button, axis or hat, a Logical Device control, an Xbox button or axis.
     Matches what Health's Used twice covers today (01 S161); the lead should check Health's exact list before the S number is written.
   - b) Also keyboard keys, mouse buttons and OSC messages. Two controls both pressing F5 is a common, harmless choice, so it would nag.
7. **What does the status bar show with no hints?**
   - a) (recommended) Nothing: the hint count appears only when there are hints, as Health's number does (01 S197, grey with no number).
   - b) "Hints: 0" always.
8. **Are hints counted for the whole profile or only for what the editor shows?** The picture counts four hints with five controls
   shown, so it isn't clear.
   - a) (recommended) The whole open profile; a click on a hint whose box the filter hides widens the filter to show it (a view
     change only, no Undo step).
   - b) Only the controls shown. The count then changes as you filter, which can look like hints appearing and vanishing.
9. **Does the would-send list survive Stop Preview?**
   - a) (recommended) No, it is cleared when Preview stops and when the editor closes; it is not an output the program keeps.
   - b) Yes, until the next Preview starts, so you can read it after stopping. It can mislead (it looks like something happened).
10. **What happens when the profile is started while Preview is on?** The design only says Preview works while the profile is stopped.
    - a) (recommended) Preview stops first (N2: held controls let go, loops ended), and the editor switches to the live view. Run and
      Preview never run together, so nothing can reach the real outputs by mistake.
    - b) The Run is refused until Preview is stopped, with a message. Safer still, but a person with the Flow Editor open can't start from
      the toolbar without a visit to Stop Preview.

---

## F. Tests the statements need

Each one must fail on the old code, or be new in kind (no such feature exists, so these start red because the code doesn't exist).

- **N1:** Preview refused while a Run goes; offered after it stops (a test on the Preview owner's start rule).
- **N2:** Stop Preview lets go of held controls, ends a Wait loop and a Tempo timer, forgets memory; closing the editor does the same.
- **N3:** the three places say Preview (a UI check on the editor opened through the control API; screenshot against picture 06).
- **N4:** one memory per box on the fake clock: two controls flip one Smart Toggle; a Tempo long press fires after its time; a Wait loop
  runs its rounds; each test runs the same bindings through the Run's build and Preview's and gets the same list of sends.
- **N5:** an unfinished box and a Wait-less loop are left out of Preview as of the Run; a profile that can't be built says why.
- **N6:** a binding on an unplugged controller and an output on a missing vJoy both work in Preview.
- **N7 and N20:** after a Preview session the program's current mode, input state, Toggled on states and binding counters
  are unchanged, and a second wiring's events don't reach the program's observers (the code map's slice 2 test).
- **N8:** press and release by hand, an axis slider, a hat direction reach the engine as events.
- **N9:** a Condition on a control with no connection answers from the by-hand state, and a missing stick doesn't stop the path.
- **N10:** the "current mode is …" test and the mode lanes follow Preview's mode, not the program's.
- **N11:** Release all lets go of every held control; Stop Preview ends everything.
- **N12:** Change Mode and Pause inside Preview leave the program's mode and pause alone.
- **N13:** each Wait repeat rule on the fake clock inside Preview; a mode change doesn't end the loop.
- **N14:** a press lights the connections taken, shows the stop with its reason, fades after 2 s; axis updates obey Trace's axis rate
  (correction 5's test also covers Preview).
- **N15 and N16:** every output kind lands in the would-send list, newest first, with time and source; Send OSC, Play Sound, Text to
  Speech, Run Command and Load Profile only list ("would …") and do nothing; the recording outputs hold everything.
- **N17:** a missing vJoy shows red "would send here"; nothing errors.
- **N18:** a profile with script bindings lists them as not in Preview and doesn't call them.
- **N19:** a guard test, with Preview running every action kind in the registry, that the real outputs received nothing (the host
  recorder and recording outputs hold it all; a real-port guard like tests-only-via-cargo-test).
- **N21 and N22:** an edit rebuilds Preview as Question 4 decides; Preview's state isn't in the profile file or History's compare.
- **N23:** each Preview action is declared, with ids in `action_ids.txt` (the control-API guard tests).
- **N24 and N25:** no hint blocks a save, a Run start or Preview; hints are recomputed after an edit, Undo and Redo, not on a press;
  nothing about hints appears in the saved profile (round trip) or History.
- **N26 to N30:** each hint on a small fixture: a Condition with and without a false connection; Tempo fed by one and by two controls;
  two controls on one vJoy button in one mode, in two modes (no hint), and through inheritance (hint); a box with and without an
  incoming connection (and one only reached through another unreached box).
- **N31:** the count matches the hints; the click cycles in the chart's order and wraps; a hidden box is brought into view (Question 8).
- **N32:** a broken output, a missing device and a binding with no actions produce no hint (Health's tests still pass).
- **N33:** the same fixture gives the same hints with Preview off and on.
- **Section C:** 06 S197 counters unchanged by Preview (see N20); the Path row never shows a Preview press (06 S196 test).
