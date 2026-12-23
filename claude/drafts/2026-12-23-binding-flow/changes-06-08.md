# DRAFT: BINDING-FLOW changes to pages 06 and 08 (changes-06-08)

Started 14:56, finished 15:01. Draft only: nothing in the repo was changed. The lead assigns real S numbers; here new statements are N1, N2, ... (numbered through the whole file) and a change to an existing statement quotes its current text first.

Sources read: `claude/plans/2026-12-23-binding-flow.md` (sections 3, 4, 5, 7, 8, 12), its notes and code map, the pictures 05, 06 and 09 in `final/`, `program-map/README.md`, pages 06 and 08 (sections 3, 8, 10, 11, 12), the statements on pages 04, 05, 10 and 13 named below, `claude/writing-guide.md` and `claude/glossary.md` rules (the words come from decision K).

Tag used on every new statement: `[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage <n>)`. Stage 1 = R1-R16 and R23, stage 2 = R17-R20, stage 3 = R21-R22 (design section 10).

Page 06 words: the engine here says "box" and "connection" as the design does. Where the spec text keeps today's words (action, list) for the part that does not change, it is left alone.

Ownership note: the Wait box's own settings and re-press rules (A.5, A.6), the Condition's mode test and the Preview window's behaviour belong to page 05 and the new page 16. This draft only states what the engine (page 06) and History / Device Pack (page 08) must do about them, and cross-refers.

---

# PART 1. PAGE 06 (runtime and outputs)

## 1.1 New statements for the engine (section 8; a new sub-heading "### The flow engine" after "Events while running")

- **N1** **One box, one live object.** The running profile builds one run object for each box, however many connections lead into it. A Tempo, Double Tap, Smart Toggle, Chain, Macro or Axis Delta box that has two connections in has one memory, one timer and one state. Two separate memories are two boxes. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.2)] (not built yet: BINDING-FLOW stage 1) Touches: 04 S71 ("a shared action stays": a box several controls reach is still one box), 05 S60 (Reference), 09 S157-S158 (OSC Feedback states). Replaces today's rule that a shared action gets its own memory in every place it is used.

- **N2** **A box runs on every arrival.** A box runs each time a connection brings it something, with the value that connection brings. It does not wait for its other connections. A test that needs two controls at once is a Condition box with All. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.2)] (not built yet: BINDING-FLOW stage 1)

- **N3** **Order of connections from one point.** The connections that leave one point run one after the other in the number shown on them, lowest first, all on the input thread (S100). A change of the numbers changes the order. A box that fails does not stop the connections after it (S35). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.3)] (not built yet: BINDING-FLOW stage 1)

- **N4** **Value changers pass their result only on their out point.** Response Curve and Axis Sensitivity pass the changed value only along the connections that leave their out point. A box on any other point, and the boxes beside the changer, get the value as it arrived. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.3)] (not built yet: BINDING-FLOW stage 1) Replaces today's rule that a list passes one value along, in order, to the actions after a changer. Cross-refs: 05 (the Response Curve and Axis Sensitivity statements; the lead cites them).

- **N5** **A loop needs a Wait box.** When the profile starts and a file holds a loop of connections with no Wait box in it, the profile still runs: only the boxes that form that loop are left out, the program writes one user-log line naming them, and Health names the loop (01, Health). A connection into a left-out box brings it nothing. The rest of the profile runs as normal. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.4)] (not built yet: BINDING-FLOW stage 1) Replaces today's failure: a loop stops the whole build at a depth of 64 and no binding of the profile runs. Cross-refs: S91 (a start does not fail because one control can't be read), 05 S99 (unfinished actions are left out of the Run), 04 (a connection that would make such a loop is refused when drawn; page 16 owns that statement).

- **N6** **Wait loops run on the input thread's clock.** A Wait box waits and repeats on Run timers on the input thread, as a Macro does (S65, S100), so a frozen window never stops a loop. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.5)] (not built yet: BINDING-FLOW stage 1)

- **N7** **Stop ends every Wait loop at once.** Stop ends every loop through a Wait box, as it ends a running macro (S20, 05 S92); no Wait timer fires after Stop (S30). A new Run starts with no loop running. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.5)] (not built yet: BINDING-FLOW stage 1)

- **N8** **A mode change does not end a Wait loop.** A mode change leaves a running Wait loop going; the release of the control that started a "while held" loop still ends it, also after a mode change (S38). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.5)] (not built yet: BINDING-FLOW stage 1)

- **N9** **A Condition keeps its branch for the release.** A Condition's release goes to the connection its press took, also when its test is "current mode is ..." and the mode has changed since the press. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (B)] (not built yet: BINDING-FLOW stage 1) Why it is needed: without it, a press in Combat that passed a "current mode is Combat" test would never get its release after a change to Default, and the output would stay held. Cross-refs: S38, S46, 05 S145 (a Condition keeps its branch memory).

- **N10** **The mode test reads the running mode.** A Condition's test "current mode is ..." is true when the running mode (the toolbar's mode; in Preview, Preview's own mode) is one of the modes listed. It reads the mode, not an input, so it never goes through the input modules (S46). A mode that is renamed or deleted is followed in the list like a Change Mode target (04 S44, S46). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (B)] (not built yet: BINDING-FLOW stage 1) Cross-ref: 05 owns the Condition's settings. See Question 1 (does a child mode count as its parent).

- **N11** **A Wait round does not count as a Logical Device hop.** A round of a Wait loop continues the chain of the event that started the loop, as a macro step does (S94a), so the rounds of one held loop never add up to the 8 hops. A real loop between Logical Device controls, with or without a Wait box in it, is still stopped after 8 hops. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.4)] (not built yet: BINDING-FLOW stage 1) See Question 2.

- **N12** **Each run has its own observers.** The profile's Run and each Preview has its own list of run observers. An observer added to one never hears the other. The program's own observers (the Trace's Path row, the binding counters, Session Record) belong to the Run. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 1) Replaces today's single program-wide list. Needed by N13 and N20.

- **N13** **The live layer has one observer, only while the editor is open.** While the Binding Flow Editor is open the program adds one observer to the Run; closing the editor removes it. With the editor closed the wiring does only the one check per event (S196). The observer hands what it hears to the window through a queue and never waits for the window (S101). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (G)] (not built yet: BINDING-FLOW stage 1)

- **N14** **The live layer sets its own axis rate.** The editor's observer passes an axis value on at most Trace's axis rate (0.1-50 a second, default 10, 01 S148), whatever the rate of the incoming events. The last value of a burst is the one shown. A button or hat event is never held back. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (G)] (not built yet: BINDING-FLOW stage 1) Today a path observer gets a record for every axis event (the rate check belongs to the Path row only).

- **N15** **Preview's presses reach nothing of the Run's.** A press made in Preview (stage 3) is not counted by the binding counters (S197), is not heard by Session Record, does not appear on the Trace tab, and does not change what OSC Feedback or a Home card shows for an action's state (09 S157, S158). A macro that plays in Preview does not hold up a later Run's Stop (S32). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) Cross-ref: page 16 owns Preview's behaviour.

- **N16** **Preview runs only while the profile is stopped, off the window's thread.** Preview's presses and its timers run on one program thread, never the window's thread, so a frozen window does not stop a Preview loop, as S100 says for the Run. Starting the profile ends Preview first: its held controls let go and its loops end, then the Run starts. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) See Question 3 (the "Run ends Preview" part is not in the design).

- **N17** **A moved box does not touch the running copy.** A box moved while the profile runs is saved in the profile and is not part of the Run: the running profile is the copy taken at Run start (S104), and a place changes nothing in it. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (F.3)] (not built yet: BINDING-FLOW stage 1) Cross-ref: 04 S49 (the approved line, written by the lead).

## 1.2 Changes to existing statements on page 06

### S35 (a failing action)

Current: "It should run the other actions of an event, and its release actions, when one action fails. [tracker: AU-16] [test: rs:core::wiring::tests::dispatch::a_panicking_action_does_not_stop_the_others]"

New: "It should run the other boxes of an event, and its release, when one box fails. A box that fails brings nothing along its own connections; the boxes on the other connections of the same point, and the other bindings of the event, still run." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.3)] (not built yet: BINDING-FLOW stage 1)

Why: with lists, "the other actions" were the ones later in the list. With connections the other boxes are the ones on the other connections, and the failed box's own onward connections need a rule. A failing Condition (S46: a missing stick) runs neither connection today (`Failure::Gremlin`), which this keeps.

### S36 (Pause)

Current (first sentence; the rest is unchanged): "It should, while paused, drop every input event, presses and releases alike, except for an input whose own sequence holds an action marked to always run (Pause and Resume, Load Profile); that whole sequence runs."

New: "It should, while paused, drop every input event, presses and releases alike, except for an input whose binding holds a box of a kind that keeps running while paused (Pause and Resume, Load Profile; the kind declares it, 05); that whole binding runs." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (C)] (not built yet: BINDING-FLOW stage 1) The rest of S36 stands. The editor draws a Pause gate on each path only while the profile is paused, and marks boxes that keep running (page 16).

Why: only the words change (a box declares "keeps running while paused", R6, in its own file). The rule stays today's: the whole binding runs. A tighter rule is listed under Proposals.

### S38 (release after a mode change)

Current (the part that changes; the rest, including the Smart Toggle latch, stands): "After a mode change, the event that ends an activation (a button release, a hat back to centre) should also go to the bindings of the mode where the press happened, so every action and script callback that acted on the press lets go: Map to vJoy, Map to Logical Device, Map to Keyboard, Map to Mouse, Map to Xbox, Send OSC, Hold macros, Chain, Tempo, Smart Toggle, Double Tap, Condition, Hat Buttons and buttons made from an axis range or hat directions. The new mode's binding still gets the event too."

New: "... Send OSC, Hold macros, Wait loops set to repeat while held, Chain, Tempo, ... The new mode's binding still gets the event too. A box that both modes' connections lead to is one box (N1) and runs once for each connection that brings it the release." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.5)] (not built yet: BINDING-FLOW stage 1)

Why: Wait while held must end on the release after a mode change (design section 7). The last sentence is N2 applied to a release; see Question 4, because it can run a shared box's release twice.

### S94 (loop between Logical Device controls)

Current: "A loop between Logical Device controls (a control's actions driving itself, A → B → A, or a macro Logical Device step driving its own control) should be stopped after 8 hops; the program writes one user-log warning and shows one notice per Run naming the loop, e.g. "Logical Device: a loop between controls was stopped (Axis 1 → Axis 1)"."

New: unchanged in rule; add: "(a control's boxes driving itself, A → B → A, or a macro or Wait loop step driving its own control)". [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.4)] (not built yet: BINDING-FLOW stage 1) S94a gets the same words ("a macro's or a Wait round's Logical Device step continues the chain", N11). S92, S93, S96 unchanged.

Why: design decision A.4 keeps the 8-hop limit as it is; a loop of connections (N5, refused when drawn) is a different thing from a loop between controls. The words stay apart: "loop guard" and "loop between controls" mean only the Logical Device's (glossary rows); a loop through a Wait box is "a loop" or "repeats".

### S100 (the input thread)

Current (the list inside the first sentence): "... and every Run timer (Tempo, Double Tap, Smart Toggle, pulse release, vJoy keep-alive) run there."

New: "... and every Run timer (Tempo, Double Tap, Smart Toggle, Wait, pulse release, vJoy keep-alive) run there." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.5)] (not built yet: BINDING-FLOW stage 1) Rest unchanged.

### S104 (the running profile is a copy)

Current: "The running profile is a copy taken when Run starts: a change made to the profile while it runs applies at the next Run."

New: same, plus: "The one change allowed while it runs, moving boxes (04 S49), changes no behaviour, so there is nothing to apply." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (F.3)] (not built yet: BINDING-FLOW stage 1) (this is N17 folded in; keep N17 or this change, not both.)

### S196 (Path row: the reason record)

Current: "**Path row: why a binding did or did not run.** While the Trace tab's **Path** row is selected, the wiring builds one reason record for each event of a control selected on the Trace tab. The record holds: the raw value; the claim result (no claim step for Xbox outputs, which have no claims); the mode; each binding considered, and why it ran or not (another mode, a condition that is false, written "not run: condition false (Condition: Button 3 of Throttle)" in the References list's words, ...; paused; out of range; a Condition with no false actions whose test is false is written "not run: condition false", and one with false actions that runs them is not "not run"); the actions that ran, including those inside the list a Condition ran, named "Condition (true actions)" or "Condition (false actions)", the outputs written, and the time between steps. It is written as PATH lines (axes at the axis rate limit, 01 S148). Cleared, the wiring does one check and builds nothing. The same record answers `binding.explain` (13 S147). In the same build, the input latency (`perf.latency`, 13 S90) is measured before and after (setting 13)." (full text on the page; the new text keeps every part not named here)

New text, the parts that change:

"... each binding considered, and why it ran or not (as before) ...; the boxes that ran, each with the connection it came in on and the connection it took out, so a path through a Condition, Tempo, Chain, Hat Buttons, Double Tap, Split Axis or any other box with several connections names the one taken ("Condition → true", "Tempo → long"); where a press stopped, the box and the reason (a Condition with nothing on false: "not run: condition false", as before); the outputs written, and the time of each step. A box that runs again (a Wait round, a box reached by two connections) is listed once for each time it ran, with its round. The record is written as PATH lines ... and feeds the Binding Flow Editor's live layer (N13). The same record answers `binding.explain` (13 S147)." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (G)] (not built yet: BINDING-FLOW stage 1)

Why: the record is flat today (names only: no box, no connection, only the Condition says which list it ran, FT-PATH-LISTS). The live layer needs the box and the connection. Making the one record connection-aware keeps one owner for "why did it do that" (decision G: not a second record). The Path row's text for a plain binding does not change. See Question 5 (how long one record may grow in a loop).

### S197 (binding counters)

Current: "After `bindings.stats {start}` (13 S149), the wiring counts how often each binding ran and when it last ran, ..."

New: add after the first sentence: "A binding is one numbered connection from a control's start in a mode: a control with two bindings in one mode counts each. What runs after that connection (a box several controls share, N1) counts for the binding that reached it. Presses made in Preview are not counted (N15)." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.3, H)] (not built yet: BINDING-FLOW stage 1) Rest unchanged.

Why: today a binding is "a place among the input's bindings" (the id's number n); under connections the design numbers each start connection, so this says it.

### Words that change without a new rule (no S tag needed, listed so the lead does not miss them)

- S25, S26, S33-S34 and S39-S40 keep their rule; S34 ("a child mode uses its parent's actions for inputs it leaves empty") is unchanged: the editor draws it as an inherited lane (B).
- S13 (the "Stop the profile to edit." note): the Binding Flow Editor greys its editing the same way (04 S49); no new text.

## 1.3 Section 3 (what it owns), 4 (entry points), 5 (talks to)

For the lead's map rows, from the code map:

- Engine owners move from "one run object per reference" to "one per box": `core/src/wiring/factory.rs` (`build`, `build_id`, the depth limit 64 and `BUILD_DEPTH_LIMIT` in `wiring.rs:16-17` go), `wiring/runtime.rs` (`build_binding_root`: the build error at 212-214 becomes "leave out the loop's boxes"), `wiring/actions.rs` (the `Action` trait: containers lose their lists; `waits_for_end`, `reset`, `work_out_centred` visit a graph), `wiring/dispatch.rs`.
- New row: "Observers per run" (`wiring/observe.rs`: a `Wiring` carries its own `Observers`, the program's registry is the Run's).
- New row: "The live layer's observer" (the UI crate; a queued hand-off, as `app/test_mode/main_run.rs` `RunEvents`).
- Section 4 gains: the Run's observer calls (`observers()`) stay; Preview's engine entry (`Wiring::build` + recording outputs, stage 3).
- Section 5 (talks to) gains: the Binding Flow Editor (page 16) as a reader of the reason record.
- Section 6 (threads): Preview's own thread (N16); the editor's observer is a producer on the input thread.

## 1.4 Section 10 (known gaps): add, close and rewrite

Add (names are working names for the lead to change):

- **BF-LOOP-BUILD** (open, D-BINDING-FLOW A.4; N5): today a loop of library actions stops the whole build at depth 64 and no binding runs (`factory.rs:310-315`, `runtime.rs:212-214`, test `a_library_loop_fails_the_build`). Closes when only the loop's boxes are left out. Also in this item: two graph walks have no loop guard at all (`core/action_analysis.rs:146` `extract_sequences`, `core/usages.rs:276` `leaf_actions`; code map nit 13, UNPROVEN: a damaged file with a loop could hang the axis row's warnings or Search's binding text); each gets a seen-set (stage 1, first slice).
- **BF-ONE-MEMORY** (open; N1): a shared Tempo or Smart Toggle has a separate memory in each place today (`factory.rs:353-385`). Closes with N1.
- **BF-OBSERVERS** (open; N12-N15): one program-wide observer list (`wiring/observe.rs:53-58`); Preview would be heard by the binding counters and Session Record.
- **BF-AXIS-RATE** (open; N14): a path observer gets a record for every axis event (`dispatch.rs:354`); the live layer must limit it itself.
- **BF-RECORD-FLAT** (open; S196): the reason record names actions, not boxes or connections, and only the Condition notes the list it ran.

Close or rewrite:

- **FT-PATH-LISTS** (open, NF-EXPLAIN): closes with the connection-aware record (S196 change): every box with several connections reports the one taken, so no box needs its own `note_list`. The last sentence ("a release that goes to an empty false list still says ran") is carried to the new record: a release that reaches a Condition with nothing on false is "not run: condition false" only when the press was (N9).
- **FT-PATH-AXISCOUNT** (open): unchanged; the live layer's own rate (N14) does not close it (Path row only).
- **FT-PATH-REASONS** (open): unchanged apart from the words "box" and "connection" once built.
- LD1, LD2, O1 (the Logical Device loop guard): unchanged.

## 1.5 Section 11 (tests): tests that pin today's behaviour, to change in the same batch

From the code map (each must fail on today's code once rewritten):

- `core/wiring/tests/build.rs:59` `a_library_loop_fails_the_build`: becomes "a loaded loop without a Wait box leaves only those boxes out and the rest runs".
- `build.rs:224` `a_shared_action_keeps_the_first_bindings_type`: the rule moves to the connection (see Question 6, boxes fed by different input types).
- `wiring/tests/context.rs:275, 294, 385` (Logical Device hops, a loop through a Run timer): keep; add the Wait-round chain test (N11).
- `wiring/tests/modes.rs:167, 188` (release after a mode change): keep; add the Wait while held and the Condition mode test (N8, N9).
- `core/wiring/path_record/tests.rs`, `actions/condition/tests.rs:1059-1124`, `test/behaviour/test_future_calls.py:689-858`: rewritten for boxes and connections.
- `actions/tempo.rs:813`, `smart_toggle.rs:254` (09 S157), `core/profile_model/tests.rs:826` (a shared action stays): reread for one memory per box.

New tests are listed in Part 4. The full-run / old-code proof rule from CLAUDE.md working standard 5 applies to each.

## 1.6 Section 12 (review) rows to add

| S | Decision |
|---|---|
| new N1-N17, S35, S36, S38, S94, S94a, S100, S104, S196, S197 changed | 2026-12-23 (D-BINDING-FLOW A.2-A.6, B, C, G, H, F.3; user, "the images are approved", and the design approved question by question; plan `claude/plans/2026-12-23-binding-flow.md`): the engine follows connections; one run object per box; loops only through a Wait box; the reason record names boxes and connections; each run has its own observers. Not built yet: stage 1 (stage 3 for N15, N16). |

---

# PART 2. PAGE 08 (History, Device Pack, Auto Mapping)

## 2.1 History

### New statements (section 8, "History: what is kept")

- **N18** **A box's place is never recorded.** A box's place (where it sits on the Binding Flow Editor's canvas) is saved in the profile and is never part of a History entry. A save that changes only places makes no entry. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E)] (not built yet: BINDING-FLOW stage 1) Cross-refs: S15 (window sizes and places), S6 (a save with the same text), S3. The profile still shows as changed after a box is moved (it is saved with the profile, like any change).

- **N19** **One entry per input covers its boxes and connections.** The entry for an input (S2) covers everything that input's start reaches in that mode: its connections, the boxes at their ends and the connections after them. A change to a box that several controls reach is an entry for each control that reaches it. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1)

- **N20** **A loop does not stop the comparison.** History compares and describes a binding that loops through a Wait box: each box is read once, and no depth limit cuts a long binding short. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.4)] (not built yet: BINDING-FLOW stage 1) Replaces today's depth limit of 50 when the comparison walks a binding (`history_profile.rs:46, 282`).

- **N21** **A file converted by the program makes no entry.** When the converter (page 16) has rewritten a profile or a configuration, nothing is recorded for it: the next Save compares with the converted text. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) Why: without this every input of every profile would read as "Changed the actions of ..." at the first save after conversion.

- **N22** **An older entry restores into the new layout.** A restore (S38-S45) of an entry saved before the Binding Flow Editor puts the binding back in the new layout: an input (S40) goes into the open profile as boxes and connections, and a whole profile (S45) is written as a converted copy. What the entry holds is not changed on disk. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) Cross-refs: design section 11 ("Converting History's records in place" is out of scope), section 7. See Question 7 for what Before and After show.

### Changes to existing statements

**S2.** Current: "It should record a profile change when the profile is saved (not per edit), one entry per input whose actions were added, changed or removed, titled "Added/Changed/Removed the actions of <device> <Button 3> in <mode>"."
New: same sentence, plus: "An input's actions are its boxes and connections (N19)." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1) The title keeps the word "actions" (glossary).

**S3.** Current: "It should treat an input whose actions only got new ids (an editor's OK copies them) as unchanged."
New: "It should treat an input whose boxes and connections only got new ids (an editor's OK copies them, an insert or an import makes new ones), or only different places (N18), as unchanged. A different order number on connections that leave one point is a change, because the order is how the binding runs (06 N3)." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.3, E)] (not built yet: BINDING-FLOW stage 1)

**S15.** Current: "Only the settings the user chooses (Options, HidHide choices, OSC, folders) should be recorded; window sizes and places, internal memory and HidHide's automatic picture links should not. ..."
New: "... window sizes and places, **boxes' places in the Binding Flow Editor**, internal memory ..." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E)] (not built yet: BINDING-FLOW stage 1) Why: S15 is about settings, and its sentence is the one the design names ("places join that list"); N18 is the profile half.

**S30.** Current: "Picking a change should show Before and After: an input's actions as readable lines (action names and their settings), a module file's changed parts, settings by their Options names, a whole profile by its size."
New: "... an input's boxes and connections as readable lines (each box's name and settings, and for each box the connections that leave it: "Tempo: short → Smart Toggle, long → Map to Keyboard F5"; a loop through a Wait box reads "↺" and is named once), ..." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1) The tint rules (S104) are unchanged.

**S40.** Current: "An input's actions should go back into the open profile as an unsaved change, only when the entry's profile is the one open; otherwise it says "Open <profile> first.""
New: same; "An input's boxes and connections go back ..., and a box that another control also uses is the same box after the restore (it is not copied)." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A.2)] (not built yet: BINDING-FLOW stage 1) See Question 8 (the shared-box case).

**S45, S5, S47.** Unchanged except by N22 (what a whole-profile copy is written in). S5's compressed whole profiles stay in the layout they were saved in; an old one is converted when restored (N22).

## 2.2 Compare, profile.diff and the Library (rows owned by pages 10 and 13; written here because the History code owns them)

- **N23** **A diff names boxes and connections and ignores places.** `profile.diff` and `history.diff` (13 S150) tell what differs between two profiles or two points in History in boxes (what each is and its settings), connections (from where to where, and their order numbers), modes and settings, field by field. Places and ids are never a difference. A file in the old layout is converted in memory before it is compared. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E, L)] (not built yet: BINDING-FLOW stage 1) Today the diff skips only an action's `id` (`core/profile_diff.rs:333`).
   Current text of 13 S150: "`profile.diff {a, b}` (R) answers what differs between two profile files (or the open profile and a file): bindings, actions, modes and settings, field by field. `history.diff {a, b}` (R) does the same for two points in History, read through History's owner (08). Both only read."
   New for page 13: "... bindings, boxes, connections, modes and settings, field by field, with places and ids never a difference ... " [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E)] (not built yet: BINDING-FLOW stage 1). The lead decides whether this is 13's or 08's statement; 08's is the owner of `history.diff`'s text.

- **N24** **The Library's Compare and "Edited since saved" ignore places and ids.** The Device Library's Compare (10 S79) and the Edited since saved test (10 S82) treat a box moved on the canvas, and new ids, as no difference, as they already do for ids, order and number spelling. A different order number of connections from one point is a difference. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E)] (not built yet: BINDING-FLOW stage 1) Current text of 10 S79 (the part that changes): "... **Compare** shows every difference from another configuration of the device ... (the chips' words, the map, compare: ids, order, number spelling are no difference)." New: "... ids, **places**, order of unrelated items and number spelling are no difference; the order numbers of connections are." Without this a box moved after Save would make the active configuration read "edited since saved" (10 S82) at once. The Bindings tab (10 S79) shows each binding as the first box and "+N more", in Device Bindings' words (the binding summary, rewritten for connections).

## 2.3 Device Pack: export, import, the plan and its Before box

### New statements

- **N25** **A device file carries boxes, connections and places.** Export carries, for each chosen mode, the boxes and connections the device's controls start (the "wires"), with the box places, and an import brings them in with the places (inserted boxes keep their shape). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E)] (not built yet: BINDING-FLOW stage 1)

- **N26** **Insert uses the Device Pack plan.** Inserting a flow (stage 2, page 16) asks the question from the same plan as an import (S64, S137, S139) and a Library Copy (10 S69): the same lines for what the flow brings, in the same box (`LibraryBefore.qml`), titled **Before you insert "<flow name>"**. The box opens the moment the flow is dropped or inserted, before anything changes. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)

- **N27** **What the insert box lists.** For a flow the box lists the lines of S64, S137, S139 and S132 that apply to what it holds: outputs this PC doesn't have, with **Send them to** (the vJoys of this PC, unused ones first, a vJoy another action uses with the warning "Other actions of this profile use vJoy 1 too, so two inputs may press the same button."; the last choice leaves the actions where they are and they show red); modes it tests or changes that this profile doesn't have, with a **Create** checkbox, selected at first, worded "Create the mode that is missing here"; Logical Device inputs and OSC inputs and targets it names, with the same Create checkbox as S122; programs with **Link…**, keys it types, network addresses, sounds, other devices, and vJoy buttons, axes and hats this vJoy lacks. The lines that are about a whole device (each mode's counts "here and in the pack", map pictures, "the imported backup") are not shown for a flow. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)

- **N28** **Insert only adds.** Cancel changes nothing. **Insert** adds copies of the flow's boxes and connections, with new ids and the places they were saved with, connected to the control they were dropped on or to an open end; it also makes what the selected Create checkboxes name. Nothing already in the profile is replaced or removed. The box says so: "Inserting only adds: copies of the flow's 3 boxes, connected to Button 4 where you dropped it. Nothing in your profile is replaced. One Undo takes the whole insert back." [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)

- **N29** **One Undo takes back the whole insert.** One Undo step (the bindings Undo list, 05) takes back the boxes, the connections and every mode, Logical Device input and OSC input the insert made. An insert that fails partway undoes everything it did and says so, as S79 does for an import. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2, F.2)] (not built yet: BINDING-FLOW stage 2)

- **N30** **A flow with red items can be inserted and tried.** Choosing "leave it as it is" for an output this PC doesn't have, or clearing a Create checkbox, inserts the flow anyway. Those boxes show red, Health counts them (01, Health: bindings whose output isn't found), and Preview (stage 3) still runs the path and lists what it would send. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)

- **N31** **Insert is refused while the profile runs.** While the profile runs, Insert is grey with the tooltip "Stop the profile to insert." (S118's form), because the profile can't be edited (04 S49). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (F)] (not built yet: BINDING-FLOW stage 2) Cross-ref: Preview and the library's rows stay usable as 04 S49 (page 16).

- **N32** **An insert reaches History at the next Save.** The inserted boxes are recorded at the next Save Profile as the per-input entries of the controls they were connected to (S2), the same as an input restore (S39); the insert itself is not an entry. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Consequence of S2 and S39; stated so it is not left to guess.

### Changes to existing statements

**S49.** Current (the part that changes): "Tools > Export / Import Device should save a device's folder (settings, map, pictures), its wires (with their actions) in the chosen modes and the output modules those wires send to, into one `.gmap` file. ..."
New: "... its wires (their boxes, connections and places) in the chosen modes ..." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E)] (not built yet: BINDING-FLOW stage 1) The glossary keeps "wire" for the pack's bindings slice; the on-screen word for what a person draws is "connection" (K).

**S60 and S55** (the file's version number): see Question 9; no text until it is decided.

**S64.** Current: the red Replace / Cancel warning lists "the pieces, each mode's wire counts here and in the pack, outputs moved to another vJoy, ... modes a Change Mode action names that aren't here, ...".
New: add "modes a Condition's "current mode is" test names that aren't here" next to the Change Mode line, and say: "The same plan and box serve an insert (N26)." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (B, E.2)] (not built yet: BINDING-FLOW stage 1 for the mode test; stage 2 for the insert) Same change on S132 ("A Change Mode action to a mode that isn't here is named" gets "and so is a Condition's mode test").

**S68.** Current: "Each selected mode should replace the device's wires and actions in that mode; other modes and other devices stay, also after save and reload."
New: "... replace the boxes and connections the device's controls start in that mode; ..." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1)

**S69.** Current: "Only the actions the imported inputs use should be added; the replaced ones leave the profile when the import is kept; shared actions stay."
New: "Only the boxes the imported inputs reach should be added, with their connections and their places; the replaced ones leave the profile when the import is kept; a box another control still reaches stays (04 S71). A new id is made for any box or connection whose id is taken." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1)

**S70, S121.** Keep the rule ("an output moved to another vJoy takes every action with it, also inside Macro steps and Conditions"); the words "every box" replace "every action". [changed 2026-12-23, ...] (not built yet: stage 1)

**S72 and S122.** Add "and a Condition's mode test" to the list of what names a mode or an input; "missing" modes use the same Create checkbox. See Question 10 (where a created mode goes).

**S124.** Current: "Export should leave out actions that are not finished (for example a Play Sound with no sound) and say so after Export: "Left out: 2 unfinished actions (Play Sound on Button 3, ...)". An input none of whose actions is written is left out too, so an import never replaces a working wire with an empty one."
New: add: "A box that can be reached only through a box that was left out is left out too, and counted in the message." [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1) Why: with lists, an unfinished action left the others in its list in place; with connections, a box behind it would be cut off, and would otherwise travel as an orphan.

## 2.4 Auto Mapping Tool

**S90, S94, S95, S98.** The Auto Mapping Tool makes a Map to vJoy box for each claimed control and connects it to that control's start; the new boxes have no place, so the Binding Flow Editor lays them out (R12: unplaced boxes are laid out automatically). Overwrite (S95) removes every box and connection those inputs start in that mode, macros included, and leaves no unused boxes, except a box another control still reaches (04 S71). S98 counts boxes reachable by connections as using a vJoy output, as it counts nested actions today. [changed 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1) S97 and S140 (one Undo step, one History group entry) stand: the one Undo step is the bindings Undo list of 05.

## 2.5 Section 3 / 4 / 5 for page 08 (map rows)

- History: `core/src/history_profile.rs` (the comparison skips places, the depth-50 walkers go, `record_save` / `changes`), `app/src/profile_host.rs` (History recorder; the edit lock).
- Diff: `core/src/profile_diff.rs:333` (skip places as well as ids), `core/src/library_contents/canon.rs:269-272` (the "same configuration" text includes attributes today: places must be skipped), the draft's `binding_fingerprint` in `core/src/profile_model/library_ops.rs:444-455` (a moved box must not make an open editor's OK fail: design section 12, correction 6; page 05 owns the statement).
- Device Pack plan: `core/src/device_pack/plan.rs`, `core/src/library_copy.rs`, `qml/LibraryBefore.qml`, `core/src/device_pack/undo.rs` (`undo_import`), `core/src/import_undo.rs`, `core/src/device_pack/files.rs:176-183` (new ids when taken).
- Pack reading of old-layout blocks: `core/src/device_zip/wires.rs:271-277` and `device_zip/actions.rs:141` (the converter finds the old layout by its list tags: a pack carries no profile version).

## 2.6 Section 10 (known gaps)

- **BF-HIST-PLACES** (open; N18, S15): History's comparison keeps every attribute except `id` (`history_profile.rs:267-298`) and `profile_diff.rs:333` skips only `id`; a place saved on a box would make an entry and a diff difference. Closes with the skip and a test for each (code map: slice 5, "harmless before any box can be moved").
- **BF-HIST-DEPTH** (open; N20): History's walkers stop at depth 50 (`history_profile.rs:46, 282`), the path walker at 64 (`wiring/callbacks.rs:151-175`); a Wait loop needs a seen-set.
- **BF-HIST-OLD** (open; N22, Question 7): old entries' Before and After.
- **BF-PACK-VERSION** (open; Question 9): a layout change with the `.gmap` number unchanged.
- **BF-PLAN-FLOW** (open; N26-N29): the plan answers for a pack and a Library Copy today, not for a flow.
- Existing gap lists on 08 stay as they are (all closed or unrelated).

## 2.7 Section 11 (tests) and 12 (review rows)

Tests that pin today's behaviour and change: `core/history_profile/tests.rs:273` `changes_and_entries_match_python` (add places and connection order), `core/profile_diff` tests, `core/library_contents` canon tests (places skipped), `core/device_pack/tests/*` (imported_action_refs 667, share_in 688, undo 655, golden, pack_reading 144; the `.gmap` fixtures and the 29 binary packs the code map counts), `core/library_copy/tests/*`. New ones are in Part 4.

Section 12 rows to add:

| S | Decision |
|---|---|
| new N18-N32; S2, S3, S15, S30, S40, S49, S64, S68, S69, S70, S72, S121, S122, S124, S132, S90-S98 changed | 2026-12-23 (D-BINDING-FLOW E, E.2, A, K, L; user, "the images are approved"; plan `claude/plans/2026-12-23-binding-flow.md`): History skips places and covers boxes and connections; the plan and its Before box serve a flow insert; a device file carries boxes, connections and places. Not built yet: stages 1 and 2. |

---

# PART 3. PROPOSALS FOR THE USER (not written into the statements)

The user said (2026-12-23): "the screens are still works in progress and I can accept some variance ... let me know if somethings should change, or a better design." These are my suggestions; none is in the statements above.

1. **Pause: run only the path that leads to the keeps-running box.** Today (S36) a binding that holds Pause and Resume runs its whole sequence while paused, which is a list artefact. With connections only the path to the box that keeps running could run. Why: the chart can show exactly which boxes run while paused (the design already marks them); the whole-binding rule would let a Map to vJoy in the same binding fire during a pause. Cost: changes today's behaviour (S36 was just set by the user to copy upstream, D-06-PAUSE-UPSTREAM), so it is an approval, not a detail. Left out of the statements.
2. **Draw the Logical Device route as a connection.** A Map to vJoy sends to a Logical Device control, whose own binding then runs (S77, S81). The design keeps that route and the 8-hop limit, but the editor shows the flow ending at the output. A dashed connection from the Map to Logical Device box to that control's own binding, with the hop count on hover, would show where the press goes next and where the loop guard stops it. The design's notes proposed this once and the final design did not take it up.
3. **Name the repeated box.** The record lists a box once for each time it ran (my S196 text). A short "×3" or "round 3" on the lit box, as picture 06 shows for Wait ("round 3"), also for a box reached by two connections in one press (a diamond). No new rule, but the live layer needs to say it.
4. **A hint for a box that two connections of one event both reach.** N2 runs a shared box once for each arrival, so a Smart Toggle reached twice by one press (two connections from one control into the same box) toggles twice, which is correct but rarely meant. The logic checker (R22) could add a fifth hint: "two connections from one control reach this box". Same family as the "timing box fed by two controls" hint.
5. **Pack version.** See Question 9; if the user picks a), the Help line "Update the program to import it." already exists and needs no new text.
6. **Record the first save after conversion in History as one line.** N21 says the conversion makes no entry. A single entry "Converted to the Binding Flow layout" under Settings would let a person see when the layout changed. Cost: a new History kind; benefit: the History window explains why older entries read differently (Question 7). I left it out because the design says nothing about it.
7. **Say "Insert" and "Undo" in the History tag.** An insert is not an entry (N32); the Undo bar names it ("Undo Insert flow "Toggle by mode""). Fine as designed; mentioned only so the lead checks the bar's wording once.

---

# PART 4. QUESTIONS FOR THE USER (real gaps the design leaves open)

1. **Does "current mode is Default" also hold in a mode that inherits Default?** Combat inherits Default, and when Combat runs Default's Button 3 path, the Condition sees the running mode, Combat. The design says "current mode is ..." with several modes and Any, nothing about parents.
   - a) (recommended) Only the running mode itself counts. To cover a family the user lists the modes (Any). Why: one plain rule, matches "current mode", and lets a Condition tell Combat from Default even on an inherited path.
   - b) The running mode or any mode it inherits from counts. Why not: a test for "Default" would be true in every child mode, so it could never tell them apart.

2. **A Wait loop that sends to a Logical Device control.** Each round is a new event. Should rounds count toward the 8-hop limit (S94)?
   - a) (recommended) No: each round continues the chain of the event that started the loop (a macro's rule, S94a), so a held loop can repeat for minutes; a feedback loop between controls is still stopped after 8 hops. This is how N11 is written.
   - b) Yes, count every round: a held loop that sends to a Logical Device would stop after 8 rounds and say "a loop between controls".

3. **Pressing Run while Preview is on.** The design says Preview runs only while stopped, not what happens at Run.
   - a) (recommended) Run ends Preview first (held controls let go, Wait loops end), then starts. N16 is written this way.
   - b) Run is refused until Preview is stopped, with "Stop Preview first."

4. **One release reaching one box twice.** After a mode change (S38) the release goes to the old mode's binding and to the new mode's. If both bindings lead to the same Smart Toggle or Wait box (N1), A.2 runs it once for each connection, so it gets the release twice. The same happens when two connections of one control end at one box.
   - a) (recommended) Keep A.2 as written: a box runs once per arrival. The logic checker's hint (Proposal 4) and Preview show it. Why: one rule, nothing special-cased.
   - b) A box gets one event once per press or release even when two connections bring it. Why not: a second rule beside A.2 that the design rejected for joins ("wait for all").

5. **How long one reason record can grow in a loop.** A "while held" Wait loop at 10 ms makes 100 rounds a second; one press's record would grow without end.
   - a) (recommended) Each Wait round is its own record: the observers and `binding.explain` get one record per round, marked "round N", and the Path row shows the round. Why: the record stays small and the live layer lights each round as it happens.
   - b) One record per press, kept to the latest 200 steps, with "N earlier steps" written at the top.

6. **A box fed by controls of different input types.** One box with several connections in can be reached from a button and an axis (05 S164 makes an action work as the kind of input its binding is on; today the first binding that builds a shared action decides, test `a_shared_action_keeps_the_first_bindings_type`). The registry says which input types a kind accepts (R6).
   - a) (recommended) A connection that would bring a box an input type it doesn't accept, or a different type from the one it already gets, is refused as drawn, with a plain message. Why: no hidden first-wins rule.
   - b) The box runs as the type of whichever connection brings it something (a Condition on an axis would check on every move when the axis arrives, and on press when the button does).

7. **What History's Before and After show for an entry saved in the old layout.** Old entries are not converted in place (design section 11); they convert when restored. The window must still show them (S30).
   - a) (recommended) The window converts the entry's text in memory with the same converter and shows the new lines; the entry on disk is not changed. Why: one converter, one look, and Restore and Before / After agree.
   - b) It shows the old layout's lines (the old reader's wording) for old entries. Why not: keeps a second reader of the old layout (decision A: no second reader).
   - c) It says "Saved before the Binding Flow Editor; Restore converts it." and shows no lines.

8. **Restoring an input that shares a box with another control.** An old (converted) entry or a new one for Button 3 holds a Smart Toggle that Button 2 also reaches. Restore of Button 3 (S40) puts back Button 3's start and the boxes after it.
   - a) (recommended) The shared box in the profile now is kept and Button 3's start connects to it again if the entry's box was the same box (same id); if its settings differ, the settings from the entry are put back in the box and the message names Button 2 as affected. Why: one memory per box (N1) means one box, so a restore must say whom else it touches.
   - b) Restore gives Button 3 its own copy of the box (a new box), leaving Button 2's as it is. Why not: it silently turns one box into two.

9. **The `.gmap` number and the old program.** The released 2.0.7 reads any `.gmap` that says version 2 (S60), and the converter will find the old layout by its list tags (design section 12, correction 3). A new-layout file saved by this program would also say 2, so 2.0.7 would open it and misread the bindings.
   - a) (recommended) Raise the number to 3 for the new layout: the old program says "Update the program to import it." and this program reads 2 (converting it) and 3. Why: S60's refusal already exists and costs one constant.
   - b) Keep 2 and tell the old program nothing (the design as written). Why not: a silent misread in the released program.

10. **Where a flow's missing mode is created.** The Create checkbox makes a mode the flow needs (N27). A flow carries no mode tree, so its parent is unknown (S71 uses the pack's parent, else Default).
   - a) (recommended) Under Default, and the box says "Created under Default". Why: the same fallback as S71.
   - b) Ask for the parent in the box. Why not: one more control for a rare case; the mode can be moved in Manage Modes.

---

# PART 5. TESTS THE STATEMENTS NEED (one line each; each must fail on today's code)

Page 06:

- N1: two controls press one Smart Toggle box: it flips once per press, one state (`wiring/tests`, fails today: two states).
- N2: a box with two connections in runs on each arrival with that connection's value.
- N3: the connections from one point run in their numbers; changing the numbers changes the order (a Change Mode and a Map to vJoy).
- N4: Response Curve's out point carries the curve value, and its neighbour on another point gets the raw value.
- N5: a loaded profile with a loop and no Wait: only the loop's boxes are left out, the other bindings run, Health and the log name the loop (replaces `a_library_loop_fails_the_build`).
- N6/N7: a Wait loop on the fake clock: while held, a set number of rounds, until pressed again; Stop ends it; no timer fires after Stop (extends `stop_cancels_every_run_timer`).
- N8: a mode change does not end the loop; the release after a mode change ends a "while held" loop (`wiring/tests/modes.rs`).
- N9: a press passes "current mode is Combat", the mode changes, the release reaches the same branch.
- N10: the mode test reads the running mode, and follows a mode rename and delete (`rename_reaches_change_mode_and_script_settings` for the new setting).
- N11: a held Wait loop sending to a Logical Device control for 20 rounds is not stopped; a two-control feedback loop is (extends `context.rs:275, 294, 385`).
- N12: an observer added to one wiring never hears another; the program's observers hear only the Run.
- N13: no observer added while the editor is closed (one check per event); added on open, removed on close.
- N14: 100 axis events a second give at most the axis rate to the live layer; a button event is not limited.
- N15: a press in Preview leaves the binding counters, Session Record, Trace rows and OSC Feedback state unchanged; a macro in Preview does not delay a later Stop.
- N16: Preview's timer fires with the window thread blocked; Run start ends Preview first.
- N17: moving a box while the profile runs changes no behaviour of the running copy.
- S35: one failing box does not stop the other connections of its point (`a_panicking_action_does_not_stop_the_others` extended).
- S36: a binding with a Pause box runs while paused; a box kind marked "keeps running while paused" is declared once in its own file (the registry guard).
- S38: Wait "while held" ends on the release after a mode change.
- S94: the existing hop tests still pass with the new wording.
- S196: a record for a press through Condition, Tempo and Chain names the box and the connection taken; the round is named for a Wait loop; `binding.explain` gives the same record (`test_future_calls.py` rewritten).
- S197: a control with two bindings counts each; a Preview press counts nothing.

Page 08:

- N18: a save that only moves boxes makes no History entry; `profile.diff` shows no difference; the draft fingerprint ignores places (an open editor's OK still works after a move).
- N19: one entry per input; a shared box changed shows under each control that reaches it.
- N20: History compares and describes a binding with a Wait loop without a depth limit.
- N21: converting a profile makes no entry; the next save compares with the converted text.
- N22: restoring an old-layout input and a whole profile gives the new layout; the entry on disk is unchanged.
- N23: `profile.diff` and `history.diff` name boxes and connections; ids and places never differ; an old-layout file converts first.
- N24: Library Compare and "Edited since saved" ignore a moved box and new ids, and show a changed order number.
- N25: export then import onto another profile keeps boxes, connections and places.
- N26-N28: the insert box opens before any change, lists the right lines for a flow, Cancel changes nothing, Insert adds copies with new ids and nothing is replaced.
- N29: one Undo takes back an insert including a created mode; an insert that fails partway leaves the profile as it was.
- N30: an insert with "leave it as it is" gives red boxes that Health counts.
- N31: Insert is grey while the profile runs.
- N32: an insert shows as per-input entries at the next Save.
- S2, S3, S15, S30, S40, S68, S69, S124: the existing tests above extended for boxes and connections (S3: new ids and different places are unchanged; a different order number is changed).
- Auto Mapping (S90-S98): one run makes unplaced boxes, Overwrite removes boxes and connections and leaves no unused box.
- The guard `test_program_map_covers_files.py` and `test_spec_line.py` apply to every commit that touches these files.

---

Clock: started 14:56, ended 15:01.
