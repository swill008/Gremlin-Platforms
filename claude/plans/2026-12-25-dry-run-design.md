# Dry Run: settled design, parked until the token reset (2026-12-25)

Status: **DESIGN SETTLED, NOT BUILT.** Parked by the user on 2026-12-25 at about 14:30:
"save it and document it very well so we can pick it right back up." The reason was the
weekly token limit (96% at 14:23; it resets 2026-12-26 05:00 UTC, about 23:00 local).

Dry Run is the approved spec's **Preview** (BINDING-FLOW Stage 3), renamed and widened.
It was never built. The 2026-12-25 audit (`claude/audits/2026-12-25-not-built-audit.md`)
confirmed that Stage 3 is the only unbuilt part of the program. Stage 3 is Preview (57
statements) plus the logic checker (20 statements; see "Logic checker" at the end).

## 1. How it started

The user (2026-12-25 ~13:40): "what happend to the dry run? I thouhgt I addedit or maybe we
didnt. I would like a opton visiable in the setup panel for "Dry Run" that will allow the code
to execute without the profile in a run state. also a right click context menu will allow me
to inject dry run, that will allow me to activate the logic to see how it functions."

The lead first said Preview existed. It does not: the statements are tagged "not built yet:
BINDING-FLOW stage 3". Lesson (memory verify-dont-guess): check the CODE, not the spec.

## 2. Every decision, with the user's words

| # | Decision | User's words |
|---|---|---|
| 108 a | The name is **Dry Run** everywhere: menus, the bar, the menu-bar word, Help, the control API (`flowEditor.dryRun.*` in place of `flowEditor.preview.*`), "Not in Dry Run". | "108, ok" |
| 109 a | A **Dry Run** toggle at the top of the Setup panel, beside the View dropdown, plus **View › Dry Run** (checkable). The menu bar's right end reads "Stopped · Dry Run"; clicking the word also turns it on. | "109, ok" |
| 110 a | Driven by **both** the real controllers (moving a stick lights its path; nothing is sent) **and** injected input. It still needs no controller plugged in (S222). | "110, ok" |
| 111 -> 112 a | **Inject wherever you click.** Right-click either side of any box, its input point or its output point, then **Inject ›**. The rows fit the signal on that side: a button or key gives Press, Release, Press and Release, Hold; an axis gives Set Value… (slider) and Sweep (end to end); a hat gives a direction. Injecting into a box's **input** runs that box and everything after it. Injecting at its **output** skips the box and runs only what follows. A plain click on a control box still presses it (S226), and axis boxes keep their slider (S227). | 111: "i would like to injet where ever I click. it could be a buttton press, axis move etc. which ever is approprite to the box input or output side of a item. I could then toggle actions and loops in sections, not the entire thing." 112: "112, ok" |
| 113 a | **Sections:** **Dry Run Stop Point** on any box's right-click (the box is marked in its own colour); **Clear Stop Points**. A loop box (Wait set to repeat or Hold) gets **Start Loop**, or **Stop Loop** while it runs, never both at once (a small detail the lead decided). Points last only while Dry Run is on and are **never saved**. | "113, ok but shoudl that mean a start and stop point? is there a use case for that?" |
| 118 a | **Start Point:** **Set as Start Point** sits in the Inject menu and remembers that Inject (which side, which gesture or value). There is one Start Point at a time. **Run Section (F5)** in the Dry Run bar fires it again up to the Stop Point, for an edit, F5, watch loop. Never saved. | "118 ok" |
| 132 a | A Stop Point stops the flow **before** its box: that box does **not** run, so a step can be tested without it firing (for example, without a sound playing). | approved in the corrected pictures (133) |
| 114 a | **What really runs** (a SPEC CHANGE to S245, S247 and S249). vJoy, Xbox, keyboard and mouse are **never** sent; **Load Profile** never happens. Sounds and speech, commands and OSC are governed by **Options › Dry Run ›** checkable rows: **Play Sounds and Speech** (on), **Run Commands** (on), **Send OSC** (off; OSC talks to another program such as a simulator). The WOULD SEND list still lists everything and marks what really ran with a green **ran** tag. | 111: "also, the dry run, shoudl be able to execute commands and play sounds. if these are setup correctly." 114: "114, ok" |
| 131 a | Options › Dry Run is a **submenu with three checkable rows**, right under ▸ Default Layout in the editor's Options menu, with no separator of its own. There is no dialog. Each row's help line is its hover note, for example: "In Dry Run, sound and speech boxes really play, so you can hear them. Off: they are only listed." | approved in the corrected pictures (133) |
| 123 b | The bar's sentence is fixed, word for word: **"Dry Run: nothing is sent to vJoy, Xbox, keys or the mouse."** The bar then holds: Mode [drop-down] · Run Section (F5) · Release all · Stop Dry Run. | "just a simple sentance: Dry Run: nothing is sent to vJoy, Xbox, keys or the mouse." |
| 130 a | The list header is just **"WOULD SEND"**; the old "(nothing was sent)" is dropped, because sounds and commands may run. The list is newest first. | approved in the corrected pictures (133) |
| 129 b | **Dry Run's own colours** (a SPEC CHANGE to S239, which said "the same lights as the live view"): **amber** lit paths, value tags, the bar and the menu-bar word; **cyan** Start Point; **magenta** Stop Point; **red** "would send here · vJoy 4 isn't on this PC". | "I like the colors chosen, it shows a new mode. so that is a good visual aid." |
| 133 a | The corrected pictures D1-D6 are approved. | "113 is approved" (read as 133; 113 was approved earlier) |
| 135 a | Parked until after the token reset, documented in full. | "save it and document it very well so we can pick it right back up. update the livign documents as well as your handover." |

## 3. The approved pictures

The files are in `claude/audits/2026-12-25-dryrun/`. The box drew them on the real editor
screens; its script is `/var/tmp/aibox-scratch/master/dryrun/dryrun.py` on the box.
- **D1-dryrun-on.png:** the Setup toggle, the amber bar, "Stopped · Dry Run", and the status bar "Dry Run · Mode Default · Last: Key F5 (Wait, round 3)".
- **D2-inject-input.png:** right-click on a box's input point gives Inject › Press / Release / Press and Release / Hold / Set as Start Point, then Dry Run Stop Point and Clear Stop Points. A Wait box's right-click shows "Start Loop".
- **D3-inject-output.png:** right-click on an axis box's output point gives Inject › Set Value… / Sweep / Set as Start Point.
- **D4-section-lit.png:** a cyan Start Point and a magenta Stop Point, with amber lit leaders and value tags, "round 3" on a Wait, "would press F5", and the red "would send here · vJoy 4 isn't on this PC". The flow stops before the Stop Point box, which has no amber outline.
- **D5-would-send.png:** "WOULD SEND", newest first: time to the ms · what · from where. "Play Sound alarm.wav" carries the "ran" tag. The list ends with "Not in Dry Run: 1 script binding; 1 unfinished box".
- **D6-options-dryrun.png:** the real Options menu (✓ Switch the Map to the Control You Move, ✓ Auto-Adjust Items While Resizing, ✓ Show Unbound Items, ▸ Text Size, Reset Text Sizes, ▸ Leader Defaults, ▸ Default Layout, ▸ Dry Run) with the Dry Run submenu and a hover note.
- **dryrun-sheet.png:** all six on one sheet.

The colours are the box helper's picks, kept by 129 b.

## 4. The approved spec it builds on (page 16, unchanged unless section 5 says so)

- S211-S216: on and off. Greyed while the profile runs ("The profile is running."). Closing the editor, opening another profile (S321) or starting the profile stops it. Stopping lets go of every held control, ends Wait loops and timers, and forgets memory.
- S217-S218: the bar and the status bar (the words change; see section 5).
- S219-S225 and S319: the real engine, built like the Run (same timing, the same boxes left out). No controllers or outputs needed. Its own state, apart from the program's mode, pause, toggles and the Sensitivity input state. It starts in the Startup Mode with nothing held. It writes nothing to the logs.
- S226-S229: click to press or release a control box (with a "held" line), axis sliders, Condition states set by hand, double-click a Setup control to press it.
- S230-S238 and S320: the Mode drop-down, Condition mode tests reading Dry Run's mode, inherited paths following it, Release all (ends Hold loops only), Change Mode / Pause / Resume inside Dry Run only, Wait loops as in the Run, Logical Device and Macro OSC steps driving their bindings inside Dry Run.
- S239-S241: lit paths, the stop box with its reason, values on lines, the fade, "round 3", the axis light rate.
- S242-S248 and S322-S323: the WOULD SEND list (ms time, what, from where; every output; the red line for an output this PC lacks; the "Not in Dry Run" line naming scripts and left-out boxes; cleared on stop and close; newest 1,000 lines; action boxes keep a "would …" line).
- S249-S251: no real output leaves (changed by 114 a for sounds, speech, commands and OSC). Not counted by binding counters, Session Record, Trace's Path row, perf.latency or the OSC Monitor. No OSC Feedback or Home card changes.
- S252-S255 and S321: the profile stays editable; each edit rebuilds Dry Run (held controls let go, the mode kept); the list keeps its lines; nothing is saved, put in History or marks the profile changed.
- S256: every gesture is a declared control-API action.
- Related pages: 06 S204-S206, 09 S199, 13 S181 and S183; partly 16 S49 and 06 S201 (the Preview half).

## 5. Spec changes to make at pick-up (all approved above)

1. Rename "Preview" to "Dry Run" in every statement listed in section 4, on pages 16, 06, 09, 13 and 01, and in the action ids (`flowEditor.preview.*` becomes `flowEditor.dryRun.*`), Help and the glossary.
2. S211/S212: add the Setup-panel toggle (109 a).
3. S217: the fixed sentence (123 b) and the bar's controls, Run Section (F5) included (118 a).
4. S222: the real controllers also drive it when present (110 a).
5. New statements: Inject on either side by signal kind (112 a), Start Point and Run Section (118 a), Stop Points that stop before their box (113 a, 132 a), Start Loop / Stop Loop (one row at a time), Clear Stop Points. None of these are saved.
6. S239: Dry Run's own colours (129 b).
7. S242: the header "WOULD SEND" (130 a), plus the green "ran" tag.
8. S244, S245, S249: sounds/speech, commands and OSC run as Options › Dry Run says (defaults: on, on, off); vJoy, Xbox, keys, mouse and Load Profile never (114 a).
9. S247: "Not in Dry Run".
10. A new statement for Options › Dry Run ›, its three rows and their hover notes (131 a).
11. The logic checker's S275: "Hints are the same with Dry Run on".

Change control: the spec changes go into page 16 first (section 12 decisions quote the words in
section 2); the code follows them.

## 6. On-screen words for the words round (drafts from the pictures)

- Approved already: the bar sentence (123 b) and "WOULD SEND" (130 a).
- Drafts: "Dry Run" (toggle, menu row, menu-bar word); "Stopped · Dry Run"; "Mode: Default"; "Run Section (F5)", "Release all", "Stop Dry Run"; "Inject", "Press", "Release", "Press and Release", "Hold", "Set Value…", "Sweep", "Set as Start Point", "Dry Run Stop Point", "Clear Stop Points", "Start Loop", "Stop Loop"; "Start Point", "Stop Point", "round 3", "would press F5", "would send here · vJoy 4 isn't on this PC"; "newest first", "ran"; "Not in Dry Run: 1 script binding; 1 unfinished box"; "Dry Run · Mode Default · Last: Key F5 (Wait, round 3)"; "Play Sounds and Speech", "Run Commands", "Send OSC" and the three hover notes:
  - "In Dry Run, sound and speech boxes really play, so you can hear them. Off: they are only listed."
  - "In Dry Run, Run Command boxes really run on this PC. Off: they are only listed."
  - "In Dry Run, OSC boxes really send to the app or device. Off: they are only listed."

## 7. How to pick it back up

1. Check usage (`get_usage`): the reset is 2026-12-26 05:00 UTC. Confirm with the user before starting.
2. **Trace scout plus contract (one study agent, about 8-12 min, timings.md: study).** Read the code for:
   - how the Run builds its engine from the open profile (the place to build a second copy whose output sink records "would send" and sends only what Options › Dry Run allows);
   - how the live view lights paths (S107);
   - qml/FlowCanvasMenu.qml abilities (for the Inject rows on a box's input and output points; the editor's one right-click owner);
   - qml/FlowMenuBar.qml Options and View (the rows);
   - the Setup header beside FlowViewPicker.qml (the toggle);
   - the control-API declarations (`flowEditor.dryRun.*`).

   Write the contract: owners, shapes, ids, the merge order and the spec text from section 5.
3. **Writers (the 2026-12-25 study's rough split, to confirm in the contract):**
   - DR-ENGINE (core/app: the Dry Run engine instance, its own state, the output sink with per-kind real sends, the rebuild on edit);
   - DR-BRIDGE (ui flow_editor_window: dryRun state, inject, Start/Stop Points, loops, the WOULD SEND model, Run Section);
   - DR-QML (the bar, the toggle, the Inject menus, marks and colours, the WOULD SEND list, Options rows);
   - DR-TESTS (behaviour tests on the real build: inject both sides, a section, would-send, Options per kind, nothing real sent);
   - DR-SPEC (section 5, Help, the glossary, the map).

   The box takes QML and tests (its machine is faster); the PC takes the engine and the bridge.
4. One merge, one build, install when ready, then the post-build.
5. Rough size: no timing row for a feature this size. About two of 2026-12-25's passes. The whole cycle is about 1¼-2 h (timings.md: study 8-12 min, Opus writers with cargo 20-43 min in parallel, merge 20-46 min, warm release + installer 3-5 min, post-build 17-20 min).

## 8. Interactions to keep in mind

- **Rename + Save (built 2026-12-25 on box/rename):** Dry Run's would-send lines and box titles should show custom control names.
- **The View pass:** Dry Run works in any view; injecting on a control the view hides is impossible, since its boxes aren't drawn. Double-click in Setup (S229) still presses a hidden control.
- **The logic checker:** a hint mark shows beside the lit path (S275). Amber now means Dry Run, so the checker's "Check this" mark must not be amber (the 125 knock-on).

## 9. Logic checker (the other half of Stage 3): DECIDED, parked with Dry Run

The spec is 16 S257-S276 (20 statements; none built; Health's "Used twice" rule exists). The
questions, all decided a) on 2026-12-25 (the user: "approved as recommended. save this as well for the token reset. update the living documetns for it too."):
- 119 a: keep 4 hints (a Condition with nothing on false; a timing box fed by two controls; two controls on one output = Health's Used twice, one shared rule; one press reaching a box by two paths).
- 120 a: add "doesn't work" marks for a loose leader and a loop with no Wait box. Health keeps listing them too, from one shared rule. This changes S268. The user asked how the checker relates to Health; the answer: neither writes to the other, and the spec only keeps them from disagreeing.
- 121 a: Ignore This Hint / Stop Ignoring This Hint in the box's normal right-click (the one owner), not a separate menu on the mark.
- 122 a: the status bar's "Hints: 3 (click to go through them)" plus a **Hints (N)** group at the bottom of the Setup panel.
- 124 a: drop the spec's hint 4 ("a box nothing reaches"), because the Unbound group (16 S379) is that list.
- 125 a: a red ✕ for "Doesn't work"; a white ! on a grey badge for "Check this" (not amber: amber is Dry Run's, by 129 b). "Hints: 2 · Not working: 1".
- 126 a: one-click fixes: Delete Leader; Insert Wait Box; Add Action on False…; Show the Other Binding; Show Both Paths (with the normal selection highlight, not Dry Run's colours).
- 127 a: Options › Hints › with a checkable row per kind.
- 128 a: "Hints" counts the whole profile, plus "(1 hidden by this view)"; jumping to a hidden hint opens it in the Overview with its part checked back on.

Its build follows Dry Run's (or goes first, being smaller: the user's choice at pick-up). Size (rough guess, no timing row): about a third of Dry Run; it reads the profile's connections only (no second engine) and builds on Health's existing Used twice rule; one pass like 2026-12-25's leaders/gates passes, about 30 min writing + 15-20 min build and install. Pick-up: pictures first (the marks: grey ! and red ✕; the Hints group in Setup; the right-click rows with Ignore and the fixes; Options › Hints ›), then spec changes (S257-S276: drop hint 4, add the two doesn't-work hints and S268's change, Ignore in the box's menu, the Hints group, Options › Hints, views, the fixes), contract, writers, one build.
